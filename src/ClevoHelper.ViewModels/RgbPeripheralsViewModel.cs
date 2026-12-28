using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using ClevoHelper.Core.Models;
using ClevoHelper.Core.Services;

namespace ClevoHelper.ViewModels;

/// <summary>灯效与外设：模式/预设/测试闪烁/5 快捷设备开关/复制配置。</summary>
public sealed partial class RgbPeripheralsViewModel : ObservableObject
{
    private readonly HardwareService _hw;
    [ObservableProperty] private string _activeMode = "波动";
    [ObservableProperty] private string _activeState = "当前生效：波动（颜色下方选择立即写入）";
    [ObservableProperty] private bool _testBlinkActive;
    [ObservableProperty] private bool _touchpad = true;
    [ObservableProperty] private bool _winKey = true;
    [ObservableProperty] private bool _fnLock;
    [ObservableProperty] private bool _winFnSwap;
    [ObservableProperty] private bool _numLock = true;
    [ObservableProperty] private string _cpuSummary = "13th Gen Intel(R) Core(TM) i9-13900HX";
    [ObservableProperty] private string _ramSummary = "32 GB";
    [ObservableProperty] private string _modelSummary = "X17 Pro Max";
    [ObservableProperty] private string _biosSummary = "1.07.10TCOLO";
    [ObservableProperty] private string _serialSummary = "NKX370SNVG0000003C00530";
    [ObservableProperty] private string _windowsSummary = "Microsoft Windows 11 Home China 10.0.26300";

    public RgbPeripheralsViewModel(HardwareService hw) => _hw = hw;

    [RelayCommand]
    private void SetMode(string mode) => ActiveMode = mode;

    [RelayCommand]
    private async Task TestBlinkAsync()
    {
        if (TestBlinkActive) return;
        TestBlinkActive = true;
        try
        {
            await _hw.EnqueueAsync(new WriteCommand(WriteKind.Led, Frame: new byte[] { 0xCC, 0x01, 255, 255, 255, 10, 0 }, Label: "测试闪烁"));
            await Task.Delay(2000);
            await _hw.EnqueueAsync(new WriteCommand(WriteKind.Led, Frame: new byte[] { 0xCC, 0x00, 0x0C, 0, 0, 0, 0 }, Label: "测试闪烁还原"));
        }
        finally { TestBlinkActive = false; }
    }
}
