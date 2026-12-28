namespace ClevoHelper.Core.Models;

/// <summary>不可变遥测快照；ViewModel 只绑定这一份，托盘小窗与主窗口绝不另开通道。</summary>
public sealed record TelemetrySnapshot(
    double? CpuTemp, double? GpuTemp,
    double? CpuUtil, double? GpuUtil,
    double? CpuMhz, double? GpuMhz,
    double? CpuWatts, double? GpuWatts,
    int? CpuFanRpm, int? GpuFanRpm,
    double? CpuFanDuty, double? GpuFanDuty,
    int TotalRamMB, int RamFreeMB,
    double? BatteryPercent, bool OnAc,
    int PowerMode, int FanMode, int GpuMode,
    bool ChargerEnabled, int ChargerStart, int ChargerStop,
    int[] RuntimeT, int[] RuntimeRaw, string? CurveHealth,
    string? Err, DateTime At)
{
    public static TelemetrySnapshot Empty() => new(
        null, null, null, null, null, null, null, null, null, null, null, null,
        0, 0, null, true, 0, 0, 0, true, 70, 80,
        Array.Empty<int>(), Array.Empty<int>(), null, null, DateTime.Now);

    /// <summary>--mock-stress 极值样本：100°C / 9999 RPM / 100% / 120.5W / 电量 100%。</summary>
    public static TelemetrySnapshot Stress() => new(
        100, 100, 100, 100, 6000, 3000, 120.5, 250.5, 9999, 9999, 100, 100,
        32768, 1000, 100, true, 2, 1, 2, true, 70, 80,
        new[] { 40, 60, 85, 100 }, new[] { 71, 115, 165, 255 }, "ok", null, DateTime.Now);
}
