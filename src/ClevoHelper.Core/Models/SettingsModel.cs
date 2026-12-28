using System.Text.Json;
using System.Text.Json.Serialization;

namespace ClevoHelper.Core.Models;

/// <summary>
/// 强类型 settings.json：System.Text.Json 反序列化自动补默认值，无需手写白名单。
/// 兼容旧版 PowerShell 设置；已移除的 OsdEnabled/OsdDuration/OsdPos 会被自然忽略。
/// </summary>
public sealed class SettingsModel
{
    public bool StartToTray { get; set; } = true;
    public FanCurveSettings? FanCurve { get; set; }
    public LedSettings? Led { get; set; }
    public SavedSettings? Saved { get; set; }
    public bool SceneAuto { get; set; }
    public int SceneOnAc { get; set; }
    public int SceneOnBat { get; set; }
    public int MiniWindow { get; set; }
    public int IdleAuto { get; set; }
    public int MiniDrawer { get; set; } = 1;   // 托盘双击默认开监控小窗
    public string Theme { get; set; } = "dark";
    public string MiniLayout { get; set; } = "row";
    public int MiniOpacity { get; set; } = 100;
    public int MiniTopmost { get; set; } = 1;
    public int MiniFullscreenOnly { get; set; }
    public Dictionary<string, JsonElement> Hotkeys { get; set; } = new();
    public int BoostWatchdogSec { get; set; } = 15;
    public int WatcherEngine { get; set; }
    public List<WatcherRule> Watchers { get; set; } = new();
    public TripFullChargeState TripFullCharge { get; set; } = new();
    public List<FanPreset> FanPresets { get; set; } = new();
    public List<LedSlot> LedSlots { get; set; } = new();
    public int StatusCompact { get; set; } = 1;

    private static readonly JsonSerializerOptions Opts = new()
    {
        PropertyNameCaseInsensitive = true,
        WriteIndented = true,
        DefaultIgnoreCondition = JsonIgnoreCondition.Never
    };

    public static SettingsModel Load(string path)
    {
        if (!File.Exists(path)) return new SettingsModel();
        try
        {
            var m = JsonSerializer.Deserialize<SettingsModel>(File.ReadAllText(path), Opts) ?? new SettingsModel();
            m.Theme = m.Theme is "dark" or "light" ? m.Theme : "dark";
            m.MiniLayout = m.MiniLayout is "row" or "column" ? m.MiniLayout : "row";
            m.MiniOpacity = Math.Clamp(m.MiniOpacity, 20, 100);
            m.BoostWatchdogSec = Math.Clamp(m.BoostWatchdogSec, 3, 600);
            return m;
        }
        catch (JsonException) { return new SettingsModel(); }
    }

    public void Save(string path)
    {
        var dir = Path.GetDirectoryName(path);
        if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
        File.WriteAllText(path, JsonSerializer.Serialize(this, Opts));
    }
}

public sealed record FanCurveSettings(int T2, int D2, int T3, int D3);
public sealed record LedSettings(string Mode, int Bright, int Speed, bool Rainbow, bool UseCustom, int R, int G, int B, int? Color);
public sealed record SavedSettings(int? PowerMode, int? FanMode, int? ChargerEnabled, int? ChargerStart, int? ChargerStop);
public sealed record WatcherRule(string Id, string Match, object Conditions, object Actions, int CooldownSec);
public sealed record TripFullChargeState(int Enabled = 0, string? StartedAt = null, SavedSettings? Original = null);
public sealed record FanPreset(string Id, string Name, int T2, int D2, int T3, int D3, bool BuiltIn = false);
public sealed record LedSlot(string Id, string Name, string Mode, int R, int G, int B, int Bright, int Speed, bool Rainbow);
