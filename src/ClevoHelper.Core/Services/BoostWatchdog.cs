using ClevoHelper.Core.Models;
using ClevoHelper.Core.Native;

namespace ClevoHelper.Core.Services;

/// <summary>一键强冷 + 15s 看门狗；超时、进程退出或崩溃时强制还原原风扇模式或 EC Auto。</summary>
public sealed class BoostWatchdog : IDisposable
{
    private readonly InsydeDchuNative _dchu;
    private readonly ModelGuard _guard;
    private readonly int _timeoutSec;
    private CancellationTokenSource? _cts;

    public bool Active { get; private set; }
    public int SavedFanMode { get; private set; }

    public BoostWatchdog(InsydeDchuNative dchu, ModelGuard guard, int timeoutSec = 15)
    {
        _dchu = dchu; _guard = guard; _timeoutSec = Math.Clamp(timeoutSec, 3, 600);
        AppDomain.CurrentDomain.ProcessExit += OnProcessExit;
        AppDomain.CurrentDomain.UnhandledException += OnUnhandledException;
    }

    public void Set(bool on, int currentFanMode)
    {
        _guard.EnsureWriteAllowed();
        if (on == Active) return;
        if (on)
        {
            SavedFanMode = currentFanMode;
            Active = true;
            _dchu.SetDchuData(4, new byte[] { 0x16, 1 }); // Max
            _cts = new CancellationTokenSource();
            _ = WatchAsync(_cts.Token);
        }
        else Restore();
    }

    private async Task WatchAsync(CancellationToken ct)
    {
        try { await Task.Delay(TimeSpan.FromSeconds(_timeoutSec), ct); Restore(); }
        catch (OperationCanceledException) { }
    }

    private void Restore()
    {
        if (!Active) return;
        Active = false;
        _cts?.Cancel();
        try { _dchu.SetDchuData(4, new byte[] { 0x16, (byte)(SavedFanMode == 6 ? 0 : SavedFanMode) }); }
        catch { /* 进程退出时不抛 */ }
    }

    private void OnProcessExit(object? sender, EventArgs e) => Restore();
    private void OnUnhandledException(object sender, UnhandledExceptionEventArgs e) { if (e.IsTerminating) Restore(); }
    public void Dispose()
    {
        Restore();
        AppDomain.CurrentDomain.ProcessExit -= OnProcessExit;
        AppDomain.CurrentDomain.UnhandledException -= OnUnhandledException;
    }
}
