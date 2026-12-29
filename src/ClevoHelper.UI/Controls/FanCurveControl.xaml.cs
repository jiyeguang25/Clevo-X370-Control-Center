using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Shapes;

namespace ClevoHelper.UI.Controls;

/// <summary>4 节点风扇曲线：Canvas 右侧预留 44px 给 100°C/100% 标签与节点，仅 T2/D2、T3/D3 可调。</summary>
public partial class FanCurveControl : UserControl
{
    private int _t2 = 60, _d2 = 45, _t3 = 85, _d3 = 60;
    private double _cpuTemp = 77;

    public FanCurveControl()
    {
        InitializeComponent();
        UpdateTexts();
    }

    public void SetSnapshot(double? cpuTemp, int[]? runtimeT, int[]? runtimeRaw)
    {
        _cpuTemp = cpuTemp ?? 0;
        if (runtimeT is { Length: >= 4 } && runtimeRaw is { Length: >= 4 })
        {
            _t2 = Snap(runtimeT[1], 45, 95); _t3 = Snap(runtimeT[2], 45, 95);
            _d2 = Snap(Percent(runtimeRaw[1]), 30, 100); _d3 = Snap(Percent(runtimeRaw[2]), 30, 100);
            if (_t3 <= _t2) _t3 = Math.Min(95, _t2 + 5);
            if (_d3 < _d2) _d3 = _d2;
            UpdateTexts();
        }
        Redraw();
    }

    private static int Snap(int v, int min, int max) => Math.Clamp((int)(Math.Round(v / 5.0) * 5), min, max);
    private static int Percent(int raw) => (int)Math.Round(raw / 255.0 * 100);

    private void UpdateTexts()
    {
        T2Val.Text = $"{_t2}°C"; D2Val.Text = $"{_d2}%";
        T3Val.Text = $"{_t3}°C"; D3Val.Text = $"{_d3}%";
    }

    private void CurveCanvas_SizeChanged(object sender, SizeChangedEventArgs e) => Redraw();

    private void Redraw()
    {
        var w = CurveCanvas.ActualWidth;
        var h = CurveCanvas.ActualHeight;
        if (w < 80 || h < 40) return;
        CurveCanvas.Children.Clear();
        var x0 = 28.0; var x1 = w - 44.0; var y0 = 12.0; var y1 = h - 18.0;
        double MapX(double t) => x0 + (t - 30.0) / 70.0 * (x1 - x0);
        double MapY(double d) => y1 - d / 100.0 * (y1 - y0);
        var grid = TryFindResource("Border.Subtle") as Brush ?? Brushes.Gray;
        var text = TryFindResource("Text.Muted") as Brush ?? Brushes.Gray;
        var line = TryFindResource("Accent.Primary") as Brush ?? Brushes.SteelBlue;
        var warn = TryFindResource("Accent.Warn") as Brush ?? Brushes.Goldenrod;

        foreach (var d in new[] { 25, 50, 75, 100 })
        {
            var y = MapY(d);
            CurveCanvas.Children.Add(new Line { X1 = x0, X2 = x1, Y1 = y, Y2 = y, Stroke = grid, StrokeThickness = 1 });
            AddLabel($"{d}%", 2, y - 6, text, 9);
        }
        foreach (var t in new[] { 40, 60, 80, 100 })
        {
            var x = MapX(t);
            CurveCanvas.Children.Add(new Line { X1 = x, X2 = x, Y1 = y0, Y2 = y1, Stroke = grid, StrokeThickness = 1 });
            AddLabel($"{t}°C", t == 100 ? x - 30 : x - 11, y1 + 3, text, 9);
        }
        var cx = MapX(Math.Clamp(_cpuTemp, 30, 100));
        var dash = new Line { X1 = cx, X2 = cx, Y1 = y0, Y2 = y1, Stroke = warn, StrokeThickness = 1, StrokeDashArray = new DoubleCollection { 4, 3 } };
        CurveCanvas.Children.Add(dash);
        AddLabel($"现在 {_cpuTemp:N0}°C", cx > x1 - 90 ? cx - 62 : cx + 4, 1, warn, 9);

        var pts = new[]
        {
            (40, 28), (_t2, _d2), (_t3, _d3), (100, 100)
        };
        var poly = new Polyline { Stroke = line, StrokeThickness = 2, StrokeLineJoin = PenLineJoin.Round };
        foreach (var (t, d) in pts)
        {
            var px = MapX(t); var py = MapY(d);
            poly.Points.Add(new Point(px, py));
            var dot = new Ellipse { Width = 8, Height = 8, Fill = line, Stroke = Brushes.White, StrokeThickness = 1, Cursor = System.Windows.Input.Cursors.Hand };
            dot.ToolTip = $"{t}°C → {d}%（T1/D1、T4/D4 由 EC 固定，仅 T2/D2、T3/D3 可调）";
            Canvas.SetLeft(dot, px - 4); Canvas.SetTop(dot, py - 4);
            CurveCanvas.Children.Add(dot);
            AddLabel($"{t}°/{d}%", Math.Min(px + 6, x1 - 50), Math.Max(1, py - 14), text, 9);
        }
        CurveCanvas.Children.Add(poly);
    }

    private void AddLabel(string s, double x, double y, Brush fg, double size)
    {
        var tb = new TextBlock { Text = s, Foreground = fg, FontSize = size, FontFamily = new FontFamily("Consolas") };
        Canvas.SetLeft(tb, x); Canvas.SetTop(tb, y);
        CurveCanvas.Children.Add(tb);
    }

    private void Step(string which, int delta)
    {
        switch (which)
        {
            case "T2": _t2 = Math.Clamp(_t2 + delta, 45, _t3 - 5); break;
            case "T3": _t3 = Math.Clamp(_t3 + delta, _t2 + 5, 95); break;
            case "D2": _d2 = Math.Clamp(_d2 + delta, 30, _d3); break;
            case "D3": _d3 = Math.Clamp(_d3 + delta, _d2, 100); break;
        }
        UpdateTexts(); Redraw();
    }
    private void Node2TMinus_Click(object s, RoutedEventArgs e) => Step("T2", -5);
    private void Node2TPlus_Click(object s, RoutedEventArgs e) => Step("T2", 5);
    private void Node2DMinus_Click(object s, RoutedEventArgs e) => Step("D2", -5);
    private void Node2DPlus_Click(object s, RoutedEventArgs e) => Step("D2", 5);
    private void Node3TMinus_Click(object s, RoutedEventArgs e) => Step("T3", -5);
    private void Node3TPlus_Click(object s, RoutedEventArgs e) => Step("T3", 5);
    private void Node3DMinus_Click(object s, RoutedEventArgs e) => Step("D3", -5);
    private void Node3DPlus_Click(object s, RoutedEventArgs e) => Step("D3", 5);

    private void PresetQuiet_Click(object s, RoutedEventArgs e) { _t2 = 60; _d2 = 45; _t3 = 85; _d3 = 60; UpdateTexts(); Redraw(); }
    private void PresetBalanced_Click(object s, RoutedEventArgs e) { _t2 = 60; _d2 = 55; _t3 = 85; _d3 = 75; UpdateTexts(); Redraw(); }
    private void PresetFull_Click(object s, RoutedEventArgs e) { _t2 = 55; _d2 = 70; _t3 = 80; _d3 = 95; UpdateTexts(); Redraw(); }
    private void PresetCustom_Click(object s, RoutedEventArgs e) => Redraw();
    private void Apply_Click(object s, RoutedEventArgs e) => FrameReady?.Invoke(this, BuildFrame());
    private void Save_Click(object s, RoutedEventArgs e) => SaveRequested?.Invoke(this, BuildFrame());
    private void Reset_Click(object s, RoutedEventArgs e) { _t2 = 60; _d2 = 45; _t3 = 85; _d3 = 60; UpdateTexts(); Redraw(); }
    private void Revert_Click(object s, RoutedEventArgs e) => RevertRequested?.Invoke(this, EventArgs.Empty);

    private byte[] BuildFrame()
    {
        var f = new byte[256];
        f[0] = 41; f[16] = 40; f[17] = 71;
        f[18] = (byte)_t2; f[19] = (byte)Math.Round(_d2 / 100.0 * 255);
        f[20] = (byte)_t3; f[21] = (byte)Math.Round(_d3 / 100.0 * 255);
        f[22] = 100; f[23] = 255;
        return f;
    }

    public event EventHandler<byte[]>? FrameReady;
    public event EventHandler<byte[]>? SaveRequested;
    public event EventHandler? RevertRequested;
}
