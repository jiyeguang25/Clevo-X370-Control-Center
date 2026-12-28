using System.Management;

namespace ClevoHelper.Core.Native;

/// <summary>
/// 机型守卫唯一判定点：仅 X370SN 放行写入，其它机器降级为只读监控。
/// 逃生门：--force-write 或 CLEVOHELPER_FORCE_WRITE=1（风险自负，留痕）。
/// WMI 查询失败时默认放行并留痕（与原 model-guard.ps1 行为一致）。
/// </summary>
public sealed class ModelGuard
{
    public bool IsAllowed { get; }
    public bool IsForced { get; }
    public string Reason { get; }
    public string SerialNumber { get; }

    public ModelGuard(IEnumerable<string>? args = null)
    {
        var argList = args ?? Array.Empty<string>();
        IsForced = argList.Contains("--force-write", StringComparer.OrdinalIgnoreCase) ||
                   Environment.GetEnvironmentVariable("CLEVOHELPER_FORCE_WRITE") == "1";
        try
        {
            using var product = new ManagementObjectSearcher("SELECT IdentifyingNumber FROM Win32_ComputerSystemProduct");
            using var system = new ManagementObjectSearcher("SELECT Name, Model, Manufacturer FROM Win32_ComputerSystem");
            var sn = product.Get().Cast<ManagementObject>().FirstOrDefault()?["IdentifyingNumber"]?.ToString() ?? "";
            var sys = system.Get().Cast<ManagementObject>().FirstOrDefault();
            SerialNumber = sn;
            Reason = $"序列号={sn} 型号={sys?["Name"]} DMI型号={sys?["Model"]} 厂商={sys?["Manufacturer"]}";
            IsAllowed = sn.Contains("X370SN", StringComparison.OrdinalIgnoreCase);
        }
        catch (Exception ex)
        {
            SerialNumber = "";
            IsAllowed = true;
            Reason = $"WMI 查询失败，跳过机型守卫：{ex.Message}";
        }
        if (IsForced)
        {
            IsAllowed = true;
            Reason = "用户强制放行（--force-write / CLEVOHELPER_FORCE_WRITE=1）";
        }
    }

    private ModelGuard(bool allowed, bool forced, string serial, string reason)
    {
        IsAllowed = allowed; IsForced = forced; SerialNumber = serial; Reason = reason;
    }

    /// <summary>仅供自检：用指定序列号构造守卫，验证非 X370SN 拒绝写入。</summary>
    public static ModelGuard ForTest(string serialNumber, bool forced = false) =>
        new(serialNumber.Contains("X370SN", StringComparison.OrdinalIgnoreCase) || forced,
            forced, serialNumber, $"自检序列号={serialNumber} forced={forced}");

    public void EnsureWriteAllowed()
    {
        if (!IsAllowed)
            throw new InvalidOperationException($"机型守卫拒绝写入：{Reason}（只读监控仍可用）");
    }
}
