# cap-batt.ps1 — 重启面板到新版本，然后只点一次「电池」页签并抓图
# 为什么点：面板不持久化当前页签，启动总在「概览」；WPF 不认 PostMessage 的鼠标消息，
# 只能真点一下。点完把光标放回原处。
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public class W {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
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

[void][W]::SetProcessDpiAwarenessContext([IntPtr](-4))   # 不设的话 GetWindowRect 拿到的是 468x634 的虚拟化尺寸，点击就会点偏
$app = Join-Path $env:LOCALAPPDATA 'ClevoHelper'
$exe = Join-Path $app 'ClevoHelper.exe'

# ---- 1) 停掉旧实例 ----
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File 'C:\Users\yeguang\DSH\ClevoHelper\_probe\stop-panel.ps1' 2>&1 | Out-Null
Start-Sleep -Milliseconds 1200

# ---- 2) 起新版本 ----
Start-Process $exe
$h = [IntPtr]::Zero
for ($i = 0; $i -lt 30; $i++) {
    Start-Sleep -Milliseconds 900
    $h = [W]::Find('ClevoHelper')
    if ($h -ne [IntPtr]::Zero) { break }
}
if ($h -eq [IntPtr]::Zero) { throw '等了 27 秒也没等到 ClevoHelper 窗口' }
'窗口句柄 = 0x{0:X}' -f $h.ToInt64()
Start-Sleep -Seconds 3      # 等首帧与注入完成

# ---- 3) 点「电池」页签（第 4 个） ----
$r = New-Object 'W+RECT'
[void][W]::GetWindowRect($h, [ref]$r)
$w = $r.R - $r.L
$pad = 16 * 1.5
$cell = ($w - 2 * $pad) / 7
$tx = [int]($r.L + $pad + $cell * 3.5)
$ty = [int]($r.T + 97 * 1.5)

$old = New-Object 'W+POINT'
[void][W]::GetCursorPos([ref]$old)
[void][W]::SetForegroundWindow($h)
Start-Sleep -Milliseconds 400
[void][W]::SetCursorPos($tx, $ty)
Start-Sleep -Milliseconds 150
[W]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
Start-Sleep -Milliseconds 60
[W]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
Start-Sleep -Milliseconds 1200
[void][W]::SetCursorPos($old.X, $old.Y)   # 光标放回去
'点击坐标 = ({0},{1})  窗口 {2}x{3}' -f $tx, $ty, $w, ($r.B - $r.T)

# ---- 4) 抓图 ----
Start-Sleep -Milliseconds 1200
$bmp = New-Object System.Drawing.Bitmap($w, ($r.B - $r.T))
$g = [System.Drawing.Graphics]::FromImage($bmp)
$hdc = $g.GetHdc()
[void][W]::PrintWindow($h, $hdc, 2)
$g.ReleaseHdc($hdc)
$g.Dispose()
$out = 'C:\Users\yeguang\DSH\ClevoHelper\_probe\r12\live-batt.png'
$bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
'已保存 ' + $out + '  ' + (Get-Item $out).Length + ' 字节'
