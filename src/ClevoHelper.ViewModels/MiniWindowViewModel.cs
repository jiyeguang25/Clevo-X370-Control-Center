using System.Globalization;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using ClevoHelper.Core.Models;

namespace ClevoHelper.ViewModels;

/// <summary>托盘监控小窗视图模型：复用 HardwareService 同一份快照，绝不另开 DCHU 通道。</summary>
public sealed partial class MiniWindowViewModel : ObservableObject
{
    private readonly SettingsModel _settings;
    private TelemetrySnapshot _snap = TelemetrySnapshot.Empty();

    public MiniWindowViewModel(SettingsModel settings, TelemetrySnapshot? initial = null)
    {
        _settings = settings;
        if (initial is not null) _snap = initial;
        UpdateLayoutFlags();
    }

    public void ApplySnapshot(TelemetrySnapshot s)
    {
        _snap = s;
        OnPropertyChanged(nameof(CpuTempText));
        OnPropertyChanged(nameof(CpuUtilText));
        OnPropertyChanged(nameof(CpuDetail));
        OnPropertyChanged(nameof(CpuUtil));
        OnPropertyChanged(nameof(GpuTempText));
        OnPropertyChanged(nameof(GpuUtilText));
        OnPropertyChanged(nameof(GpuDetail));
        OnPropertyChanged(nameof(GpuUtil));
        OnPropertyChanged(nameof(MemText));
        OnPropertyChanged(nameof(MemPercent));
        OnPropertyChanged(nameof(ModeSummary));
    }

    // ---- 数值：固定宽度 + 右对齐，配合等宽数字样式防横向跳动 ----
    public string CpuTempText => _snap.CpuTemp is { } t ? $"{t:N0}°C" : "--°C";
    public string CpuUtilText => _snap.CpuUtil is { } u ? $"{u:N0}%" : "--%";
    public double CpuUtil => _snap.CpuUtil ?? 0;
    public string CpuDetail => _snap.CpuMhz is { } m && _snap.CpuWatts is { } w && _snap.CpuFanRpm is { } r
        ? $"{m:N0}MHz · {w:N0}W · {r}RPM" : "--MHz · --W · --RPM";

    public string GpuTempText => _snap.GpuTemp is { } t ? $"{t:N0}°C" : "--°C";
    public string GpuUtilText => _snap.GpuUtil is { } u ? $"{u:N0}%" : "--%";
    public double GpuUtil => _snap.GpuUtil ?? 0;
    public string GpuDetail => _snap.GpuMhz is { } m && _snap.GpuWatts is { } w && _snap.GpuFanRpm is { } r
        ? $"{m:N0}MHz · {w:N0}W · {r}RPM" : "--MHz · --W · --RPM";

    public string MemText => _snap.TotalRamMB > 0 && _snap.RamFreeMB >= 0
        ? $"内存 {MemPercent:N0}% · 已用 {(_snap.TotalRamMB - _snap.RamFreeMB) / 1024.0:N1}/{_snap.TotalRamMB / 1024.0:N1} GB"
        : "内存 --%";
    public double MemPercent => _snap.TotalRamMB > 0
        ? Math.Clamp(100.0 * (_snap.TotalRamMB - _snap.RamFreeMB) / _snap.TotalRamMB, 0, 100) : 0;

    public string ModeSummary => $"电源 {PowerName(_snap.PowerMode)} · 风扇 {FanName(_snap.FanMode)} · 电量 {_snap.BatteryPercent:N0}%";
    private static string PowerName(int m) => m switch { 1 => "省电", 0 => "安静", 3 => "均衡", 2 => "性能", _ => "--" };
    private static string FanName(int m) => m switch { 0 => "自动", 1 => "最大", 6 => "自定义", _ => "--" };

    // ---- 布局与显示设置 ----
    public bool IsColumn => _settings.MiniLayout == "column";
    public double RootOpacity => Math.Clamp(_settings.MiniOpacity / 100.0, 0.2, 1.0);
    public string LayoutLabel => IsColumn ? "竖排" : "横排";
    public string TopmostLabel => _settings.MiniTopmost == 1 ? "置顶" : "不置顶";
    public string FullscreenOnlyLabel => _settings.MiniFullscreenOnly == 1 ? "仅全屏" : "全屏";
    public string OpacityLabel => $"{_settings.MiniOpacity}%";

    public event EventHandler? CloseRequested;
    public event EventHandler? LayoutChanged;
    public event EventHandler<int>? SetPowerRequested;

    private void UpdateLayoutFlags()
    {
        OnPropertyChanged(nameof(IsColumn));
        OnPropertyChanged(nameof(LayoutLabel));
        OnPropertyChanged(nameof(TopmostLabel));
        OnPropertyChanged(nameof(FullscreenOnlyLabel));
        OnPropertyChanged(nameof(OpacityLabel));
        OnPropertyChanged(nameof(RootOpacity));
    }

    [RelayCommand]
    private void Close() => CloseRequested?.Invoke(this, EventArgs.Empty);

    [RelayCommand]
    private void ToggleLayout()
    {
        _settings.MiniLayout = IsColumn ? "row" : "column";
        UpdateLayoutFlags();
        LayoutChanged?.Invoke(this, EventArgs.Empty);
    }

    [RelayCommand]
    private void ToggleTopmost()
    {
        _settings.MiniTopmost = _settings.MiniTopmost == 1 ? 0 : 1;
        UpdateLayoutFlags();
    }

    [RelayCommand]
    private void ToggleFullscreenOnly()
    {
        _settings.MiniFullscreenOnly = _settings.MiniFullscreenOnly == 1 ? 0 : 1;
        UpdateLayoutFlags();
    }

    [RelayCommand]
    private void CycleOpacity()
    {
        _settings.MiniOpacity = _settings.MiniOpacity switch { 100 => 75, 75 => 50, 50 => 30, _ => 100 };
        UpdateLayoutFlags();
    }

    [RelayCommand]
    private void SetPower(object? mode) => SetPowerRequested?.Invoke(this, Convert.ToInt32(mode, CultureInfo.InvariantCulture));
}
