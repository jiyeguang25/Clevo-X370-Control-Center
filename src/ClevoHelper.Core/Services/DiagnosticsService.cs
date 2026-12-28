using System.Text.RegularExpressions;
using ClevoHelper.Core.Models;
using ClevoHelper.Core.Native;

namespace ClevoHelper.Core.Services;

/// <summary>一键导出脱敏诊断包与配置导入/导出；序列号、邮箱、用户名与路径一律脱敏。</summary>
public sealed class DiagnosticsService
{
    private static readonly Regex SerialRx = new(@"(?i)NKX370SN[A-Z0-9]{8,}", RegexOptions.Compiled);
    private static readonly Regex MailRx = new(@"(?i)[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}", RegexOptions.Compiled);
    private static readonly Regex UserPathRx = new(@"(?i)C:\\Users\\[^\\\s]+", RegexOptions.Compiled);

    private readonly ModelGuard _guard;
    private readonly string _settingsPath;
    private readonly string _logPath;

    public DiagnosticsService(ModelGuard guard, string settingsPath, string logPath)
    {
        _guard = guard; _settingsPath = settingsPath; _logPath = logPath;
    }

    public static string Redact(string text)
    {
        text = SerialRx.Replace(text, "SN-REDACTED");
        text = MailRx.Replace(text, "MAIL-REDACTED");
        text = UserPathRx.Replace(text, @"C:\Users\USER");
        return text.Replace("yeguang", "USER", StringComparison.OrdinalIgnoreCase);
    }

    public string BuildReport(string version, LastWriteResult? lastWrite)
    {
        var sb = new System.Text.StringBuilder();
        sb.AppendLine("=== ClevoHelper 诊断包 ===");
        sb.AppendLine($"导出时间 : {DateTime.Now:o}");
        sb.AppendLine($"版本     : v{version}");
        sb.AppendLine($"机型守卫 : {(_guard.IsAllowed ? "放行" : "只读")} | {_guard.Reason}");
        sb.AppendLine($"上次写入 : {(lastWrite is null ? "无" : $"{lastWrite.Ok} {lastWrite.Message}")}");
        sb.AppendLine();
        sb.AppendLine("=== 脱敏 settings.json ===");
        sb.AppendLine(File.Exists(_settingsPath) ? Redact(File.ReadAllText(_settingsPath)) : "(无)");
        sb.AppendLine();
        sb.AppendLine("=== 日志最后 2000 行 ===");
        if (File.Exists(_logPath))
            sb.AppendLine(string.Join("\n", File.ReadLines(_logPath).TakeLast(2000).Select(Redact)));
        else sb.AppendLine("(无)");
        return sb.ToString();
    }

    public void ExportReport(string path, string version, LastWriteResult? lastWrite) =>
        File.WriteAllText(path, BuildReport(version, lastWrite));

    public void ExportConfig(string path)
    {
        var json = File.Exists(_settingsPath) ? Redact(File.ReadAllText(_settingsPath))
                                              : System.Text.Json.JsonSerializer.Serialize(new SettingsModel());
        File.WriteAllText(path, json);
    }

    public SettingsModel ImportConfig(string path)
    {
        var backup = _settingsPath + ".bak.json";
        if (File.Exists(_settingsPath)) File.Copy(_settingsPath, backup, true);
        var m = SettingsModel.Load(path);
        m.Save(_settingsPath);
        return m;
    }
}
