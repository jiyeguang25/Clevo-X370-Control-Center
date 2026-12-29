using System.Windows.Forms;
using ClevoHelper.Core.Models;
using ClevoHelper.Core.Services;

namespace ClevoHelper.App;

/// <summary>系统托盘：双击默认开监控小窗，右键保留电源/显卡/主面板/修复驱动/退出。</summary>
public sealed class TrayHost : IDisposable
{
    private readonly NotifyIcon _icon;
    private readonly HardwareService _hw;
    private readonly Action _showMain;
    private readonly Action _showMini;
    private readonly Func<bool> _isMiniVisible;
    private readonly Func<bool> _isMiniDrawer;
    private readonly Action _exit;

    public TrayHost(HardwareService hw, Action showMain, Action showMini, Func<bool> isMiniVisible,
                    Func<bool> isMiniDrawer, Action exit)
    {
        _hw = hw; _showMain = showMain; _showMini = showMini;
        _isMiniVisible = isMiniVisible; _isMiniDrawer = isMiniDrawer; _exit = exit;

        _icon = new NotifyIcon { Icon = System.Drawing.SystemIcons.Application, Text = "ClevoHelper", Visible = true };
        var menu = new ContextMenuStrip();

        var mini = menu.Items.Add("性能监控小窗");
        mini.Click += (_, _) => _showMini();
        var main = menu.Items.Add("显示主面板");
        main.Click += (_, _) => _showMain();
        menu.Items.Add("-");

        var power = (ToolStripMenuItem)menu.Items.Add("电源模式");
        foreach (var (id, label) in new[] { (1, "省电"), (0, "安静"), (3, "均衡"), (2, "性能") })
        {
            var item = power.DropDownItems.Add(label);
            var mode = id;
            item.Click += (_, _) => _ = _hw.EnqueueAsync(new WriteCommand(WriteKind.Power, Mode: mode, Label: $"托盘:{label}"));
        }
        var gpu = (ToolStripMenuItem)menu.Items.Add("显卡模式（重启后生效）");
        foreach (var (id, label) in new[] { (1, "核显"), (2, "独显"), (4, "动态") })
        {
            var item = gpu.DropDownItems.Add(label);
            var mode = id;
            item.Click += (_, _) =>
            {
                var r = MessageBox.Show($"暂存显卡模式「{label}」？\n\n重启后才会生效，本面板不会自动重启。",
                    "ClevoHelper", MessageBoxButtons.YesNo, MessageBoxIcon.Question);
                if (r == DialogResult.Yes)
                    _ = _hw.EnqueueAsync(new WriteCommand(WriteKind.Gpu, Mode: mode,
                        Frame: new byte[] { 0x15, (byte)mode }, Label: $"暂存:{label}"));
            };
        }
        menu.Items.Add("-");
        var fix = menu.Items.Add("修复 DCHU 驱动…");
        fix.Click += (_, _) => MessageBox.Show("请以管理员运行 Install-DchuDriver.ps1 -Apply  repair AcpiBridge。", "ClevoHelper");
        var exitItem = menu.Items.Add("退出");
        exitItem.Click += (_, _) => _exit();

        _icon.ContextMenuStrip = menu;
        _icon.MouseDoubleClick += (_, _) =>
        {
            if (_isMiniDrawer()) _showMini();
            else _showMain();
        };
    }

    public void Dispose() => _icon.Dispose();
}
