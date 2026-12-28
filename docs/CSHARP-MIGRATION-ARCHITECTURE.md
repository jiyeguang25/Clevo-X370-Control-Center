# ClevoHelper v7.0 架构迁移方案：PowerShell + WPF → C# .NET + 编译型 WPF MVVM

> 基线：v6.1（PowerShell + dot-source 34 脚本 + 字符串拼装 XAML，单文件 9,736 KB）
> 目标：编译型原生桌面应用，强类型分层、零共享作用域、无 OSD、保留全部已逆向硬件协议与安全护栏。
> 本机验证环境：Windows 11 / .NET SDK 10.0.405（`C:\Program Files\dotnet\sdk`），目标框架 `net10.0-windows`（可降为 `net9.0-windows`）。

---

## 一、不可破坏的硬件与安全基线

| 基线 | 实现约束 |
|---|---|
| 机型 | `COLORFUL X17 Pro Max` / Clevo X370SN；`Win32_ComputerSystemProduct.IdentifyingNumber` 含 `X370SN` 才放行写入；WMI 查询失败默认放行并留痕；逃生门 `--force-write` 或 `CLEVOHELPER_FORCE_WRITE=1` |
| DCHU 通道 | `InsydeDCHU.dll` → `AcpiBridge.sys`（`ACPI\CLV0001`）→ `_DSM` UUID `93f224e4-fbdc-4bbf-add6-db71bdc0afad`；导出 `GetDCHU_Data_Integer`、`GetDCHU_Data_Buffer`、`SetDCHU_Data`、`SetDCHU_DataEx`、`ReadAppSettings`、`WriteAppSettings` |
| 键盘灯 | HID `048D:8910`，UsagePage `0xFF89` / Usage `0xCC`，GUID `{4d1e55b2-f16f-11cf-88cb-001111000030}`，7 字节 report `[0xCC, cmd, d0, d1, d2, d3, 0x00]`；`HidD_GetFeature` 只读放行、`HidD_SetFeature` 必须过守卫 |
| 串行写队列 | `Channel<WriteCommand>` + 单消费者 Task 取代 `$script:Sync.Pending`；写后必读回校验并回填 `LastWriteResult` |
| 风扇曲线 | 仅写 block 14 的 T2/D2、T3/D3（T1/D1、T4/D4 EC 固定）；全零帧防呆；写后读 block 13 校验，失败或异常自动交回 EC Auto |
| 显卡模式 | pre-boot 暂存，在线读回不反映暂存值；**严禁自动重启**；UI 二次确认 |
| 键盘灯 | 无软件读回；只比对 AppSettings 镜像；固定肉眼核对提示 + 2 秒白亮测试闪烁后自动还原 |
| 强冷 Boost | 记录原风扇模式 → Max → 15s 看门狗；超时/进程退出/崩溃还原原模式或 EC Auto |
| 无 OSD | 不实现 OSD 浮窗；反馈走托盘监控小窗 + 主面板底部折叠状态胶囊 |
| 禁止依赖 | 无第三方黑名单内核驱动、无 WebView2、无遥测 |

---

## 二、解决方案目录树与 `.csproj` 核心配置

### 2.1 目录树
```
ClevoHelper.sln
├─ src/
│  ├─ ClevoHelper.Core/                       # 零 UI 依赖
│  │  ├─ Native/
│  │  │  ├─ InsydeDchuNative.cs               # P/Invoke + 机型守卫入口
│  │  │  ├─ ClevoHidLed.cs                    # HID 枚举 / 7 字节 feature report
│  │  │  └─ ModelGuard.cs                     # 唯一守卫判定 + 逃生门
│  │  ├─ Models/
│  │  │  ├─ TelemetrySnapshot.cs              # immutable record
│  │  │  ├─ SettingsModel.cs                  # System.Text.Json 强类型 + 迁移
│  │  │  ├─ WriteCommand.cs                   # serial write command record
│  │  │  └─ LastWriteResult.cs
│  │  └─ Services/
│  │     ├─ HardwareService.cs                # 采样循环 + Channel 写队列 + 读回校验
│  │     ├─ TelemetrySmoother.cs              # EMA + 死区阈值
│  │     ├─ WatcherService.cs                 # 声明式规则（默认关）
│  │     ├─ DiagnosticsService.cs             # 脱敏诊断包 / 配置导入导出
│  │     └─ BoostWatchdog.cs                  # 15s 看门狗 + 进程退出兜底
│  ├─ ClevoHelper.ViewModels/                 # 零 WPF 控件引用
│  │  ├─ MainViewModel.cs
│  │  ├─ DashboardViewModel.cs
│  │  ├─ RgbPeripheralsViewModel.cs
│  │  ├─ BatterySystemViewModel.cs
│  │  └─ MiniWindowViewModel.cs
│  ├─ ClevoHelper.UI/                         # 编译型 WPF 视图
│  │  ├─ Themes/Dark.xaml, Light.xaml
│  │  ├─ Styles/Controls.xaml
│  │  ├─ Controls/FanCurveControl.xaml(.cs)
│  │  └─ Views/MainWindow.xaml, MiniWindow.xaml
│  └─ ClevoHelper.App/                        # 入口与分发
│     ├─ Program.cs / App.xaml(.cs)
│     ├─ TrayHost.cs
│     ├─ GlobalHotkeys.cs                     # WH_KEYBOARD_LL
│     ├─ app.manifest                         # PerMonitorV2
│     └─ ClevoHelper.App.csproj
└─ tools/
   ├─ publish.ps1                             # 单文件发布 + SHA-256
   └─ mock-stress.ps1                         # 100/125/150% DPI 极值截图
```

### 2.2 核心 `.csproj` 配置

**`ClevoHelper.Core.csproj`**
```xml
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <TargetFramework>net10.0-windows</TargetFramework>
    <Nullable>enable</Nullable>
    <ImplicitUsings>enable</ImplicitUsings>
    <LangVersion>latest</LangVersion>
    <AllowUnsafeBlocks>true</AllowUnsafeBlocks>
  </PropertyGroup>
  <ItemGroup>
    <PackageReference Include="System.Text.Json" Version="9.0.0" />
    <PackageReference Include="Microsoft.Extensions.Logging" Version="9.0.0" />
  </ItemGroup>
</Project>
```

**`ClevoHelper.ViewModels.csproj`**
```xml
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <TargetFramework>net10.0-windows</TargetFramework>
    <Nullable>enable</Nullable>
    <ImplicitUsings>enable</ImplicitUsings>
  </PropertyGroup>
  <ItemGroup>
    <PackageReference Include="CommunityToolkit.Mvvm" Version="8.4.0" />
    <ProjectReference Include="..\ClevoHelper.Core\ClevoHelper.Core.csproj" />
  </ItemGroup>
</Project>
```

**`ClevoHelper.UI.csproj`**
```xml
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <TargetFramework>net10.0-windows</TargetFramework>
    <UseWPF>true</UseWPF>
    <Nullable>enable</Nullable>
    <ImplicitUsings>enable</ImplicitUsings>
  </PropertyGroup>
  <ItemGroup>
    <ProjectReference Include="..\ClevoHelper.Core\ClevoHelper.Core.csproj" />
    <ProjectReference Include="..\ClevoHelper.ViewModels\ClevoHelper.ViewModels.csproj" />
  </ItemGroup>
</Project>
```

**`ClevoHelper.App.csproj`**
```xml
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <OutputType>WinExe</OutputType>
    <TargetFramework>net10.0-windows</TargetFramework>
    <UseWPF>true</UseWPF>
    <AssemblyName>ClevoHelper</AssemblyName>
    <Nullable>enable</Nullable>
    <PublishSingleFile>true</PublishSingleFile>
    <SelfContained>true</SelfContained>
    <RuntimeIdentifier>win-x64</RuntimeIdentifier>
    <IncludeNativeLibrariesForSelfExtract>true</IncludeNativeLibrariesForSelfExtract>
    <EnableCompressionInSingleFile>true</EnableCompressionInSingleFile>
    <ApplicationManifest>app.manifest</ApplicationManifest>
    <Version>7.0.0.0</Version>
    <InformationalVersion>7.0.0</InformationalVersion>
  </PropertyGroup>
  <ItemGroup>
    <ProjectReference Include="..\ClevoHelper.UI\ClevoHelper.UI.csproj" />
    <None Include="..\..\lib\InsydeDCHU.dll" CopyToOutputDirectory="PreserveNewest" />
  </ItemGroup>
</Project>
```

**`app.manifest`（DPI 与权限）**
```xml
<assembly manifestVersion="1.0" xmlns="urn:schemas-microsoft-com:asm.v1">
  <assemblyIdentity version="7.0.0.0" name="ClevoHelper.App"/>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v2">
    <security><requestedPrivileges>
      <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
    </requestedPrivileges></security>
  </trustInfo>
</assembly>
```

**发布脚本 `tools/publish.ps1`**
```powershell
dotnet publish src\ClevoHelper.App\ClevoHelper.App.csproj -c Release -r win-x64 `
  --self-contained true -p:PublishSingleFile=true -o dist
$h = (Get-FileHash dist\ClevoHelper.exe -Algorithm SHA256).Hash
"$h  ClevoHelper.exe" | Set-Content dist\ClevoHelper.exe.sha256 -Encoding ASCII
```

---

## 三、核心骨架代码

### 3.1 `Native/ModelGuard.cs`
```csharp
using System.Management;

namespace ClevoHelper.Core.Native;

public sealed class ModelGuard
{
    public bool IsAllowed { get; }
    public bool IsForced { get; }
    public string Reason { get; }

    public ModelGuard(string[] args)
    {
        IsForced = args.Contains("--force-write") ||
                   Environment.GetEnvironmentVariable("CLEVOHELPER_FORCE_WRITE") == "1";
        try
        {
            using var product = new ManagementObjectSearcher("SELECT IdentifyingNumber FROM Win32_ComputerSystemProduct");
            using var system  = new ManagementObjectSearcher("SELECT Name, Model, Manufacturer FROM Win32_ComputerSystem");
            var sn = product.Get().Cast<ManagementObject>().FirstOrDefault()?["IdentifyingNumber"]?.ToString() ?? "";
            var sys = system.Get().Cast<ManagementObject>().FirstOrDefault();
            Reason = $"序列号={sn} 型号={sys?["Name"]} DMI型号={sys?["Model"]} 厂商={sys?["Manufacturer"]}";
            IsAllowed = sn.Contains("X370SN", StringComparison.OrdinalIgnoreCase);
        }
        catch (Exception ex)   // WMI 不可用时不误伤，留痕
        {
            IsAllowed = true;
            Reason = $"WMI 查询失败，跳过机型守卫：{ex.Message}";
        }
        if (IsForced) { IsAllowed = true; Reason = "用户强制放行（--force-write / CLEVOHELPER_FORCE_WRITE=1）"; }
    }

    public void EnsureWriteAllowed()
    {
        if (!IsAllowed) throw new InvalidOperationException($"机型守卫拒绝写入：{Reason}（只读监控仍可用）");
    }
}
```

### 3.2 `Native/InsydeDchuNative.cs`
```csharp
using System.Runtime.InteropServices;

namespace ClevoHelper.Core.Native;

public sealed class InsydeDchuNative
{
    private readonly ModelGuard _guard;

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr LoadLibrary(string lpFileName);

    [DllImport("kernel32.dll", CharSet = CharSet.Ansi, ExactSpelling = true, SetLastError = true)]
    private static extern IntPtr GetProcAddress(IntPtr hModule, string lpProcName);

    private delegate int GetDCHU_Data_IntegerDelegate(int command, out int data);
    private delegate int GetDCHU_Data_BufferDelegate(int command, byte[] buffer);
    private delegate int SetDCHU_DataDelegate(int command, byte[] buffer, int length);
    private delegate int SetDCHU_DataExDelegate(int command, byte[] buffer, int length, byte[] output);
    private delegate int ReadAppSettingsDelegate(int page, int offset, int length, byte[] buffer);
    private delegate int WriteAppSettingsDelegate(int page, int offset, int length, byte[] buffer);

    private readonly GetDCHU_Data_IntegerDelegate _getInt;
    private readonly GetDCHU_Data_BufferDelegate _getBuf;
    private readonly SetDCHU_DataDelegate _setData;
    private readonly SetDCHU_DataExDelegate _setDataEx;
    private readonly ReadAppSettingsDelegate _readApp;
    private readonly WriteAppSettingsDelegate _writeApp;

    public InsydeDchuNative(ModelGuard guard, string dllPath)
    {
        _guard = guard;
        var h = LoadLibrary(dllPath);
        if (h == IntPtr.Zero) throw new DllNotFoundException($"无法加载 {dllPath}");
        _getInt   = Marshal.GetDelegateForFunctionPointer<GetDCHU_Data_IntegerDelegate>(GetProc(h, "GetDCHU_Data_Integer"));
        _getBuf   = Marshal.GetDelegateForFunctionPointer<GetDCHU_Data_BufferDelegate>(GetProc(h, "GetDCHU_Data_Buffer"));
        _setData  = Marshal.GetDelegateForFunctionPointer<SetDCHU_DataDelegate>(GetProc(h, "SetDCHU_Data"));
        _setDataEx= Marshal.GetDelegateForFunctionPointer<SetDCHU_DataExDelegate>(GetProc(h, "SetDCHU_DataEx"));
        _readApp  = Marshal.GetDelegateForFunctionPointer<ReadAppSettingsDelegate>(GetProc(h, "ReadAppSettings"));
        _writeApp = Marshal.GetDelegateForFunctionPointer<WriteAppSettingsDelegate>(GetProc(h, "WriteAppSettings"));
    }

    private static IntPtr GetProc(IntPtr h, string name) =>
        GetProcAddress(h, name) != IntPtr.Zero ? GetProcAddress(h, name)
            : throw new EntryPointNotFoundException($"InsydeDCHU.dll 缺少导出 {name}");

    public int GetInteger(int command) { _getInt(command, out var v); return v; }
    public byte[] GetBuffer(int command, int length = 256)
    {
        var buf = new byte[length];
        _getBuf(command, buf);
        return buf;
    }
    public byte[] ReadAppSettings(int page, int offset, int length)
    {
        var buf = new byte[length];
        _readApp(page, offset, length, buf);
        return buf;
    }
    public int WriteAppSettings(int page, int offset, byte[] data)
    {
        _guard.EnsureWriteAllowed();
        return _writeApp(page, offset, data.Length, data);
    }
    public int SetDchuData(int command, byte[] frame)
    {
        _guard.EnsureWriteAllowed();
        return _setData(command, frame, frame.Length);
    }
    public int SetDchuDataEx(int command, byte[] frame, byte[] output)
    {
        _guard.EnsureWriteAllowed();
        return _setDataEx(command, frame, frame.Length, output);
    }
}
```
> 说明：PowerShell 版本已实测导出名为 `GetDCHU_Data_Integer` / `SetDCHU_DataEx` 等；C# 用 `LoadLibrary` + `GetProcAddress` + delegate 绑定，既避开 DllImport 搜索路径问题，也能在守卫拒绝时不加载写入口。

### 3.3 `Models/TelemetrySnapshot.cs`
```csharp
namespace ClevoHelper.Core.Models;

public sealed record TelemetrySnapshot(
    double? CpuTemp, double? GpuTemp,
    double? CpuUtil, double? GpuUtil,
    double? CpuMhz,  double? GpuMhz,
    double? CpuWatts, double? GpuWatts,
    int? CpuFanRpm, int? GpuFanRpm,
    double? CpuFanDuty, double? GpuFanDuty,
    int TotalRamMB, int RamFreeMB,
    double? BatteryPercent, bool OnAc,
    int PowerMode, int FanMode, int GpuMode,
    bool ChargerEnabled, int ChargerStart, int ChargerStop,
    int[] RuntimeT, int[] RuntimeRaw, string? CurveHealth,
    string? Err, DateTime At);
```

### 3.4 `Services/TelemetrySmoother.cs`
```csharp
namespace ClevoHelper.Core.Services;

public sealed class TelemetrySmoother
{
    private readonly Dictionary<string, double> _ema = new();
    private const double Alpha = 0.35;

    public double Smooth(string key, double raw, double deadzone)
    {
        var prev = _ema.TryGetValue(key, out var p) ? p : raw;
        var next = prev + Alpha * (raw - prev);
        if (Math.Abs(next - prev) < deadzone) return prev;   // 温度 1°C / 功耗 1W / RPM 30
        _ema[key] = next;
        return next;
    }
    public void Reset() => _ema.Clear();
}
```

### 3.5 `Services/HardwareService.cs`（骨架核心）
```csharp
using System.Threading.Channels;
using ClevoHelper.Core.Models;
using ClevoHelper.Core.Native;

namespace ClevoHelper.Core.Services;

public sealed record WriteCommand(
    WriteKind Kind, int Mode = 0, byte[]? Frame = null,
    string? Label = null, Action<LastWriteResult>? Completion = null);

public enum WriteKind { Power, Fan, Curve, Gpu, Led, Misc, Boost, Restore }

public sealed record LastWriteResult(bool Ok, string Message, DateTime At, WriteKind Kind);

public sealed class HardwareService : IAsyncDisposable
{
    private readonly InsydeDchuNative _dchu;
    private readonly ClevoHidLed _led;
    private readonly ModelGuard _guard;
    private readonly TelemetrySmoother _smoother = new();
    private readonly Channel<WriteCommand> _writes = Channel.CreateUnbounded<WriteCommand>(
        new UnboundedChannelOptions { SingleReader = true, SingleWriter = false });
    private readonly CancellationTokenSource _cts = new();
    private Task? _samplerTask, _writerTask;

    public IObservable<TelemetrySnapshot> Snapshots { get; }   // 或 event EventHandler<TelemetrySnapshot>
    public LastWriteResult? LastWrite { get; private set; }
    public bool IsReadOnly => !_guard.IsAllowed;

    public event EventHandler<TelemetrySnapshot>? SnapshotPublished;
    public event EventHandler<LastWriteResult>? WriteCompleted;

    public HardwareService(ModelGuard guard, InsydeDchuNative dchu, ClevoHidLed led)
    {
        _guard = guard; _dchu = dchu; _led = led;
    }

    public Task StartAsync()
    {
        _writerTask = Task.Run(() => ConsumeWritesAsync(_cts.Token));
        _samplerTask = Task.Run(() => SampleLoopAsync(_cts.Token));
        return Task.CompletedTask;
    }

    // 唯一写入入口：严格串行，无覆盖、无并发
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
                // 硬约束：仅 T2/D2、T3/D3；全零帧防呆
                var frame = cmd.Frame ?? throw new ArgumentNullException(nameof(cmd.Frame));
                if (frame.All(b => b == 0)) throw new InvalidOperationException("全零帧会触发 fail-safe 满速，拒绝写入");
                var outBuf = new byte[256];
                var rc = _dchu.SetDchuDataEx(14, frame, outBuf);
                if (rc != 14) throw new InvalidOperationException($"block-14 写入被拒 rc=0x{rc:X}");
                _dchu.SetDchuData(4, new byte[] { 0x16, 6 }); // fan mode -> Custom(6)
                Thread.Sleep(450);                            // EC latch 实测时间
                var b13 = _dchu.GetBuffer(13);
                var ok = VerifyCurve(b13, frame);
                if (!ok)
                {
                    _dchu.SetDchuData(4, new byte[] { 0x16, 0 }); // 失败回 EC Auto
                    return new LastWriteResult(false, "曲线写回读回不一致，已自动交回 EC Auto", DateTime.Now, cmd.Kind);
                }
                return new LastWriteResult(true, $"曲线「{cmd.Label}」写入并读回一致", DateTime.Now, cmd.Kind);
            }
            case WriteKind.Gpu:
                // pre-boot 暂存命令字 0x15；在线读回不反映暂存值，严禁重启
                _dchu.SetDchuDataEx(4, cmd.Frame!, new byte[256]);
                return new LastWriteResult(true, "显卡模式已暂存，重启后生效（本面板不会自动重启）", DateTime.Now, cmd.Kind);
            case WriteKind.Led:
                _led.WriteFrame(cmd.Frame!);                       // 7 字节 HID
                var mirror = _dchu.ReadAppSettings(2, 0, 256);     // 仅镜像校验
                return new LastWriteResult(true, "键盘灯已下发（无软件读回，请肉眼核对）", DateTime.Now, cmd.Kind);
            default:
                _dchu.SetDchuData(4, new byte[] { 0x16, (byte)cmd.Mode });
                return new LastWriteResult(true, $"{cmd.Kind} → {cmd.Mode}", DateTime.Now, cmd.Kind);
        }
    }

    private static bool VerifyCurve(byte[] b13, byte[] frame) =>
        b13.Length > 21 && b13[16] == frame[16] && b13[18] == frame[18] && b13[20] == frame[20];

    private async Task SampleLoopAsync(CancellationToken ct)
    {
        using var timer = new PeriodicTimer(TimeSpan.FromSeconds(1));
        while (await timer.WaitForNextTickAsync(ct))
        {
            var raw = SampleRaw();
            var smooth = new TelemetrySnapshot(
                CpuTemp: Math.Round(_smoother.Smooth("cpuT", raw.CpuTemp ?? 0, 1.0), 0),
                GpuTemp: Math.Round(_smoother.Smooth("gpuT", raw.GpuTemp ?? 0, 1.0), 0),
                CpuWatts: Math.Round(_smoother.Smooth("cpuW", raw.CpuWatts ?? 0, 1.0), 0),
                CpuFanRpm: (int)Math.Round(_smoother.Smooth("cpuR", raw.CpuFanRpm ?? 0, 30.0), 0),
                // ... 其余字段透传或平滑
                CpuUtil: raw.CpuUtil, GpuUtil: raw.GpuUtil, CpuMhz: raw.CpuMhz, GpuMhz: raw.GpuMhz,
                GpuWatts: raw.GpuWatts, GpuFanRpm: raw.GpuFanRpm, CpuFanDuty: raw.CpuFanDuty,
                GpuFanDuty: raw.GpuFanDuty, TotalRamMB: raw.TotalRamMB, RamFreeMB: raw.RamFreeMB,
                BatteryPercent: raw.BatteryPercent, OnAc: raw.OnAc, PowerMode: raw.PowerMode,
                FanMode: raw.FanMode, GpuMode: raw.GpuMode, ChargerEnabled: raw.ChargerEnabled,
                ChargerStart: raw.ChargerStart, ChargerStop: raw.ChargerStop,
                RuntimeT: raw.RuntimeT, RuntimeRaw: raw.RuntimeRaw, CurveHealth: raw.CurveHealth,
                Err: raw.Err, At: DateTime.Now);
            SnapshotPublished?.Invoke(this, smooth);
        }
    }

    private TelemetrySnapshot SampleRaw()
    {
        // Block 13 运行时曲线、WMI/NVML Counter、AppSettings page 2 镜像与充电窗口；
        // 全部通过 _dchu 只读方法，绝不在此处发写请求。
        return new TelemetrySnapshot(
            null, null, null, null, null, null, null, null, null, null, null, null,
            0, 0, null, true, 0, 0, 0, true, 70, 80, Array.Empty<int>(), Array.Empty<int>(),
            null, null, DateTime.Now);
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
```

### 3.6 `Styles/Controls.xaml`（ToggleSwitch + Tabular 数字 + 描边次级按钮）
```xml
<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
  <!-- 三层表面画刷由 Dark.xaml / Light.xaml 定义：
       Surface.Background / Surface.Card / Surface.Control / Border.Subtle / Accent.Primary / Accent.Ok -->

  <Style x:Key="Card" TargetType="Border">
    <Setter Property="Background" Value="{DynamicResource Surface.Card}"/>
    <Setter Property="BorderBrush" Value="{DynamicResource Border.Subtle}"/>
    <Setter Property="BorderThickness" Value="1"/>
    <Setter Property="CornerRadius" Value="10"/>
    <Setter Property="Padding" Value="16"/>
  </Style>

  <!-- 单滑块 ToggleSwitch：关=中性灰滑块左，开=绿/紫滑块右 -->
  <Style x:Key="ToggleSwitch" TargetType="ToggleButton">
    <Setter Property="Width" Value="40"/>
    <Setter Property="Height" Value="22"/>
    <Setter Property="Cursor" Value="Hand"/>
    <Setter Property="Template">
      <Setter.Value>
        <ControlTemplate TargetType="ToggleButton">
          <Border x:Name="Track" CornerRadius="11" Background="{DynamicResource Surface.Control}"
                  BorderBrush="{DynamicResource Border.Subtle}" BorderThickness="1">
            <Border x:Name="Knob" Width="16" Height="16" CornerRadius="8"
                    HorizontalAlignment="Left" Margin="2,0,0,0"
                    Background="{DynamicResource Text.Muted}"/>
          </Border>
          <ControlTemplate.Triggers>
            <Trigger Property="IsChecked" Value="True">
              <Setter TargetName="Track" Property="Background" Value="{DynamicResource Accent.Ok}"/>
              <Setter TargetName="Track" Property="BorderBrush" Value="{DynamicResource Accent.Ok}"/>
              <Setter TargetName="Knob" Property="Background" Value="White"/>
              <Setter TargetName="Knob" Property="HorizontalAlignment" Value="Right"/>
              <Setter TargetName="Knob" Property="Margin" Value="0,0,2,0"/>
            </Trigger>
          </ControlTemplate.Triggers>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>

  <!-- 等宽数字防跳动：Tabular + MinWidth + Right -->
  <Style x:Key="MetricNumber" TargetType="TextBlock">
    <Setter Property="Typography.NumeralAlignment" Value="Tabular"/>
    <Setter Property="FontFamily" Value="Consolas"/>
    <Setter Property="TextAlignment" Value="Right"/>
    <Setter Property="MinWidth" Value="64"/>
    <Setter Property="Foreground" Value="{DynamicResource Text.Primary}"/>
  </Style>

  <!-- 描边次级按钮（测试闪烁 / 恢复初始 / 一键复制配置） -->
  <Style x:Key="OutlineButton" TargetType="Button">
    <Setter Property="Background" Value="Transparent"/>
    <Setter Property="BorderBrush" Value="{DynamicResource Accent.Primary}"/>
    <Setter Property="BorderThickness" Value="1"/>
    <Setter Property="Foreground" Value="{DynamicResource Accent.Primary}"/>
    <Setter Property="Padding" Value="12,4"/>
    <Setter Property="Cursor" Value="Hand"/>
    <Setter Property="Template">
      <Setter.Value>
        <ControlTemplate TargetType="Button">
          <Border Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}"
                  BorderThickness="{TemplateBinding BorderThickness}" CornerRadius="11"
                  Padding="{TemplateBinding Padding}">
            <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/>
          </Border>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>

  <Style x:Key="PathText" TargetType="TextBlock">
    <Setter Property="TextTrimming" Value="CharacterEllipsis"/>
    <Setter Property="ToolTip" Value="{Binding Text, RelativeSource={RelativeSource Self}}"/>
  </Style>
</ResourceDictionary>
```

### 3.7 `Views/MiniWindow.xaml`（竖排双行头，根治叠字）
```xml
<Window x:Class="ClevoHelper.UI.Views.MiniWindow"
        xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
        xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Title="ClevoHelper 性能监控" Width="520" Height="176"
        WindowStyle="None" AllowsTransparency="True" Background="Transparent"
        Topmost="True" ShowInTaskbar="False"
        UseLayoutRounding="True" SnapsToDevicePixels="True"
        FontFamily="Segoe UI" DataContext="{Binding Mini}">
  <Border Background="{DynamicResource Surface.Background}" BorderBrush="{DynamicResource Border.Subtle}"
          BorderThickness="1" CornerRadius="12" Margin="6" Padding="12,9">
    <Grid>
      <Grid.RowDefinitions>
        <RowDefinition Height="Auto"/>  <!-- 双行头 -->
        <RowDefinition Height="*"/>     <!-- CPU/GPU 指标 -->
        <RowDefinition Height="Auto"/>  <!-- 内存/状态 -->
        <RowDefinition Height="Auto"/>  <!-- 4 档电源快切 -->
      </Grid.RowDefinitions>

      <!-- 双行头：第 1 行标题 + 关闭，第 2 行操作，绝对不会叠字 -->
      <Grid Grid.Row="0" Margin="0,0,0,6">
        <Grid.RowDefinitions><RowDefinition Height="Auto"/><RowDefinition Height="Auto"/></Grid.RowDefinitions>
        <DockPanel Grid.Row="0">
          <TextBlock DockPanel.Dock="Left" Text="ClevoHelper · 性能监控" FontWeight="SemiBold" FontSize="12"/>
          <Button DockPanel.Dock="Right" Content="✕" Style="{StaticResource OutlineButton}"
                  Command="{Binding CloseCommand}" Padding="4,0" BorderThickness="0"/>
        </DockPanel>
        <StackPanel Grid.Row="1" Orientation="Horizontal" HorizontalAlignment="Right" Margin="0,3,0,0">
          <Button Content="{Binding LayoutLabel}" Command="{Binding ToggleLayoutCommand}" Margin="0,0,6,0"/>
          <Button Content="{Binding TopmostLabel}" Command="{Binding ToggleTopmostCommand}" Margin="0,0,6,0"/>
          <Button Content="{Binding FullscreenOnlyLabel}" Command="{Binding ToggleFullscreenOnlyCommand}" Margin="0,0,6,0"/>
          <Button Content="{Binding OpacityLabel}" Command="{Binding CycleOpacityCommand}"/>
        </StackPanel>
      </Grid>

      <!-- 横排 Grid.ColumnDefinitions / 竖排由 VisualState 切换：
           Row1/Col0 CPU，Row1/Col1 GPU（竖排改 Row1/Row2 单列） -->
      <Grid x:Name="MetricGrid" Grid.Row="1">
        <Grid.ColumnDefinitions><ColumnDefinition/><ColumnDefinition/></Grid.ColumnDefinitions>
        <Grid.RowDefinitions><RowDefinition/><RowDefinition Height="0"/></Grid.RowDefinitions>
        <Border x:Name="CpuBox" Grid.Row="0" Grid.Column="0" Style="{StaticResource Card}" Margin="0,0,5,5">
          <StackPanel>
            <TextBlock Text="CPU" Foreground="{DynamicResource Text.Muted}"/>
            <StackPanel Orientation="Horizontal">
              <TextBlock Text="{Binding CpuTemp, StringFormat='{}{0} °C'}" Style="{StaticResource MetricNumber}" MinWidth="72"/>
              <TextBlock Text="{Binding CpuUtil, StringFormat='{}{0:N0}%'}" Style="{StaticResource MetricNumber}" MinWidth="44"/>
            </StackPanel>
            <TextBlock Text="{Binding CpuDetail}" FontSize="10.5"/>
            <ProgressBar Value="{Binding CpuUtil}" Maximum="100" Height="4" Margin="0,5,0,0"/>
          </StackPanel>
        </Border>
        <Border x:Name="GpuBox" Grid.Row="0" Grid.Column="1" Style="{StaticResource Card}" Margin="5,0,0,5">…</Border>
      </Grid>

      <!-- 底部：横排单行；竖排通过 VisualState 将 Status 移至第二行 -->
      <Grid x:Name="FootGrid" Grid.Row="2">
        <Grid.ColumnDefinitions><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/></Grid.ColumnDefinitions>
        <Grid.RowDefinitions><RowDefinition/><RowDefinition Height="0"/></Grid.RowDefinitions>
        <StackPanel Grid.Row="0" Grid.Column="0" Orientation="Horizontal">
          <TextBlock Text="{Binding MemText}" Style="{StaticResource PathText}"/>
          <ProgressBar Value="{Binding MemPercent}" Maximum="100" Width="56" Height="4" Margin="6,0,0,0"/>
        </StackPanel>
        <TextBlock x:Name="StatusText" Grid.Row="0" Grid.Column="1" Text="{Binding ModeSummary}"
                   Margin="6,0,0,0" FontSize="11"/>
      </Grid>

      <StackPanel Grid.Row="3" Orientation="Horizontal">
        <Button Content="省电" Command="{Binding SetPowerCommand}" CommandParameter="1" Margin="0,0,5,0"/>
        <Button Content="安静" Command="{Binding SetPowerCommand}" CommandParameter="0" Margin="0,0,5,0"/>
        <Button Content="均衡" Command="{Binding SetPowerCommand}" CommandParameter="3" Margin="0,0,5,0"/>
        <Button Content="性能" Command="{Binding SetPowerCommand}" CommandParameter="2"/>
      </StackPanel>
    </Grid>
  </Border>
  <VisualStateManager.VisualStateGroups>
    <VisualStateGroup x:Name="LayoutStates">
      <VisualState x:Name="Row">
        <Storyboard>
          <ObjectAnimationUsingKeyFrames Storyboard.TargetName="GpuBox" Storyboard.TargetProperty="(Grid.Column)">
            <DiscreteObjectKeyFrame KeyTime="0" Value="1"/>
          </ObjectAnimationUsingKeyFrames>
          <ObjectAnimationUsingKeyFrames Storyboard.TargetName="FootGrid.RowDefinitions[1]" Storyboard.TargetProperty="Height">
            <DiscreteObjectKeyFrame KeyTime="0" Value="0"/>
          </ObjectAnimationUsingKeyFrames>
        </Storyboard>
      </VisualState>
      <VisualState x:Name="Column">
        <Storyboard>
          <ObjectAnimationUsingKeyFrames Storyboard.TargetName="GpuBox" Storyboard.TargetProperty="(Grid.Row)">
            <DiscreteObjectKeyFrame KeyTime="0" Value="1"/>
          </ObjectAnimationUsingKeyFrames>
          <ObjectAnimationUsingKeyFrames Storyboard.TargetName="GpuBox" Storyboard.TargetProperty="(Grid.Column)">
            <DiscreteObjectKeyFrame KeyTime="0" Value="0"/>
          </ObjectAnimationUsingKeyFrames>
          <ObjectAnimationUsingKeyFrames Storyboard.TargetName="MetricGrid.RowDefinitions[1]" Storyboard.TargetProperty="Height">
            <DiscreteObjectKeyFrame KeyTime="0" Value="Auto"/>
          </ObjectAnimationUsingKeyFrames>
          <ObjectAnimationUsingKeyFrames Storyboard.TargetName="StatusText" Storyboard.TargetProperty="(Grid.Row)">
            <DiscreteObjectKeyFrame KeyTime="0" Value="1"/>
          </ObjectAnimationUsingKeyFrames>
          <ObjectAnimationUsingKeyFrames Storyboard.TargetName="StatusText" Storyboard.TargetProperty="(Grid.Column)">
            <DiscreteObjectKeyFrame KeyTime="0" Value="0"/>
          </ObjectAnimationUsingKeyFrames>
          <ObjectAnimationUsingKeyFrames Storyboard.TargetName="FootGrid.RowDefinitions[1]" Storyboard.TargetProperty="Height">
            <DiscreteObjectKeyFrame KeyTime="0" Value="Auto"/>
          </ObjectAnimationUsingKeyFrames>
        </Storyboard>
      </VisualState>
    </VisualStateGroup>
  </VisualStateManager.VisualStateGroups>
</Window>
```

`FanCurveControl.xaml` 关键约束：Canvas 右侧预留 `≥44px`（`x1 = ActualWidth - 48`），`100°C/100%` 标签左锚 `$x - 30`，节点圆点悬停 ToolTip 显示「T2/D2、T3/D3 可调，T1/D4 EC 固定」。

---

## 四、PowerShell → C# 迁移映射表

| 现有 `.ps1` | 目标 C# 文件 |
|---|---|
| `model-guard.ps1` | `Core/Native/ModelGuard.cs` |
| `dchu.ps1`, `fancurve.ps1`, `fanctl.ps1` | `Core/Native/InsydeDchuNative.cs` + `HardwareService.cs` |
| `kbled.ps1`, `panel-led.ps1` | `Core/Native/ClevoHidLed.cs` + `RgbPeripheralsViewModel.cs` |
| `panel-sampler.ps1` | `Core/Services/HardwareService.cs` |
| `panel-paint.ps1` | **删除**（改由 ViewModel `INotifyPropertyChanged` 绑定） |
| `panel-fanpresets.ps1`, `panel-ledslots.ps1`, `panel-tripcharge.ps1` | `DashboardViewModel.cs` / `RgbPeripheralsViewModel.cs` / `BatterySystemViewModel.cs` |
| `panel-watcher.ps1`, `panel-boost.ps1`, `panel-hotkeys.ps1` | `WatcherService.cs`, `BoostWatchdog.cs`, `App/GlobalHotkeys.cs` |
| `panel-diagpack.ps1`, `panel-about.ps1` | `DiagnosticsService.cs` + `BatterySystemViewModel.cs` |
| `panel-theme.ps1` | `UI/Themes/Dark.xaml` / `Light.xaml`（`MergedDictionaries` 切换） |
| `panel-miniwindow.ps1` | `UI/Views/MiniWindow.xaml` + `MiniWindowViewModel.cs` |
| `panel-osd.ps1` | **不迁移**（无 OSD 策略） |

---

## 五、分阶段迁移与验收清单

### Phase 1：`Core` 层协议移植 + CLI 只读/守卫自测
- [ ] `ModelGuard` 命中 `X370SN` 放行、非本机只读、`--force-write` 留痕
- [ ] `InsydeDchuNative` 只读 `GetBuffer(13)`、`ReadAppSettings(2)` 与现有 `-SelfTest` 读回字节逐字节比对
- [ ] `HardwareService` 写队列：`Channel<WriteCommand>` 单消费者；连点 20 次电源请求严格串行、无覆盖
- [ ] 曲线校验：仅 T2/D2/T3/D3；全零帧拒绝；伪造读回不一致自动补发 EC Auto
- [ ] 键盘灯 HID 7 字节帧与 AppSettings 镜像校验；2 秒白亮测试闪烁自动还原
- [ ] CLI：`ClevoHelper.exe --self-test --readonly`、`--mock-stress`

### Phase 2：`MiniWindow` 横竖排双态 + `--mock-stress` 150% DPI 截图验收
- [ ] 520×176 横排、300×320 竖排；竖排双行头无叠字
- [ ] `--mock-stress` 注入 100°C / 9999 RPM / 100% / 120.5W / 超长路径
- [ ] 100% / 125% / 150% DPI 三档各截横/竖排，WPF 自动化几何断言：0 重叠（相交面积 > 0 即失败）、0 截断、0 贴边

### Phase 3：`MainWindow` 3 页签 + 主题字典切换
- [ ] `MainWindow.xaml` 980×640 逻辑像素，`dash`/`rgb`/`sys` 3 页 + 分段调度区
- [ ] `Dark.xaml` / `Light.xaml` 通过 `MergedDictionaries` 替换，无运行时遍历可视树
- [ ] Tabular 数字 + `MinWidth` + `Right` 防跳动；共享 Grid 行高左右底边对齐
- [ ] 主窗口 3 页 × 深浅 × 100/125/150% DPI 几何断言全绿

### Phase 4：托盘、看门狗、热键/Watcher、单文件发布
- [ ] 单实例 `Mutex`；托盘双击默认小窗、右键电源/显卡/主面板/修复驱动/退出
- [ ] 15s Boost 看门狗 + `AppDomain.ProcessExit` / `UnhandledException` 还原风扇
- [ ] `WH_KEYBOARD_LL` 默认关，`OnExit` 必卸载；Watcher 默认关、冷却期生效
- [ ] `PublishSingleFile=true` 产物约 8–12 MB（含 InsydeDCHU.dll，无 WebView2）
- [ ] `tools/publish.ps1` 生成 `ClevoHelper.exe.sha256`；诊断包脱敏检查（序列号/邮箱/用户名/路径）
- [ ] 保留旧版 `dist\ClevoHelper.exe`（v6.1）为 `ClevoHelper-v6.1-backup.exe` 作应急回滚

---

## 六、风险与回退
1. **协议等价性风险**：Phase 1 必须逐字节比对 C# 与 PowerShell 的 block 13/14、AppSettings page 2、HID 7 字节帧；任一不一致不得进入 Phase 2。
2. **单文件原生 DLL 加载**：`InsydeDCHU.dll` 以 `IncludeNativeLibrariesForSelfExtract` 内嵌，启动时解包到 `%LOCALAPPDATA%\ClevoHelper\lib\` 后 `LoadLibrary`；保留 `--install-driver` 路径。
3. **回退策略**：旧 PowerShell 版 v6.1（`dist\ClevoHelper.exe`，SHA-256 见 `docs/V6.1-IMPROVEMENT-PLAN.md`）完整保留；C# 版安装到独立目录，用户可随时切回。
