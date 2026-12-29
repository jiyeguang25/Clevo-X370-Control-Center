# cap-batt2.ps1 — 面板已停，这里只做：启动新版本 → 切到「电池」页 → 抓图 → 光标归位
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public class W2 {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint f);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr p);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern int GetWindowTextLength(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  public delegate bool EnumProc(IntPtr h, IntPtr p);
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  public static IntPtr Find(string title) {
    IntPtr found = IntPtr.Zero;
    EnumWindows(delegate(IntPtr h, IntPtr p) {
      if (!IsWindowVisible(h)) return true;
      int n = GetWindowTextLength(h);
      if (n <= 0) return true;
      var sb = new StringBuilder(n + 2);
      GetWindowText(h, sb, sb.Capacity);
      if (sb.ToString().StartsWith(title)) { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
'@
[void][W2]::SetProcessDpiAwarenessContext([IntPtr](-4))

$exe = Join-Path $env:LOCALAPPDATA 'ClevoHelper\ClevoHelper.exe'
$proc = Start-Process $exe -PassThru
'启动器 PID {0}' -f $proc.Id

$h = [IntPtr]::Zero
for ($i = 0; $i -lt 30; $i++) {
    Start-Sleep -Milliseconds 900
    $h = [W2]::Find('ClevoHelper')
    if ($h -ne [IntPtr]::Zero) { break }
}
if ($h -eq [IntPtr]::Zero) { throw '等不到窗口' }
$pidW = 0
[void][W2]::GetWindowThreadProcessId($h, [ref]$pidW)
'窗口 0x{0:X}  宿主 PID {1}（旧的是 5480，不同就是真的换了）' -f $h.ToInt64(), $pidW
Start-Sleep -Seconds 4

[void][W2]::ShowWindow($h, 9)          # SW_RESTORE
[void][W2]::SetForegroundWindow($h)
Start-Sleep -Milliseconds 600

$r = New-Object 'W2+RECT'
[void][W2]::GetWindowRect($h, [ref]$r)
$w = $r.R - $r.L; $hh = $r.B - $r.T
$pad = 16 * 1.5
$cell = ($w - 2 * $pad) / 7

function Shot([string]$path) {
    $bmp = New-Object System.Drawing.Bitmap($w, $hh)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $g.GetHdc()
    [void][W2]::PrintWindow($h, $hdc, 2)
    $g.ReleaseHdc($hdc); $g.Dispose()
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

# 先抓一张"启动后"的图：确认页签是 2 字（新版）还是 5 字（旧版）
Shot 'C:\Users\yeguang\DSH\ClevoHelper\_probe\r12\live-start.png'
'live-start.png 已存（窗口 {0}x{1}）' -f $w, $hh

# 点「电池」= 第 4 颗（索引 3）
$old = New-Object 'W2+POINT'
[void][W2]::GetCursorPos([ref]$old)
$tx = [int]($r.L + $pad + $cell * 3.5)
$ty = [int]($r.T + 97 * 1.5)
[void][W2]::SetCursorPos($tx, $ty)
Start-Sleep -Milliseconds 200
[W2]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
Start-Sleep -Milliseconds 80
[W2]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
Start-Sleep -Milliseconds 1500
[void][W2]::SetCursorPos($old.X, $old.Y)
'点击 ({0},{1})，已把光标放回 ({2},{3})' -f $tx, $ty, $old.X, $old.Y

Start-Sleep -Milliseconds 1200
Shot 'C:\Users\yeguang\DSH\ClevoHelper\_probe\r12\live-batt.png'
'live-batt.png 已存 {0} 字节' -f (Get-Item 'C:\Users\yeguang\DSH\ClevoHelper\_probe\r12\live-batt.png').Length