namespace ClevoHelper.Core.Services;

/// <summary>EMA + 死区阈值，抑制遥测数值跳动（温度 1°C / 功耗 1W / RPM 30）。</summary>
public sealed class TelemetrySmoother
{
    private readonly Dictionary<string, double> _ema = new();
    private const double Alpha = 0.35;

    public double Smooth(string key, double raw, double deadzone)
    {
        if (!_ema.TryGetValue(key, out var prev)) { _ema[key] = raw; return raw; }
        var next = prev + Alpha * (raw - prev);
        if (Math.Abs(next - prev) < deadzone) return prev;
        _ema[key] = next;
        return next;
    }

    public void Reset() => _ema.Clear();
}
