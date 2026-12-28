using System.Runtime.InteropServices;

namespace ClevoHelper.Core.Native;

/// <summary>
/// InsydeDCHU.dll → AcpiBridge.sys (ACPI\CLV0001) → ACPI _DSM
/// UUID 93f224e4-fbdc-4bbf-add6-db71bdc0afad。
/// 所有写入口统一经 ModelGuard.EnsureWriteAllowed()；只读口不拦。
/// </summary>
public sealed class InsydeDchuNative : IDisposable
{
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr LoadLibrary(string lpFileName);

    [DllImport("kernel32.dll", CharSet = CharSet.Ansi, ExactSpelling = true, SetLastError = true)]
    private static extern IntPtr GetProcAddress(IntPtr hModule, string lpProcName);

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool FreeLibrary(IntPtr hModule);

    private delegate int GetDCHU_Data_IntegerDelegate(int command, out int data);
    private delegate int GetDCHU_Data_BufferDelegate(int command, byte[] buffer);
    private delegate int SetDCHU_DataDelegate(int command, byte[] buffer, int length);
    private delegate int SetDCHU_DataExDelegate(int command, byte[] buffer, int length, byte[] output);
    private delegate int ReadAppSettingsDelegate(int page, int offset, int length, byte[] buffer);
    private delegate int WriteAppSettingsDelegate(int page, int offset, int length, byte[] buffer);

    private readonly IntPtr _h;
    private readonly ModelGuard _guard;
    private readonly GetDCHU_Data_IntegerDelegate _getInt;
    private readonly GetDCHU_Data_BufferDelegate _getBuf;
    private readonly SetDCHU_DataDelegate _setData;
    private readonly SetDCHU_DataExDelegate _setDataEx;
    private readonly ReadAppSettingsDelegate _readApp;
    private readonly WriteAppSettingsDelegate _writeApp;

    public InsydeDchuNative(ModelGuard guard, string dllPath)
    {
        _guard = guard;
        _h = LoadLibrary(dllPath);
        if (_h == IntPtr.Zero)
            throw new DllNotFoundException($"无法加载 {dllPath}（Win32 {Marshal.GetLastWin32Error()}）");

        _getInt = Bind<GetDCHU_Data_IntegerDelegate>("GetDCHU_Data_Integer");
        _getBuf = Bind<GetDCHU_Data_BufferDelegate>("GetDCHU_Data_Buffer");
        _setData = Bind<SetDCHU_DataDelegate>("SetDCHU_Data");
        _setDataEx = Bind<SetDCHU_DataExDelegate>("SetDCHU_DataEx");
        _readApp = Bind<ReadAppSettingsDelegate>("ReadAppSettings");
        _writeApp = Bind<WriteAppSettingsDelegate>("WriteAppSettings");
    }

    private T Bind<T>(string name) where T : Delegate
    {
        var p = GetProcAddress(_h, name);
        if (p == IntPtr.Zero) throw new EntryPointNotFoundException($"InsydeDCHU.dll 缺少导出 {name}");
        return Marshal.GetDelegateForFunctionPointer<T>(p);
    }

    // ---- 只读（不拦机型） ----
    public int GetInteger(int command) { _getInt(command, out var v); return v; }
    public byte[] GetBuffer(int command, int length = 256)
    {
        var buf = new byte[length];
        _getBuf(command, buf);
        return buf;
    }
    public byte[] ReadAppSettings(int page, int offset, int length)
    {
        var buf = new byte[length];
        _readApp(page, offset, length, buf);
        return buf;
    }

    // ---- 写入（统一守卫） ----
    public int WriteAppSettings(int page, int offset, byte[] data)
    {
        _guard.EnsureWriteAllowed();
        return _writeApp(page, offset, data.Length, data);
    }
    public int SetDchuData(int command, byte[] frame)
    {
        _guard.EnsureWriteAllowed();
        return _setData(command, frame, frame.Length);
    }
    public int SetDchuDataEx(int command, byte[] frame, byte[] output)
    {
        _guard.EnsureWriteAllowed();
        return _setDataEx(command, frame, frame.Length, output);
    }

    public void Dispose()
    {
        if (_h != IntPtr.Zero) FreeLibrary(_h);
    }
}
