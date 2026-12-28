using System.Windows;
using ClevoHelper.ViewModels;

namespace ClevoHelper.UI.Views;

public partial class MainWindow : Window
{
    public MainWindow(MainViewModel vm)
    {
        InitializeComponent();
        DataContext = vm;
    }
}
