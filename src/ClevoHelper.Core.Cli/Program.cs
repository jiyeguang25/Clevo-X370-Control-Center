using System.Text.Json;
using ClevoHelper.Core.Models;
using ClevoHelper.Core.Native;
using ClevoHelper.Core.Services;

namespace ClevoHelper.Core.Cli;

internal static class Program
{
    private const string Version = "7.0.0-phase1";

    private static int Main(string[] args)
    {
        var guard = new ModelGuard(args);
        Console.WriteLine($"ClevoHelper.Core.Cli v{Version}");
        Console.WriteLine($"GUARD allowed={guard.IsAllowed} forced={guard.IsForced} sn={guard.SerialNumber}");
        Console.WriteLine($"GUARD reason={guard.Reason}");

        if (args.Contains("--mock-stress"))
        {
            Console.WriteLine("STRESS " + JsonSerializer.Serialize(TelemetrySnapshot.Stress()));
            return 0;
        }

        if (args.Contains("--self-test"))
        {
            var fails = 0;
            fails += Check("SettingsModel defaults", SettingsModel.Load(Path.Combine(Path.GetTempPath(), "dsh-nonexistent-settings.json")).MiniDrawer == 1);
            fails += Check("Smoother deadzone 1C", new TelemetrySmoother().Smooth("t", 50.4, 1.0) == 50.4);
            fails += Check("Diagnostics redaction", !DiagnosticsService.Redact("SN NKX370SNVG0000003C00530 mail a@b.com C:\\Users\\yeguang\\x").Contains("NKX370SN")
                                                  && DiagnosticsService.Redact("C:\\Users\\yeguang\\x").Contains("C:\\Users\\USER"));
            fails += Check("Guard read-only allowed", guard.IsAllowed);
            fails += Check("Guard X370SN accepted", ModelGuard.ForTest("NKX370SNVG0000003C00530").IsAllowed);
            var foreign = ModelGuard.ForTest("OTHER-LAPTOP-SN");
            var rejected = false;
            try { foreign.EnsureWriteAllowed(); } catch (InvalidOperationException) { rejected = true; }
            fails += Check("Guard foreign model rejected", rejected && !foreign.IsAllowed);
            fails += Check("Guard --force-write escape", ModelGuard.ForTest("OTHER-LAPTOP-SN", true).IsAllowed);
            try { guard.EnsureWriteAllowed(); }
            catch { fails += Check("EnsureWriteAllowed", false); }

            var dll = FindDchuDll(args);
            if (dll is not null)
            {
                using var dchu = new InsydeDchuNative(guard, dll);
                var b13 = dchu.GetBuffer(13);
                var app2 = dchu.ReadAppSettings(2, 0, 256);
                fails += Check("block13 length=256", b13.Length == 256);
                fails += Check("AppSettings page2 length=256", app2.Length == 256);
                Console.WriteLine("B13 " + Convert.ToHexString(b13));
                Console.WriteLine("APP2 " + Convert.ToHexString(app2));
            }
            else Console.WriteLine("NOTE InsydeDCHU.dll not found; skipped native probe");

            Console.WriteLine(fails == 0 ? "SELFTEST PASS" : $"SELFTEST FAIL {fails}");
            return fails == 0 ? 0 : 1;
        }

        if (args.Contains("--probe"))
        {
            var dll = FindDchuDll(args);
            if (dll is null) { Console.WriteLine("ERR InsydeDCHU.dll not found"); return 2; }
            using var dchu = new InsydeDchuNative(guard, dll);
            var b13 = dchu.GetBuffer(13);
            var app2 = dchu.ReadAppSettings(2, 0, 256);
            Console.WriteLine("B13 " + Convert.ToHexString(b13));
            Console.WriteLine("APP2 " + Convert.ToHexString(app2));
            if (b13.Length >= 23)
                Console.WriteLine($"RUNTIME T=[{b13[16]},{b13[18]},{b13[20]},{b13[22]}] RAW=[{b13[17]},{b13[19]},{b13[21]},{b13[23]}]");
            Console.WriteLine($"APP2 ledEffect=0x{app2[0x20]:X2} ledBright={app2[0x23]}");
            return 0;
        }

        Console.WriteLine("用法: ClevoHelper.Core.Cli [--self-test --readonly] [--probe] [--guard] [--mock-stress] [--dll <path>]");
        return 0;
    }

    private static string? FindDchuDll(string[] args)
    {
        var i = Array.IndexOf(args, "--dll");
        if (i >= 0 && i + 1 < args.Length) return args[i + 1];
        var candidates = new[]
        {
            Path.Combine(AppContext.BaseDirectory, "InsydeDCHU.dll"),
            @"C:\Users\yeguang\DSH\ClevoHelper\src\lib\InsydeDCHU.dll",
            @"C:\Users\yeguang\AppData\Local\ClevoHelper\lib\InsydeDCHU.dll"
        };
        return candidates.FirstOrDefault(File.Exists);
    }

    private static int Check(string name, bool ok)
    {
        Console.WriteLine($"{(ok ? "PASS" : "FAIL")} {name}");
        return ok ? 0 : 1;
    }
}
