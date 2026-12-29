using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using ClevoHelper.Core.Models;
using ClevoHelper.Core.Native;
using ClevoHelper.Core.Services;
using ClevoHelper.UI.Views;
using ClevoHelper.ViewModels;

namespace ClevoHelper.App;

internal static class Program
{
    private const string MutexName = @"Local\ClevoHelper.Panel.CSharp";

    [STAThread]
    private static int Main(string[] args)
    {
        using var mutex = new Mutex(false, MutexName, out var createdNew);
        if (!createdNew && !args.Contains("--mock-stress"))
        {
            Console.WriteLine("ClevoHelper 已在运行");
            return 0;
        }

        var app = new App();
        app.InitializeComponent();   // 自定义 StartupObject 时手动加载 App.xaml 资源字典
        if (args.Contains("--mock-stress"))
            return StressRunner.Run(args, app);
        if (args.Contains("--smoke"))
            return SmokeTest.Run(args, app);

        var ctx = AppHost.Start(args, app);
        app.Run(ctx.MainWindow);
        ctx.Dispose();
        return 0;
    }
}

/// <summary>运行时组合根：单实例、硬件服务、MVVM、托盘、热键、看门狗、Watcher。</summary>
internal sealed class AppHost : IDisposable
{
    private readonly ModelGuard _guard;
    private readonly InsydeDchuNative _dchu;
    private readonly ClevoHidLed _led;
    private readonly HardwareService _hw;
    private readonly BoostWatchdog _boost;
    private readonly TrayHost _tray;
    private readonly GlobalHotkeys _hotkeys;
    private readonly WatcherService _watcher;
    private readonly MiniWindow _mini;
    private readonly SettingsModel _settings;

    public MainWindow MainWindow { get; }

    private AppHost(string[] args, App app, SettingsModel settings)
    {
        _settings = settings;
        _guard = new ModelGuard(args);
        var dll = FindDchuDll();
        _dchu = new InsydeDchuNative(_guard, dll);
        _led = new ClevoHidLed(_guard);
        _hw = new HardwareService(_guard, _dchu, _led);
        _boost = new BoostWatchdog(_dchu, _guard, settings.BoostWatchdogSec);
        _watcher = new WatcherService(_hw, _guard);

        var mainVm = new MainViewModel(settings);
        var miniVm = new MiniWindowViewModel(settings, TelemetrySnapshot.Empty());
        mainVm.ThemeChanged += (_, name) => App.ApplyTheme(name);
        _hw.SnapshotPublished += (_, s) =>
        {
            mainVm.ApplySnapshot(s);
            miniVm.ApplySnapshot(s);
        };
        MainWindow = new MainWindow(mainVm);
        _mini = new MiniWindow(miniVm);
        _mini.PowerRequested += (_, mode) => _ = _hw.EnqueueAsync(new WriteCommand(WriteKind.Power, Mode: mode, Label: "小窗快切"));
        miniVm.CloseRequested += (_, _) => _mini.Hide();

        _tray = new TrayHost(_hw,
            () => { MainWindow.Show(); MainWindow.Activate(); },
            () => { _mini.Show(); _mini.Activate(); },
            () => _mini.IsVisible,
            () => settings.MiniDrawer == 1,
            () => { _hw.DisposeAsync().AsTask().GetAwaiter().GetResult(); app.Shutdown(); });

        _hotkeys = new GlobalHotkeys(mode => _ = _hw.EnqueueAsync(new WriteCommand(WriteKind.Power, Mode: mode, Label: "热键")));
        if (settings.Hotkeys.TryGetValue("Enabled", out var enabled) && enabled.GetInt32() == 1)
            _hotkeys.Install();
        _hw.StartAsync().GetAwaiter().GetResult();
        _watcher.Start(settings.Watchers, settings.WatcherEngine == 1);
        if (settings.StartToTray && !args.Contains("--show-window")) MainWindow.Hide();
        else MainWindow.Show();
        if (settings.MiniWindow == 1) _mini.Show();
    }

    public static AppHost Start(string[] args, App app)
    {
        var settingsPath = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ClevoHelper", "settings.json");
        return new AppHost(args, app, SettingsModel.Load(settingsPath));
    }

    public (bool GuardAllowed, bool HotkeysInstalled, bool TrayReady) Status =>
        (_guard.IsAllowed, _hotkeys.Installed, _tray is not null);

    private static string FindDchuDll()
    {
        var candidates = new[]
        {
            Path.Combine(AppContext.BaseDirectory, "InsydeDCHU.dll"),
            @"C:\Users\yeguang\DSH\ClevoHelper\src\lib\InsydeDCHU.dll",
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ClevoHelper", "lib", "InsydeDCHU.dll")
        };
        return candidates.FirstOrDefault(File.Exists)
               ?? throw new FileNotFoundException("找不到 InsydeDCHU.dll");
    }

    public void Dispose()
    {
        _watcher.Stop();
        _hotkeys.Dispose();
        _tray.Dispose();
        _boost.Dispose();
        _hw.DisposeAsync().AsTask().GetAwaiter().GetResult();
        _led.Dispose();
        _dchu.Dispose();
    }
}

internal static class SmokeTest
{
    public static int Run(string[] args, App app)
    {
        using var host = AppHost.Start(args, app);
        var (guard, hotkeys, tray) = host.Status;
        Console.WriteLine($"SMOKE guard={guard} hotkeys={hotkeys} tray={tray} main={host.MainWindow.Width}x{host.MainWindow.Height}");
        Console.WriteLine("PHASE4 SMOKE PASS");
        Environment.Exit(0);
        return 0;
    }
}

internal static class StressRunner
{
    private static readonly int[] DpiSteps = { 96, 120, 144 };   // 100% / 125% / 150%

    public static int Run(string[] args, App app)
    {
        var outDir = args.SkipWhile(a => a != "--out").Skip(1).FirstOrDefault()
                     ?? Path.Combine(AppContext.BaseDirectory, "artifacts", "csharp-phase3");
        outDir = Path.GetFullPath(Path.Combine(outDir, "run-" + DateTime.Now.ToString("HHmmss")));
        Directory.CreateDirectory(outDir);
        var theme = args.SkipWhile(a => a != "--theme").Skip(1).FirstOrDefault() ?? "dark";
        App.ApplyTheme(theme);

        var failures = RenderMini(theme, outDir) + RenderMain(theme, outDir);
        Console.WriteLine(failures == 0 ? "STRESS PASS" : $"STRESS FAIL {failures}");
        return failures == 0 ? 0 : 1;
    }

    private static int RenderMini(string theme, string outDir)
    {
        var failures = 0;
        foreach (var layout in new[] { "row", "column" })
        {
            var settings = new SettingsModel { MiniLayout = layout, MiniOpacity = 100, MiniTopmost = 1 };
            var vm = new MiniWindowViewModel(settings, TelemetrySnapshot.Stress());
            var win = new MiniWindow(vm)
            {
                WindowStartupLocation = WindowStartupLocation.Manual,
                ShowActivated = false, Left = -20000, Top = -20000
            };
            win.Show();
            win.UpdateLayout();
            var issues = GeometryAudit(win);
            foreach (var issue in issues) { Console.WriteLine($"FAIL [{theme}/mini-{layout}] {issue}"); failures++; }
            SaveScaled(win, outDir, $"mini-{theme}-{layout}", issues.Count);
            win.Close();
        }
        return failures;
    }

    private static int RenderMain(string theme, string outDir)
    {
        var failures = 0;
        var settings = new SettingsModel { Theme = theme };
        var vm = new MainViewModel(settings);
        vm.ApplySnapshot(TelemetrySnapshot.Stress());
        vm.ThemeChanged += (_, name) => App.ApplyTheme(name);
        var win = new MainWindow(vm)
        {
            WindowStartupLocation = WindowStartupLocation.Manual,
            ShowActivated = false, Left = -20000, Top = -20000
        };
        win.Show();
        win.UpdateLayout();

        foreach (var tab in new[] { "dash", "rgb", "sys" })
        {
            vm.SelectTabCommand.Execute(tab);
            win.UpdateLayout();
            var segments = tab == "dash" ? new[] { 0, 1, 2 } : new[] { -1 };
            foreach (var seg in segments)
            {
                if (seg >= 0) vm.SelectSegmentCommand.Execute(seg);
                win.UpdateLayout();
                var suffix = seg >= 0 ? $"dash-seg{seg}" : tab;
                var issues = GeometryAudit(win);
                foreach (var issue in issues) { Console.WriteLine($"FAIL [{theme}/{suffix}] {issue}"); failures++; }
                SaveScaled(win, outDir, $"main-{theme}-{suffix}", issues.Count);
            }
        }
        win.Close();
        return failures;
    }

    private static void SaveScaled(Window win, string outDir, string prefix, int issues)
    {
        foreach (var dpi in DpiSteps)
        {
            var scale = dpi / 96.0;
            var w = (int)Math.Ceiling(win.ActualWidth * scale);
            var h = (int)Math.Ceiling(win.ActualHeight * scale);
            var rtb = new RenderTargetBitmap(w, h, dpi, dpi, PixelFormats.Pbgra32);
            rtb.Render((Visual)win.Content);
            var file = Path.Combine(outDir, $"{prefix}-{dpi}.png");
            var enc = new PngBitmapEncoder();
            enc.Frames.Add(BitmapFrame.Create(rtb));
            using (var fs = File.Create(file)) enc.Save(fs);
            Console.WriteLine($"RENDER {Path.GetFileName(file)} {w}x{h} issues={issues}");
        }
    }

    private static List<string> GeometryAudit(Window win)
    {
        var issues = new List<string>();
        var els = new List<DependencyObject>();
        var q = new Queue<DependencyObject>();
        q.Enqueue((DependencyObject)win.Content);
        while (q.Count > 0)
        {
            var e = q.Dequeue();
            els.Add(e);
            var c = VisualTreeHelper.GetChildrenCount(e);
            for (var i = 0; i < c; i++) q.Enqueue(VisualTreeHelper.GetChild(e, i));
        }
        var tbs = els.OfType<TextBlock>()
            .Where(e => IsEffectivelyVisible(e) && e.ActualWidth > 0 && !string.IsNullOrEmpty(e.Text)).ToList();

        foreach (var tb in tbs)
        {
            var desired = tb.DesiredSize.Width - tb.Margin.Left - tb.Margin.Right;
            if (desired > tb.ActualWidth + 2)
                issues.Add($"CLIP {tb.Text} desire={desired:F0} actual={tb.ActualWidth:F0}");
            var r = RectOf(tb, win);
            DependencyObject? p = VisualTreeHelper.GetParent(tb);
            while (p is not null and not Border) p = VisualTreeHelper.GetParent(p);
            if (p is Border card && card.Padding.Bottom > 0)
            {
                var cr = RectOf(card, win);
                if (r.Bottom > cr.Bottom - card.Padding.Bottom + 1)
                    issues.Add($"VCLIP {tb.Text} bottom={r.Bottom:F0} cardBottom={cr.Bottom:F0}");
            }
        }
        for (var i = 0; i < tbs.Count; i++)
        {
            var r1 = RectOf(tbs[i], win);
            for (var j = i + 1; j < tbs.Count; j++)
            {
                var r2 = RectOf(tbs[j], win);
                var inter = Rect.Intersect(r1, r2);
                if (!inter.IsEmpty && inter.Width * inter.Height > 0)
                    issues.Add($"OVERLAP {tbs[i].Text} x {tbs[j].Text}");
            }
        }
        return issues;
    }

    private static bool IsEffectivelyVisible(DependencyObject el)
    {
        var cur = el;
        while (cur is not null)
        {
            if (cur is UIElement u && u.Visibility != Visibility.Visible) return false;
            cur = VisualTreeHelper.GetParent(cur);
        }
        return true;
    }

    private static Rect RectOf(Visual el, Window win)
    {
        try
        {
            var p = el.TransformToVisual(win).Transform(new System.Windows.Point(0, 0));
            return new Rect(p.X, p.Y, ((FrameworkElement)el).ActualWidth, ((FrameworkElement)el).ActualHeight);
        }
        catch { return Rect.Empty; }
    }
}
