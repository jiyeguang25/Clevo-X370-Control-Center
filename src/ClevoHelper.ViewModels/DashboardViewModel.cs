using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using ClevoHelper.Core.Models;
using ClevoHelper.Core.Services;

namespace ClevoHelper.ViewModels;

/// <summary>仪表盘：4 性能释放模式、场景、风扇模式、分段调度区。</summary>
public sealed partial class DashboardViewModel : ObservableObject
{
    private readonly HardwareService _hw;
    [ObservableProperty] private int _activePower = 2;
    [ObservableProperty] private int _activeFan = 6;
    [ObservableProperty] private string _curveHealth = "曲线正常（偏差 0.0%）";
    [ObservableProperty] private int _segment;

    public DashboardViewModel(HardwareService hw) => _hw = hw;

    [RelayCommand]
    private void SetPower(int mode)
    {
        ActivePower = mode;
        _ = _hw.EnqueueAsync(new WriteCommand(WriteKind.Power, Mode: mode, Label: $"电源 {mode}"));
    }

    [RelayCommand]
    private void SetFan(int mode)
    {
        ActiveFan = mode;
        _ = _hw.EnqueueAsync(new WriteCommand(WriteKind.Fan, Mode: mode, Label: $"风扇 {mode}"));
    }

    [RelayCommand]
    private void SelectSegment(int index) => Segment = Math.Clamp(index, 0, 2);
}
