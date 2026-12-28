using System.Globalization;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using ClevoHelper.Core.Models;

namespace ClevoHelper.ViewModels;

/// <summary>主窗口状态：3 页签、主题、分段调度区、底部状态胶囊。</summary>
public sealed partial class MainViewModel : ObservableObject
{
    private readonly SettingsModel _settings;

    public MainViewModel(SettingsModel settings) => _settings = settings;

    [ObservableProperty] private string _activeTab = "dash";
    [ObservableProperty] private int _dashSegment;
    [ObservableProperty] private bool _statusExpanded;
    [ObservableProperty] private string _statusShort = "读回校验一致 · 通道正常";
    [ObservableProperty] private string _statusFull = "InsydeDCHU → AcpiBridge (ACPI\\CLV0001) · 每次写入均读回校验";

    public bool IsDark => _settings.Theme != "light";
    public bool IsDash => ActiveTab == "dash";
    public bool IsRgb => ActiveTab == "rgb";
    public bool IsSys => ActiveTab == "sys";
    public bool IsCurveSegment => DashSegment == 0;
    public bool IsGpuSegment => DashSegment == 1;
    public bool IsStorageSegment => DashSegment == 2;

    // 模拟/真实遥测展示（Phase 3 渲染与绑定）
    [ObservableProperty] private string _cpuText = "100°C";
    [ObservableProperty] private string _cpuFreq = "6.00 GHz";
    [ObservableProperty] private string _cpuPower = "120 W";
    [ObservableProperty] private string _cpuLoad = "负载 100%";
    [ObservableProperty] private string _cpuFan = "风扇 9,999 RPM";
    [ObservableProperty] private string _cpuDuty = "100%";
    [ObservableProperty] private string _gpuText = "100°C";
    [ObservableProperty] private string _gpuFreq = "3,000 MHz";
    [ObservableProperty] private string _gpuPower = "250 W";
    [ObservableProperty] private string _gpuLoad = "负载 100%";
    [ObservableProperty] private string _gpuFan = "风扇 9,999 RPM";
    [ObservableProperty] private string _gpuDuty = "100%";
    [ObservableProperty] private string _memText = "已用 31.0 / 32.0 GB";
    [ObservableProperty] private string _memPct = "97%";
    [ObservableProperty] private string _diskText = "506 GB / 952 GB";
    [ObservableProperty] private string _brightness = "63%";
    [ObservableProperty] private string _refresh = "刷新率 240 Hz · 2560×1440";
    [ObservableProperty] private string _curveHealth = "曲线正常（偏差 0.0%）";
    [ObservableProperty] private string _logPath = @"...\artifacts\monitor-debug.log";

    public event EventHandler<string>? ThemeChanged;

    [RelayCommand]
    private void SelectTab(string tab)
    {
        ActiveTab = tab switch { "rgb" => "rgb", "sys" => "sys", _ => "dash" };
        OnPropertyChanged(nameof(IsDash));
        OnPropertyChanged(nameof(IsRgb));
        OnPropertyChanged(nameof(IsSys));
    }

    [RelayCommand]
    private void SelectSegment(object? index)
    {
        DashSegment = Math.Clamp(Convert.ToInt32(index, CultureInfo.InvariantCulture), 0, 2);
        OnPropertyChanged(nameof(IsCurveSegment));
        OnPropertyChanged(nameof(IsGpuSegment));
        OnPropertyChanged(nameof(IsStorageSegment));
    }

    [RelayCommand]
    private void ToggleStatus() => StatusExpanded = !StatusExpanded;

    [RelayCommand]
    private void ToggleTheme()
    {
        _settings.Theme = IsDark ? "light" : "dark";
        OnPropertyChanged(nameof(IsDark));
        ThemeChanged?.Invoke(this, _settings.Theme);
    }

    public void ApplySnapshot(TelemetrySnapshot s)
    {
        CpuText = s.CpuTemp is { } t ? $"{t:N0}°C" : "--°C";
        CpuFreq = s.CpuMhz is { } m ? $"{m / 1000.0:F2} GHz" : "-- GHz";
        CpuPower = s.CpuWatts is { } w ? $"{w:N0} W" : "-- W";
        CpuLoad = s.CpuUtil is { } u ? $"负载 {u:N0}%" : "负载 --";
        CpuFan = s.CpuFanRpm is { } r ? $"风扇 {r:N0} RPM" : "风扇 -- RPM";
        CpuDuty = s.CpuFanDuty is { } d ? $"{d:N0}%" : "--%";
        GpuText = s.GpuTemp is { } t2 ? $"{t2:N0}°C" : "--°C";
        GpuFreq = s.GpuMhz is { } m2 ? $"{m2:N0} MHz" : "-- MHz";
        GpuPower = s.GpuWatts is { } w2 ? $"{w2:N0} W" : "-- W";
        GpuLoad = s.GpuUtil is { } u2 ? $"负载 {u2:N0}%" : "负载 --";
        GpuFan = s.GpuFanRpm is { } r2 ? $"风扇 {r2:N0} RPM" : "风扇 -- RPM";
        GpuDuty = s.GpuFanDuty is { } d2 ? $"{d2:N0}%" : "--%";
        MemPct = s.TotalRamMB > 0 ? $"{Math.Clamp(100.0 * (s.TotalRamMB - s.RamFreeMB) / s.TotalRamMB, 0, 100):N0}%" : "--%";
        MemText = s.TotalRamMB > 0
            ? $"已用 {(s.TotalRamMB - s.RamFreeMB) / 1024.0:N1} / {s.TotalRamMB / 1024.0:N1} GB"
            : "已用 -- GB";
        LogPath = DiagnosticsSmartEllipsis(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ClevoHelper", "artifacts", "monitor-debug.log"));
    }

    private static string DiagnosticsSmartEllipsis(string path) =>
        path.Length <= 34 ? path : "...\\" + Path.GetFileName(Path.GetDirectoryName(path)) + "\\" + Path.GetFileName(path);
}
