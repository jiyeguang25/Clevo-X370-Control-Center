using System.Windows;

namespace ClevoHelper.App;

public partial class App : System.Windows.Application
{
    public static void ApplyTheme(string name)
    {
        var current = Current;
        if (current is null) return;
        var dict = current.Resources.MergedDictionaries.FirstOrDefault(d => d.Source?.OriginalString.Contains("Themes/") == true);
        var uri = name == "light"
            ? "pack://application:,,,/ClevoHelper.UI;component/Themes/Light.xaml"
            : "pack://application:,,,/ClevoHelper.UI;component/Themes/Dark.xaml";
        if (dict is not null) dict.Source = new Uri(uri);
        else current.Resources.MergedDictionaries.Insert(0, new ResourceDictionary { Source = new Uri(uri) });
    }
}
