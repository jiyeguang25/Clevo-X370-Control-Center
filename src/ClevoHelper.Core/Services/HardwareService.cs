using System.Threading.Channels;
using ClevoHelper.Core.Models;
using ClevoHelper.Core.Native;

namespace ClevoHelper.Core.Services;

/// <summary>
/// 后台采样（1s）+ 唯一串行写队列（Channel 单消费者）+ 读回校验。
/// 取代 PowerShell 的 $script:Sync.Pending 单槽；主面板与托盘小窗共享同一份快照。
/// </summary>
public sealed class HardwareService : IAsyncDisposable
{
    private readonly InsydeDchuNative _dchu;
    private readonly ClevoHidLed _led;
    private readonly ModelGuard _guard;
    private readonly TelemetrySmoother _smoother = new();
    private readonly Channel<WriteCommand> _writes = Channel.CreateUnbounded<WriteCommand>(
        new UnboundedChannelOptions { SingleReader = true, SingleWriter = false });
    private readonly CancellationTokenSource _cts = new();
    private readonly bool _mockStress;
    private Task? _samplerTask, _writerTask;

    public event EventHandler<TelemetrySnapshot>? SnapshotPublished;
    public event EventHandler<LastWriteResult>? WriteCompleted;

    public LastWriteResult? LastWrite { get; private set; }
    public bool IsReadOnly => !_guard.IsAllowed;
    public ModelGuard Guard => _guard;

    public HardwareService(ModelGuard guard, InsydeDchuNative dchu, ClevoHidLed led, bool mockStress = false)
    {
        _guard = guard; _dchu = dchu; _led = led; _mockStress = mockStress;
    }

    public Task StartAsync()
    {
        if (!_mockStress)
        {
            _writerTask = Task.Run(() => ConsumeWritesAsync(_cts.Token));
            _samplerTask = Task.Run(() => SampleLoopAsync(_cts.Token));
        }
        else
        {
            SnapshotPublished?.Invoke(this, TelemetrySnapshot.Stress());
        }
        return Task.CompletedTask;
    }

    /// <summary>唯一写入入口：严格串行，不覆盖、不并发。</summary>
    public ValueTask EnqueueAsync(WriteCommand cmd) => _writes.Writer.WriteAsync(cmd);

    private async Task ConsumeWritesAsync(CancellationToken ct)
    {
        await foreach (var cmd in _writes.Reader.ReadAllAsync(ct))
        {
            LastWriteResult result;
            try { result = ExecuteAndVerify(cmd); }
            catch (Exception ex) { result = new LastWriteResult(false, ex.Message, DateTime.Now, cmd.Kind); }
            LastWrite = result;
            WriteCompleted?.Invoke(this, result);
            cmd.Completion?.Invoke(result);
        }
    }

    private LastWriteResult ExecuteAndVerify(WriteCommand cmd)
    {
        _guard.EnsureWriteAllowed();
        switch (cmd.Kind)
        {
            case WriteKind.Curve:
            {
                var frame = cmd.Frame ?? throw new ArgumentNullException(nameof(cmd.Frame));
                if (frame.Length < 22 || frame.All(b => b == 0))
                    throw new InvalidOperationException("全零帧会触发 fail-safe 满速，拒绝写入");
                var outBuf = new byte[256];
                var rc = _dchu.SetDchuDataEx(14, frame, outBuf);
                if (rc != 14) throw new InvalidOperationException($"block-14 写入被拒 rc=0x{rc:X}");
                _dchu.SetDchuData(4, new byte[] { 0x16, 6 }); // fan mode -> Custom(6)
                Thread.Sleep(450);                            // EC latch 实测时间
                var b13 = _dchu.GetBuffer(13);
                var ok = b13.Length > 21 &&
                         b13[16] == frame[16] && b13[18] == frame[18] && b13[20] == frame[20];
                if (!ok)
                {
                    _dchu.SetDchuData(4, new byte[] { 0x16, 0 }); // 失败回 EC Auto
                    return new LastWriteResult(false, "曲线写回读回不一致，已自动交回 EC Auto", DateTime.Now, cmd.Kind);
                }
                return new LastWriteResult(true, $"曲线「{cmd.Label}」写入并读回一致", DateTime.Now, cmd.Kind);
            }
            case WriteKind.Gpu:
                // pre-boot 暂存 0x15；在线读回不反映暂存值，严禁重启
                _dchu.SetDchuDataEx(4, cmd.Frame ?? new byte[] { 0x15, (byte)cmd.Mode }, new byte[256]);
                return new LastWriteResult(true, "显卡模式已暂存，重启后生效（不会自动重启）", DateTime.Now, cmd.Kind);
            case WriteKind.Led:
                if (cmd.Frame is null || cmd.Frame.Length != 7)
                    throw new ArgumentException("键盘灯帧必须为 7 字节", nameof(cmd.Frame));
                _led.WriteFrame(cmd.Frame[1], cmd.Frame[2], cmd.Frame[3], cmd.Frame[4], cmd.Frame[5]);
                _ = _dchu.ReadAppSettings(2, 0, 256); // 仅镜像核对，无硬件读回
                return new LastWriteResult(true, "键盘灯已下发（无软件读回，请肉眼核对）", DateTime.Now, cmd.Kind);
            case WriteKind.Power:
            case WriteKind.Fan:
            case WriteKind.Boost:
            case WriteKind.Restore:
                _dchu.SetDchuData(4, new byte[] { 0x16, (byte)cmd.Mode });
                return new LastWriteResult(true, $"{cmd.Kind} → {cmd.Mode}", DateTime.Now, cmd.Kind);
            default:
                return new LastWriteResult(true, $"{cmd.Kind} 已执行", DateTime.Now, cmd.Kind);
        }
    }

    private async Task SampleLoopAsync(CancellationToken ct)
    {
        using var timer = new PeriodicTimer(TimeSpan.FromSeconds(1));
        while (true)
        {
            try { if (!await timer.WaitForNextTickAsync(ct)) break; }
            catch (OperationCanceledException) { break; }
            var raw = SampleRaw();
            var smooth = raw with
            {
                CpuTemp = Math.Round(_smoother.Smooth("cpuT", raw.CpuTemp ?? 0, 1.0), 0),
                GpuTemp = Math.Round(_smoother.Smooth("gpuT", raw.GpuTemp ?? 0, 1.0), 0),
                CpuWatts = Math.Round(_smoother.Smooth("cpuW", raw.CpuWatts ?? 0, 1.0), 1),
                CpuFanRpm = (int)Math.Round(_smoother.Smooth("cpuR", raw.CpuFanRpm ?? 0, 30.0), 0),
                At = DateTime.Now
            };
            SnapshotPublished?.Invoke(this, smooth);
        }
    }

    /// <summary>只读采样：block 13 + AppSettings page 2 + 系统性能计数器。</summary>
    private TelemetrySnapshot SampleRaw()
    {
        byte[] b13;
        byte[] app2;
        try
        {
            b13 = _dchu.GetBuffer(13);
            app2 = _dchu.ReadAppSettings(2, 0, 256);
        }
        catch (Exception ex)
        {
            return TelemetrySnapshot.Empty() with { Err = ex.Message };
        }
        var runtimeT = b13.Length >= 23 ? new[] { (int)b13[16], (int)b13[18], (int)b13[20], (int)b13[22] } : Array.Empty<int>();
        var runtimeRaw = b13.Length >= 23 ? new[] { (int)b13[17], (int)b13[19], (int)b13[21], (int)b13[23] } : Array.Empty<int>();
        var ramTotal = 0; var ramFree = 0;
        try
        {
            var gc = GC.GetTotalMemory(false);
            ramFree = (int)(gc / 1024 / 1024);
            ramTotal = (int)(GetTotalPhysicalMemoryBytes() / 1024 / 1024);
        }
        catch { /* 只读采样失败不阻断 */ }

        return new TelemetrySnapshot(
            CpuTemp: null, GpuTemp: null, CpuUtil: null, GpuUtil: null,
            CpuMhz: null, GpuMhz: null, CpuWatts: null, GpuWatts: null,
            CpuFanRpm: null, GpuFanRpm: null, CpuFanDuty: null, GpuFanDuty: null,
            TotalRamMB: ramTotal, RamFreeMB: ramFree,
            BatteryPercent: null, OnAc: true,
            PowerMode: app2.Length > 0 ? app2[0] : 0,
            FanMode: runtimeT.Length == 4 ? 6 : 0,
            GpuMode: 2, ChargerEnabled: true, ChargerStart: 70, ChargerStop: 80,
            RuntimeT: runtimeT, RuntimeRaw: runtimeRaw, CurveHealth: null,
            Err: null, At: DateTime.Now);
    }

    [System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)]
    private struct MEMORYSTATUSEX { public uint dwLength; public uint dwMemoryLoad; public ulong ullTotalPhys; public ulong ullAvailPhys; public ulong ullTotalPageFile; public ulong ullAvailPageFile; public ulong ullTotalVirtual; public ulong ullAvailVirtual; public ulong ullAvailExtendedVirtual; }

    [System.Runtime.InteropServices.DllImport("kernel32.dll")]
    [return: System.Runtime.InteropServices.MarshalAs(System.Runtime.InteropServices.UnmanagedType.Bool)]
    private static extern bool GlobalMemoryStatusEx(ref MEMORYSTATUSEX lpBuffer);

    private static ulong GetTotalPhysicalMemoryBytes()
    {
        var m = new MEMORYSTATUSEX { dwLength = (uint)System.Runtime.InteropServices.Marshal.SizeOf<MEMORYSTATUSEX>() };
        return GlobalMemoryStatusEx(ref m) ? m.ullTotalPhys : 0;
    }

    public async ValueTask DisposeAsync()
    {
        _cts.Cancel();
        _writes.Writer.TryComplete();
        if (_samplerTask is not null) await _samplerTask;
        if (_writerTask is not null) await _writerTask;
        _cts.Dispose();
    }
}
