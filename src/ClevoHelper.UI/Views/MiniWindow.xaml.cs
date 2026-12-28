using System.Windows;
using ClevoHelper.ViewModels;

namespace ClevoHelper.UI.Views;

public partial class MiniWindow : Window
{
    private readonly MiniWindowViewModel _vm;

    public MiniWindow(MiniWindowViewModel vm)
    {
        InitializeComponent();
        _vm = vm;
        DataContext = vm;
        _vm.CloseRequested += (_, _) => Close();
        _vm.LayoutChanged += (_, _) => ApplyLayout();
        _vm.SetPowerRequested += (_, mode) => PowerRequested?.Invoke(this, (int)mode);
        ApplyLayout();
    }

    /// <summary>4 档电源快切事件，由 App 层转发至 HardwareService 写队列。</summary>
    public event EventHandler<int>? PowerRequested;

    private void ApplyLayout()
    {
        var column = _vm.IsColumn;
        RowLayout.Visibility = column ? Visibility.Collapsed : Visibility.Visible;
        ColumnLayout.Visibility = column ? Visibility.Visible : Visibility.Collapsed;
        Width = column ? 300 : 520;
        Height = column ? 320 : 196;
        Topmost = _vm.TopmostLabel == "置顶";
        UpdateLayout();
    }
}
