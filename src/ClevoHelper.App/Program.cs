using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using ClevoHelper.Core.Models;
using ClevoHelper.Core.Native;
using ClevoHelper.UI.Views;
using ClevoHelper.ViewModels;

namespace ClevoHelper.App;

internal static class Program
{
    [STAThread]
    private static int Main(string[] args)
    {
        var app = new App();
        app.InitializeComponent();   // 自定义 StartupObject 时手动加载 App.xaml 资源字典
        if (args.Contains("--mock-stress"))
            return StressRunner.Run(args, app);

        // Phase 2 默认：仅展示托盘监控小窗（只读，不触发硬件写入）
        var guard = new ModelGuard(args);
        Console.WriteLine($"GUARD allowed={guard.IsAllowed} reason={guard.Reason}");
        var settings = new SettingsModel();
        var vm = new MiniWindowViewModel(settings, TelemetrySnapshot.Empty());
        var win = new MiniWindow(vm);
        app.Run(win);
        return 0;
    }
}

internal static class StressRunner
{
    public static int Run(string[] args, App app)
    {
        var outDir = args.SkipWhile(a => a != "--out").Skip(1).FirstOrDefault()
                     ?? Path.Combine(AppContext.BaseDirectory, "..", "..", "..", "..", "..", "artifacts", "csharp-phase2");
        outDir = Path.GetFullPath(outDir);
        outDir = Path.Combine(outDir, "run-" + DateTime.Now.ToString("HHmmss"));
        Directory.CreateDirectory(outDir);
        var theme = args.SkipWhile(a => a != "--theme").Skip(1).FirstOrDefault() ?? "dark";
        App.ApplyTheme(theme);

        var dpiSteps = new[] { 96, 120, 144 };   // 100% / 125% / 150%
        var layouts = new[] { "row", "column" };
        var failures = 0;

        foreach (var layout in layouts)
        {
            var settings = new SettingsModel { MiniLayout = layout, MiniOpacity = 100, MiniTopmost = 1 };
            var vm = new MiniWindowViewModel(settings, TelemetrySnapshot.Stress());
            var win = new MiniWindow(vm)
            {
                WindowStartupLocation = WindowStartupLocation.Manual,
                ShowActivated = false,
                Left = -20000,
                Top = -20000
            };
            win.Show();
            win.UpdateLayout();

            var issues = GeometryAudit(win);
            foreach (var issue in issues) { Console.WriteLine($"FAIL [{theme}/{layout}] {issue}"); failures++; }

            foreach (var dpi in dpiSteps)
            {
                var scale = dpi / 96.0;
                var w = (int)Math.Ceiling(win.ActualWidth * scale);
                var h = (int)Math.Ceiling(win.ActualHeight * scale);
                var rtb = new RenderTargetBitmap(w, h, dpi, dpi, PixelFormats.Pbgra32);
                rtb.Render((Visual)win.Content);
                var file = Path.Combine(outDir, $"mini-{theme}-{layout}-{dpi}.png");
                var enc = new PngBitmapEncoder();
                enc.Frames.Add(BitmapFrame.Create(rtb));
                using (var fs = File.Create(file)) enc.Save(fs);
                Console.WriteLine($"RENDER {Path.GetFileName(file)} {w}x{h} issues={issues.Count}");
            }
            win.Close();
        }

        Console.WriteLine(failures == 0 ? "PHASE2 STRESS PASS" : $"PHASE2 STRESS FAIL {failures}");
        return failures == 0 ? 0 : 1;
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
        var tbs = els.OfType<System.Windows.Controls.TextBlock>()
            .Where(e => e.Visibility == Visibility.Visible && e.ActualWidth > 0 && !string.IsNullOrEmpty(e.Text)).ToList();

        foreach (var tb in tbs)
        {
            var desired = tb.DesiredSize.Width - tb.Margin.Left - tb.Margin.Right;
            if (desired > tb.ActualWidth + 2)
                issues.Add($"CLIP {tb.Text} desire={desired:F0} actual={tb.ActualWidth:F0}");
            // 垂直裁切：检查是否超出最近 Border 卡片的内边界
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

    private static Rect RectOf(Visual el, Window win)
    {
        try
        {
            var p = el.TransformToVisual(win).Transform(new Point(0, 0));
            return new Rect(p.X, p.Y, ((FrameworkElement)el).ActualWidth, ((FrameworkElement)el).ActualHeight);
        }
        catch { return Rect.Empty; }
    }
}
