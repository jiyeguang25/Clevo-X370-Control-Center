using System.Runtime.InteropServices;

namespace ClevoHelper.App;

/// <summary>WH_KEYBOARD_LL 全局热键（默认关闭，退出必卸载）。无 OSD，反馈走托盘小窗。</summary>
public sealed class GlobalHotkeys : IDisposable
{
    private const int WH_KEYBOARD_LL = 13;
    private const int WM_KEYDOWN = 0x0100;
    private delegate IntPtr LowLevelKeyboardProc(int nCode, IntPtr wParam, IntPtr lParam);

    [StructLayout(LayoutKind.Sequential)]
    private struct KBDLLHOOKSTRUCT { public int vkCode; public int scanCode; public int flags; public int time; public IntPtr dwExtraInfo; }

    [DllImport("user32.dll", CharSet = CharSet.Auto, SetLastError = true)]
    private static extern IntPtr SetWindowsHookEx(int idHook, LowLevelKeyboardProc lpfn, IntPtr hMod, uint dwThreadId);
    [DllImport("user32.dll", CharSet = CharSet.Auto, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool UnhookWindowsHookEx(IntPtr hhk);
    [DllImport("user32.dll", CharSet = CharSet.Auto)]
    private static extern IntPtr CallNextHookEx(IntPtr hhk, int nCode, IntPtr wParam, IntPtr lParam);
    [DllImport("kernel32.dll", CharSet = CharSet.Auto)]
    private static extern IntPtr GetModuleHandle(string? lpModuleName);
    [DllImport("user32.dll")]
    private static extern short GetAsyncKeyState(int vKey);

    private readonly LowLevelKeyboardProc _proc;
    private readonly Action<int> _onPower;
    private IntPtr _hook = IntPtr.Zero;
    private long _lastMs;

    public bool Installed => _hook != IntPtr.Zero;

    public GlobalHotkeys(Action<int> onPower)
    {
        _onPower = onPower;
        _proc = HookCallback;
    }

    public bool Install()
    {
        if (Installed) return true;
        _hook = SetWindowsHookEx(WH_KEYBOARD_LL, _proc, GetModuleHandle(null), 0);
        return Installed;
    }

    public void Uninstall()
    {
        if (Installed) { UnhookWindowsHookEx(_hook); _hook = IntPtr.Zero; }
    }

    private IntPtr HookCallback(int nCode, IntPtr wParam, IntPtr lParam)
    {
        if (nCode >= 0 && wParam == (IntPtr)WM_KEYDOWN && Environment.TickCount64 - _lastMs > 300)
        {
            var key = Marshal.PtrToStructure<KBDLLHOOKSTRUCT>(lParam).vkCode;
            var ctrl = (GetAsyncKeyState(0x11) & 0x8000) != 0;
            var alt = (GetAsyncKeyState(0x12) & 0x8000) != 0;
            if (ctrl && alt && key >= '1' && key <= '4')
            {
                _lastMs = Environment.TickCount64;
                _onPower(key switch { '1' => 1, '2' => 0, '3' => 3, _ => 2 });
            }
        }
        return CallNextHookEx(_hook, nCode, wParam, lParam);
    }

    public void Dispose() => Uninstall();
}
