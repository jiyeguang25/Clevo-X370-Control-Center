namespace ClevoHelper.Core.Models;

public enum WriteKind { Power, Fan, Curve, Gpu, Led, Misc, Boost, Restore }

public sealed record WriteCommand(
    WriteKind Kind,
    int Mode = 0,
    byte[]? Frame = null,
    string? Label = null,
    Action<LastWriteResult>? Completion = null);

public sealed record LastWriteResult(bool Ok, string Message, DateTime At, WriteKind Kind);
