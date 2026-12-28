# panel-hotkeys.ps1 —— v3.0 WH_KEYBOARD_LL 全局快捷键总线（借鉴 OpenRevo 低级键盘钩子）
#
# 由 ClevoHelper.ps1 dot-source 载入，共享 $script: 作用域。要点：
#   * 钩子由 user32 SetWindowsHookEx(WH_KEYBOARD_LL=13) 安装，回调必须发生在安装钩子的
#     那个有消息循环的线程上：主面板走 [Dispatcher]::Run()，这里再用 WPF 的 Dispatcher
#     校验/编组，并挂一个隐藏的 message-only HwndSource 保证线程有 HWND 消息泵；
#   * 回调里只做：组合键匹配 + 300ms 防抖 + 写请求槽/标志 + 触发 Show-Osd，
#     绝不做 Win32/WMI/DCHU 耗时调用；
#   * 写硬件一律走 Request-Write -Mode <int> -Kind 'power'（$script:Sync.Pending 单槽），
#     并在槽占用时放弃本次请求，绝不绕过请求槽；
#   * 强冷只写 $script:Boost.Requested 标志，由主代理的强冷模块消费；
#   * 默认关闭：$script:Settings.Hotkeys.Enabled = 0，避免打扰用户。
#     键位表存在 $script:Settings.Hotkeys（combo -> action 字符串）。

Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase

if (-not ('ClevoHelper.V3.HotkeyNative' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;

namespace ClevoHelper.V3 {
    public static class HotkeyNative {
        public const int WH_KEYBOARD_LL  = 13;
        public const int WM_KEYDOWN      = 0x0100;
        public const int WM_KEYUP        = 0x0101;
        public const int WM_SYSKEYDOWN   = 0x0104;
        public const int WM_SYSKEYUP     = 0x0105;

        [StructLayout(LayoutKind.Sequential)]
        public struct KBDLLHOOKSTRUCT {
            public uint vkCode;
            public uint scanCode;
            public uint flags;
            public uint time;
            public UIntPtr dwExtraInfo;
        }

        [UnmanagedFunctionPointer(CallingConvention.Winapi)]
        public delegate IntPtr LowLevelKeyboardProc(int nCode, IntPtr wParam, IntPtr lParam);

        [DllImport("user32.dll", SetLastError = true)]
        static extern IntPtr SetWindowsHookEx(int idHook, LowLevelKeyboardProc lpfn, IntPtr hMod, uint dwThreadId);
        [DllImport("user32.dll", SetLastError = true)]
        [return: MarshalAs(UnmanagedType.Bool)]
        static extern bool UnhookWindowsHookEx(IntPtr hhk);
        [DllImport("user32.dll")]
        static extern IntPtr CallNextHookEx(IntPtr hhk, int nCode, IntPtr wParam, IntPtr lParam);
        [DllImport("user32.dll")]
        public static extern short GetAsyncKeyState(int vKey);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern IntPtr GetModuleHandle(string lpModuleName);

        // 静态根：防止委托被 GC 回收后 native 回调跳进无效地址
        static LowLevelKeyboardProc _proc;
        static Action<int, uint, uint> _onKeyDown;
        static IntPtr _hook = IntPtr.Zero;

        static IntPtr HookProc(int nCode, IntPtr wParam, IntPtr lParam) {
            try {
                int msg = wParam.ToInt32();
                if (nCode >= 0 && (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) && lParam != IntPtr.Zero && _onKeyDown != null) {
                    KBDLLHOOKSTRUCT k = (KBDLLHOOKSTRUCT)Marshal.PtrToStructure(lParam, typeof(KBDLLHOOKSTRUCT));
                    _onKeyDown((int)k.vkCode, k.flags, k.time);
                }
            }
            catch { }   // 绝不让异常穿出 native 回调
            return CallNextHookEx(_hook, nCode, wParam, lParam);
        }

        public static IntPtr Install(Action<int, uint, uint> onKeyDown) {
            if (_hook != IntPtr.Zero) return _hook;
            _proc = new LowLevelKeyboardProc(HookProc);
            _onKeyDown = onKeyDown;
            IntPtr mod = GetModuleHandle(null);
            _hook = SetWindowsHookEx(WH_KEYBOARD_LL, _proc, mod, 0);
            if (_hook == IntPtr.Zero) {
                int err = Marshal.GetLastWin32Error();
                _proc = null;
                _onKeyDown = null;
                throw new Win32Exception(err, "SetWindowsHookEx(WH_KEYBOARD_LL) failed");
            }
            return _hook;
        }

        public static bool Uninstall() {
            bool ok = true;
            if (_hook != IntPtr.Zero) {
                ok = UnhookWindowsHookEx(_hook);
                _hook = IntPtr.Zero;
            }
            _proc = null;
            _onKeyDown = null;
            return ok;
        }

        public static bool IsInstalled { get { return _hook != IntPtr.Zero; } }
        public static IntPtr HookHandle { get { return _hook; } }

        /// 仅诊断用：直接把一次按键送进托管回调，不注入系统按键、不写硬件。
        public static void SimulateKeyDown(int vkCode, uint flags, uint time) {
            if (_onKeyDown != null) _onKeyDown(vkCode, flags, time);
        }
    }
}
'@
}

$script:HotkeyState = @{
    Installed = $false
    Hook = [IntPtr]::Zero
    Host = $null
    HostHook = $null
    Last = @{}
    DebounceMs = 300
    CallbackCount = 0
}

function Initialize-V3HotkeySettings {
    if (-not $script:Settings) { $script:Settings = @{} }
    $raw = $script:Settings.Hotkeys
    if ($null -eq $raw) {
        $script:Settings.Hotkeys = @{}
    }
    elseif ($raw -isnot [System.Collections.IDictionary]) {
        # ConvertFrom-Json 读回来的是 PSCustomObject：把属性拷进哈希表，
        # 不能直接覆盖成空表，否则用户改过的键位会丢。
        $copy = @{}
        foreach ($prop in $raw.PSObject.Properties) { $copy[$prop.Name] = $prop.Value }
        $script:Settings.Hotkeys = $copy
    }
    $h = $script:Settings.Hotkeys
    # 默认关闭；键位表可自由改键/改动作
    if ($null -eq $h.Enabled) { $h.Enabled = 0 }
    if (-not $h.Contains('Ctrl+Alt+1')) { $h['Ctrl+Alt+1'] = 'Power:1' }   # 省电
    if (-not $h.Contains('Ctrl+Alt+2')) { $h['Ctrl+Alt+2'] = 'Power:0' }   # 安静
    if (-not $h.Contains('Ctrl+Alt+3')) { $h['Ctrl+Alt+3'] = 'Power:3' }   # 均衡
    if (-not $h.Contains('Ctrl+Alt+4')) { $h['Ctrl+Alt+4'] = 'Power:2' }   # 性能
    if (-not $h.Contains('Ctrl+Alt+F')) { $h['Ctrl+Alt+F'] = 'Boost' }     # 一键强冷开关
    if (-not $h.Contains('Ctrl+Alt+M')) { $h['Ctrl+Alt+M'] = 'Panel' }     # 主面板/小窗
}
Initialize-V3HotkeySettings

function Get-HotkeyDispatcher {
    try {
        if ($script:Win -and $script:Win.Dispatcher) { return $script:Win.Dispatcher }
    }
    catch { }
    try { return [System.Windows.Threading.Dispatcher]::CurrentDispatcher } catch { return $null }
}

# 修饰键用 GetAsyncKeyState 判断，不依赖键盘布局 / 注入事件里的修饰标志
function Test-AsyncKey([int]$Vk) {
    try { return (([int][ClevoHelper.V3.HotkeyNative]::GetAsyncKeyState($Vk)) -band 0x8000) -ne 0 }
    catch { return $false }
}

function ConvertFrom-HotkeyVk([int]$Vk) {
    if ($Vk -ge 0x30 -and $Vk -le 0x39) { return [char]($Vk - 0x30 + 48) }   # 0-9
    if ($Vk -ge 0x41 -and $Vk -le 0x5A) { return [char]$Vk }                  # A-Z
    return $null
}

# 单调毫秒时钟（PowerShell 5.1 / .NET Framework 没有 Environment.TickCount64）
function Get-HotkeyNowMs {
    return [Math]::Round(([double][System.Diagnostics.Stopwatch]::GetTimestamp() /
                          [double][System.Diagnostics.Stopwatch]::Frequency) * 1000.0)
}

# 300ms 同键防抖（返回 $true 表示允许触发并记下时间）
function Test-HotkeyDebounce([string]$Combo, [long]$Now = -1) {
    if ($Now -lt 0) { $Now = [long](Get-HotkeyNowMs) }
    $last = 0L
    if ($script:HotkeyState.Last.ContainsKey($Combo)) { $last = [long]$script:HotkeyState.Last[$Combo] }
    if (($Now - $last) -lt [long]$script:HotkeyState.DebounceMs) { return $false }
    $script:HotkeyState.Last[$Combo] = $Now
    return $true
}

function Get-PowerModeLabel([int]$Mode) {
    if ($script:PowerPills) {
        foreach ($p in $script:PowerPills) { if ([int]$p.Id -eq $Mode) { return [string]$p.Label } }
    }
    $fallback = @{ 1 = '省电'; 0 = '安静'; 3 = '均衡'; 2 = '性能' }
    if ($fallback.ContainsKey($Mode)) { return $fallback[$Mode] }
    return ('模式 ' + $Mode)
}

function Test-HotkeyReqSlotFree {
    if (Get-Command Test-ReqSlotFree -ErrorAction SilentlyContinue) { return (Test-ReqSlotFree) }
    return ($null -eq $script:Sync.Pending)
}

# 执行绑定动作：最小工作量，全部经请求槽 / 标志 / OSD
function Invoke-HotkeyBinding([string]$Combo, [string]$Binding) {
    try {
        if ($Binding -match '^Power:(\d+)$') {
            $mode = [int]$Matches[1]
            if (-not (Test-HotkeyReqSlotFree)) {
                Write-Dbg ('HOTKEY: 请求槽占用，跳过 ' + $Combo)
                return $false
            }
            $label = Get-PowerModeLabel $mode
            Request-Write -Mode $mode -Kind 'power'
            if (Get-Command Show-Osd -ErrorAction SilentlyContinue) {
                Show-Osd -Title '电源模式' -Value $label -Sub $Combo
            }
            Write-Dbg ('HOTKEY: {0} -> 电源模式 {1} ({2})' -f $Combo, $label, $mode)
            return $true
        }
        if ($Binding -eq 'Boost') {
            if (-not $script:Boost) { $script:Boost = @{} }
            # 与 panel-boost.ps1 的 Invoke-BoostTick 对齐：Requested 是"请切换"的触发标志，
            # 消费方读走后复位为 $false，并按 Boost.Active 决定开还是关。
            $targetOn = -not [bool]$script:Boost.Active
            $script:Boost.Requested = $true
            $script:Boost.RequestedAt = Get-Date
            if (Get-Command Show-Osd -ErrorAction SilentlyContinue) {
                Show-Osd -Title '强冷' -Value $(if ($targetOn) { '开启' } else { '关闭' }) -Sub $Combo
            }
            Write-Dbg ('HOTKEY: {0} -> Boost.Requested=true（目标 {1}）' -f $Combo, $(if ($targetOn) { '开' } else { '关' }))
            return $true
        }
        if ($Binding -eq 'Panel') {
            $shown = $null
            if (Get-Command Show-MiniWindow -ErrorAction SilentlyContinue) {
                if ($script:MiniWin -and $script:MiniWin.IsVisible) {
                    if (Get-Command Close-MiniWindow -ErrorAction SilentlyContinue) { Close-MiniWindow }
                    else { $script:MiniWin.Hide() }
                    $shown = $false
                }
                else {
                    Show-MiniWindow
                    $shown = $true
                }
            }
            elseif ($script:Win) {
                if ($script:Win.IsVisible) { $script:Win.Hide(); $shown = $false }
                else { $script:Win.Show(); $shown = $true }
            }
            else {
                Write-Dbg 'HOTKEY: 没有可切换的窗口，安全跳过'
                return $false
            }
            if (Get-Command Show-Osd -ErrorAction SilentlyContinue) {
                Show-Osd -Title '面板' -Value $(if ($shown) { '显示' } else { '隐藏' }) -Sub $Combo
            }
            Write-Dbg ('HOTKEY: {0} -> 面板 {1}' -f $Combo, $(if ($shown) { '显示' } else { '隐藏' }))
            return $true
        }
        Write-Dbg ('HOTKEY: 未知动作 ' + $Binding)
        return $false
    }
    catch {
        Write-Dbg ('HOTKEY: 执行动作失败 ' + $_.Exception.Message)
        return $false
    }
}

# 低级键盘钩子回调入口（只做组合键匹配 + 防抖 + 派发）
function Invoke-HotkeyKey([int]$KeyCode, [uint32]$Flags, [uint32]$Time) {
    try {
        $script:HotkeyState.CallbackCount++
        if (-not [bool]$script:Settings.Hotkeys.Enabled) { return }
        # bit 30 = 上一次按键已按下（长按自动重复），直接忽略
        if (($Flags -band 0x40000000) -ne 0) { return }
        $ch = ConvertFrom-HotkeyVk $KeyCode
        if (-not $ch) { return }
        if (-not (Test-AsyncKey 0x11) -or -not (Test-AsyncKey 0x18)) { return }   # VK_CONTROL / VK_MENU
        $combo = 'Ctrl+Alt+' + $(if (Test-AsyncKey 0x10) { 'Shift+' } else { '' }) + $ch
        $binding = $script:Settings.Hotkeys[$combo]
        if (-not $binding) { return }
        if (-not (Test-HotkeyDebounce $combo)) { return }
        [void](Invoke-HotkeyBinding -Combo $combo -Binding ([string]$binding))
    }
    catch { Write-Dbg ('HOTKEY: 回调异常 ' + $_.Exception.Message) }
}

# 隐藏 message-only HWND：给 WH_KEYBOARD_LL 一个稳定的线程消息泵宿主
function New-HotkeyMessageHost {
    if ($script:HotkeyState.Host) { return $script:HotkeyState.Host }
    try {
        $p = New-Object System.Windows.Interop.HwndSourceParameters('ClevoHelper.V3.HotkeyHost')
        $p.ParentWindow = [IntPtr](-3)   # HWND_MESSAGE
        $p.WindowStyle = 0
        $p.Width = 0
        $p.Height = 0
        $src = New-Object System.Windows.Interop.HwndSource($p)
        # Application.AddHook 风格的消息钩子：仅用于保活/诊断，全局键入仍由 WH_KEYBOARD_LL 提供
        $hook = $src.AddHook({
            param($hwnd, $msg, $wParam, $lParam, [ref]$handled)
            $handled = $false
            return [IntPtr]::Zero
        })
        $script:HotkeyState.Host = $src
        $script:HotkeyState.HostHook = $hook
        Write-Dbg ('HOTKEY: 隐藏消息窗就绪 hwnd=' + $src.Handle)
        return $src
    }
    catch {
        Write-Dbg ('HOTKEY: 隐藏消息窗不可用（Dispatcher.Run 仍提供消息循环）' + $_.Exception.Message)
        return $null
    }
}

function Start-GlobalHotkeys {
    Initialize-V3HotkeySettings
    if ($script:HotkeyState.Installed -and [ClevoHelper.V3.HotkeyNative]::IsInstalled) { return $true }
    try {
        $disp = Get-HotkeyDispatcher
        if ($disp -and -not $disp.CheckAccess()) {
            $disp.Invoke([Action]{ Start-GlobalHotkeys })
            return [bool]$script:HotkeyState.Installed
        }
        [void](New-HotkeyMessageHost)
        $action = [System.Action[int, uint32, uint32]]{
            param([int]$vk, [uint32]$flags, [uint32]$time)
            Invoke-HotkeyKey -KeyCode $vk -Flags $flags -Time $time
        }
        $h = [ClevoHelper.V3.HotkeyNative]::Install($action)
        $script:HotkeyState.Hook = $h
        $script:HotkeyState.Installed = $true
        $script:HotkeyState.Last.Clear()
        Write-Dbg ('HOTKEY: WH_KEYBOARD_LL 已安装 handle=' + $h)
        return $true
    }
    catch {
        $script:HotkeyState.Installed = $false
        Write-Dbg ('HOTKEY: 安装失败 ' + $_.Exception.Message)
        return $false
    }
}

function Stop-GlobalHotkeys {
    try {
        $disp = Get-HotkeyDispatcher
        if ($disp -and -not $disp.CheckAccess()) {
            try {
                $disp.Invoke([Action]{ Stop-GlobalHotkeys })
                return $true
            }
            catch { Write-Dbg ('HOTKEY: 跨线程卸载失败，直接卸载 ' + $_.Exception.Message) }
        }
        $ok = [ClevoHelper.V3.HotkeyNative]::Uninstall()
        if ($script:HotkeyState.Host -and $script:HotkeyState.HostHook) {
            try { [void]$script:HotkeyState.Host.RemoveHook($script:HotkeyState.HostHook) } catch { }
            $script:HotkeyState.HostHook = $null
        }
        if ($script:HotkeyState.Host) {
            try { $script:HotkeyState.Host.Dispose() } catch { }
            $script:HotkeyState.Host = $null
        }
        $script:HotkeyState.Hook = [IntPtr]::Zero
        $script:HotkeyState.Installed = $false
        $script:HotkeyState.Last.Clear()
        Write-Dbg ('HOTKEY: WH_KEYBOARD_LL 已卸载 ok=' + $ok)
        return $ok
    }
    catch {
        Write-Dbg ('HOTKEY: 卸载异常 ' + $_.Exception.Message)
        return $false
    }
}

# 总开关：同步设置、保存并启停钩子
function Set-GlobalHotkeys([bool]$On) {
    Initialize-V3HotkeySettings
    $script:Settings.Hotkeys.Enabled = if ($On) { 1 } else { 0 }
    if (Get-Command Save-Settings -ErrorAction SilentlyContinue) { Save-Settings }
    $ok = $true
    if ($On) { $ok = Start-GlobalHotkeys } else { [void](Stop-GlobalHotkeys) }
    Write-Dbg ('HOTKEY: 总开关 → ' + $On)
    return $ok
}

# 主代理初始化入口：补设置默认值、在 Closed 时自动卸载钩子并关闭 OSD、按需启动钩子
function Initialize-V3OsdHotkeys {
    if (Get-Command Initialize-OsdSettings -ErrorAction SilentlyContinue) { Initialize-OsdSettings }
    Initialize-V3HotkeySettings
    if ($script:Win -and -not $script:V3CleanupAttached) {
        try {
            $script:Win.Add_Closed({
                try { Stop-GlobalHotkeys } catch { }
                try { Close-Osd } catch { }
            }.GetNewClosure())
            $script:V3CleanupAttached = $true
            Write-Dbg 'V3: 已在主窗口 Closed 上挂接 OSD/热键卸载'
        }
        catch { Write-Dbg ('V3: 挂接 Closed 失败 ' + $_.Exception.Message) }
    }
    if ([int]$script:Settings.Hotkeys.Enabled -eq 1) { [void](Start-GlobalHotkeys) }
    return [pscustomobject]@{
        OsdEnabled = [int](Get-OsdSetting 'OsdEnabled' 1)
        HotkeysEnabled = [int]$script:Settings.Hotkeys.Enabled
        HookInstalled = [ClevoHelper.V3.HotkeyNative]::IsInstalled
    }
}
