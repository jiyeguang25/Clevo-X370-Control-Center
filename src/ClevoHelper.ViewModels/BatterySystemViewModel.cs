using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using ClevoHelper.Core.Models;
using ClevoHelper.Core.Services;

namespace ClevoHelper.ViewModels;

/// <summary>电池与系统：充电策略、旅途临时满充、9 核心开关、运维工具。</summary>
public sealed partial class BatterySystemViewModel : ObservableObject
{
    private readonly HardwareService _hw;
    [ObservableProperty] private int _chargerMode = 1;   // 0=max,1=rec,2=custom
    [ObservableProperty] private bool _tripFullCharge;
    [ObservableProperty] private bool _autoStart = true;
    [ObservableProperty] private bool _startToTray = true;
    [ObservableProperty] private bool _miniWindow = true;
    [ObservableProperty] private bool _idleAuto;
    [ObservableProperty] private bool _isDark = true;
    [ObservableProperty] private bool _trayDrawer = true;
    [ObservableProperty] private bool _hotkeys;
    [ObservableProperty] private bool _boost;
    [ObservableProperty] private bool _watcher;

    public BatterySystemViewModel(HardwareService hw) => _hw = hw;

    [RelayCommand]
    private void SetCharger(int mode) => ChargerMode = mode;

    [RelayCommand]
    private void ToggleTripFull() => TripFullCharge = !TripFullCharge;
}
