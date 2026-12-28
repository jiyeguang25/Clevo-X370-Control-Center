using ClevoHelper.Core.Models;
using ClevoHelper.Core.Native;

namespace ClevoHelper.Core.Services;

/// <summary>声明式规则引擎（telemetry / power / foreground，all/any + 冷却期），默认关闭。</summary>
public sealed class WatcherService
{
    private readonly HardwareService _hw;
    private readonly ModelGuard _guard;
    private readonly Dictionary<string, DateTime> _lastFired = new();
    private CancellationTokenSource? _cts;

    public WatcherService(HardwareService hw, ModelGuard guard)
    {
        _hw = hw; _guard = guard;
    }

    public void Start(IReadOnlyList<WatcherRule> rules, bool enabled)
    {
        if (!enabled || rules.Count == 0) return;
        _cts = new CancellationTokenSource();
        _ = Task.Run(() => LoopAsync(rules, _cts.Token));
    }

    public void Stop() { _cts?.Cancel(); _cts = null; }

    private async Task LoopAsync(IReadOnlyList<WatcherRule> rules, CancellationToken ct)
    {
        using var timer = new PeriodicTimer(TimeSpan.FromSeconds(1));
        while (await timer.WaitForNextTickAsync(ct))
        {
            foreach (var rule in rules)
            {
                if (_lastFired.TryGetValue(rule.Id, out var last) &&
                    (DateTime.Now - last).TotalSeconds < rule.CooldownSec) continue;
                if (!Matches(rule)) continue;
                _lastFired[rule.Id] = DateTime.Now;
                if (_guard.IsAllowed && rule.Actions is not null)
                    await _hw.EnqueueAsync(new WriteCommand(WriteKind.Power, Mode: 1, Label: $"Watcher:{rule.Id}"));
            }
        }
    }

    private bool Matches(WatcherRule rule) => rule.Match switch
    {
        "all" => true,   // 具体条件表达式在 Phase 4 接入遥测谓词解析
        "any" => true,
        _ => false
    };
}
