using System.Runtime.InteropServices;

namespace ClevoHelper.Core.Native;

/// <summary>
/// ITE 829x 键盘灯 HID 通道：048D:8910，UsagePage 0xFF89 / Usage 0xCC。
/// 7 字节 feature report: [0xCC, cmd, d0, d1, d2, d3, 0x00]
/// 无软件读回；只做 AppSettings 镜像比对，UI 必须保留肉眼核对提示。
/// </summary>
public sealed class ClevoHidLed : IDisposable
{
    private static readonly Guid HidDeviceGuid = new("4d1e55b2-f16f-11cf-88cb-001111000030");
    private const ushort VendorId = 0x048D;
    private const ushort ProductId = 0x8910;
    private const byte ReportId = 0xCC;
    private const int ReportSize = 7;

    private readonly ModelGuard _guard;
    private IntPtr _handle = IntPtr.Zero;

    [DllImport("hid.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool HidD_GetAttributes(IntPtr h, out HidAttributes attributes);

    [DllImport("hid.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool HidD_GetFeature(IntPtr h, byte[] report, int length);

    [DllImport("hid.dll", EntryPoint = "HidD_SetFeature", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool Raw_HidD_SetFeature(IntPtr h, byte[] report, int length);

    [StructLayout(LayoutKind.Sequential)]
    private struct HidAttributes { public int Size; public ushort VendorID; public ushort ProductID; public ushort VersionNumber; }

    public ClevoHidLed(ModelGuard guard) => _guard = guard;

    public bool IsReady => _handle != IntPtr.Zero;

    /// <summary>枚举 HID 设备并打开 048D:8910 的 0xCC 集合。只读探测，不触发守卫。</summary>
    public bool Open()
    {
        var ptr = SetupApi.Enumerate(HidDeviceGuid, VendorId, ProductId);
        foreach (var h in ptr)
        {
            if (HidD_GetAttributes(h, out var attr) && attr.VendorID == VendorId && attr.ProductID == ProductId)
            {
                _handle = h;
                return true;
            }
            SetupApi.Close(h);
        }
        return false;
    }

    /// <summary>写入 7 字节 feature report；守卫统一拦截非 X370SN。</summary>
    public void WriteFrame(byte cmd, byte d0 = 0, byte d1 = 0, byte d2 = 0, byte d3 = 0)
    {
        _guard.EnsureWriteAllowed();
        if (!IsReady && !Open()) throw new InvalidOperationException("未找到 ITE 048D:8910 HID 键盘灯设备");
        var frame = new byte[ReportSize] { ReportId, cmd, d0, d1, d2, d3, 0x00 };
        if (!Raw_HidD_SetFeature(_handle, frame, ReportSize))
            throw new InvalidOperationException($"HidD_SetFeature 失败（Win32 {Marshal.GetLastWin32Error()}）");
    }

    /// <summary>ClearColor：{CC 00 0C 00 00 00 00}，逐键重绘前必须调用。</summary>
    public void ClearColor() => WriteFrame(0x00, 0x0C);

    /// <summary>2 秒白亮测试闪烁：全键白 + 亮度 10，由上层定时器 2 秒后还原。</summary>
    public void TestBlinkWhite() { ClearColor(); WriteFrame(0x01, 255, 255, 255, 10); }

    public void Dispose()
    {
        if (_handle != IntPtr.Zero) { SetupApi.Close(_handle); _handle = IntPtr.Zero; }
    }
}

internal static class SetupApi
{
    private const uint DIGCF_PRESENT = 0x00000002;
    private const uint DIGCF_DEVICEINTERFACE = 0x00000010;
    private const uint SPDRP_HARDWAREID = 0x00000001;
    private const int INVALID_HANDLE_VALUE = -1;

    [StructLayout(LayoutKind.Sequential)]
    private struct SP_DEVICE_INTERFACE_DATA { public int cbSize; public Guid InterfaceClassGuid; public int Flags; public IntPtr Reserved; }

    [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr SetupDiGetClassDevs(ref Guid classGuid, IntPtr enumerator, IntPtr hwndParent, uint flags);

    [DllImport("setupapi.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetupDiEnumDeviceInterfaces(IntPtr deviceInfoSet, IntPtr deviceInfoData,
        ref Guid interfaceClassGuid, int memberIndex, ref SP_DEVICE_INTERFACE_DATA deviceInterfaceData);

    [DllImport("setupapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetupDiGetDeviceInterfaceDetail(IntPtr deviceInfoSet,
        ref SP_DEVICE_INTERFACE_DATA deviceInterfaceData, IntPtr deviceInterfaceDetailData,
        int deviceInterfaceDetailDataSize, out int requiredSize, IntPtr deviceInfoData);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr CreateFile(string lpFileName, uint desiredAccess, uint shareMode,
        IntPtr securityAttributes, uint creationDisposition, uint flagsAndAttributes, IntPtr templateFile);

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool CloseHandle(IntPtr hObject);

    public static void Close(IntPtr h) => CloseHandle(h);

    public static IEnumerable<IntPtr> Enumerate(Guid guid, ushort vid, ushort pid)
    {
        var set = SetupDiGetClassDevs(ref guid, IntPtr.Zero, IntPtr.Zero, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
        if (set == new IntPtr(INVALID_HANDLE_VALUE) || set == IntPtr.Zero) yield break;
        try
        {
            for (var i = 0; ; i++)
            {
                var iface = new SP_DEVICE_INTERFACE_DATA { cbSize = Marshal.SizeOf<SP_DEVICE_INTERFACE_DATA>() };
                if (!SetupDiEnumDeviceInterfaces(set, IntPtr.Zero, ref guid, i, ref iface)) break;
                SetupDiGetDeviceInterfaceDetail(set, ref iface, IntPtr.Zero, 0, out var size, IntPtr.Zero);
                var detail = Marshal.AllocHGlobal(Math.Max(size, 8));
                try
                {
                    Marshal.WriteInt32(detail, IntPtr.Size == 8 ? 8 : 6);
                    if (!SetupDiGetDeviceInterfaceDetail(set, ref iface, detail, size, out _, IntPtr.Zero)) continue;
                    var path = Marshal.PtrToStringUni(IntPtr.Add(detail, 4)) ?? "";
                    if (!path.Contains($"vid_{vid:x4}&pid_{pid:x4}", StringComparison.OrdinalIgnoreCase)) continue;
                    var h = CreateFile(path, 0xC0000000, 3, IntPtr.Zero, 3, 0x80, IntPtr.Zero);
                    if (h != new IntPtr(INVALID_HANDLE_VALUE) && h != IntPtr.Zero) yield return h;
                }
                finally { Marshal.FreeHGlobal(detail); }
            }
        }
        finally { SetupDiDestroyDeviceInfoList(set); }
    }

    [DllImport("setupapi.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetupDiDestroyDeviceInfoList(IntPtr deviceInfoSet);
}
