using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using ClevoHelper.Core.Models;

namespace ClevoHelper.ViewModels;

/// <summary>主窗口状态：3 页签、主题、底部状态胶囊（Phase 3 扩展完整命令）。</summary>
public sealed partial class MainViewModel : ObservableObject
{
    private readonly SettingsModel _settings;

    public MainViewModel(SettingsModel settings) => _settings = settings;

    [ObservableProperty] private string _activeTab = "dash";
    [ObservableProperty] private bool _statusExpanded;
    [ObservableProperty] private string _statusShort = "读回校验一致 · 通道正常";
    [ObservableProperty] private string _statusFull = "InsydeDCHU → AcpiBridge (ACPI\\CLV0001) · 每次写入均读回校验";

    public bool IsDark => _settings.Theme != "light";

    [RelayCommand]
    private void SelectTab(string tab) => ActiveTab = tab switch { "rgb" => "rgb", "sys" => "sys", _ => "dash" };

    [RelayCommand]
    private void ToggleStatus() => StatusExpanded = !StatusExpanded;

    [RelayCommand]
    private void ToggleTheme()
    {
        _settings.Theme = IsDark ? "light" : "dark";
        OnPropertyChanged(nameof(IsDark));
    }
}
