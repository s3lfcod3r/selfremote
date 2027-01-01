using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace SelfRemote.Shared;

/// Chat, drawing, choice of a screen, and what the person is asked about separately.
/// The names are those of crates/selfremote-core/src/assist.rs.
public sealed class AssistMessage
{
    public const string Host = "host";
    public const string Ask = "ask";
    public const string Answer = "answer";
    public const string ChatText = "text";
    public const string Stroke = "stroke";
    public const string ShowScreen = "screen";

    [JsonPropertyName("kind")] public string Kind { get; set; } = "";

    // host
    [JsonPropertyName("can_chat")] public bool? CanChat { get; set; }
    [JsonPropertyName("can_draw")] public bool? CanDraw { get; set; }
    [JsonPropertyName("can_info")] public bool? CanInfo { get; set; }
    [JsonPropertyName("can_restart")] public bool? CanRestart { get; set; }
    [JsonPropertyName("can_elevate")] public bool? CanElevate { get; set; }
    [JsonPropertyName("is_elevated")] public bool? IsElevated { get; set; }
    [JsonPropertyName("screens")] public List<AssistScreen>? Screens { get; set; }
    [JsonPropertyName("screen")] public uint? Screen { get; set; }
    [JsonPropertyName("wake_macs")] public List<string>? WakeMacs { get; set; }

    // ask, answer
    [JsonPropertyName("what")] public string? What { get; set; }
    [JsonPropertyName("outcome")] public string? Outcome { get; set; }
    [JsonPropertyName("number")] public string? Number { get; set; }
    [JsonPropertyName("facts")] public AssistFacts? Facts { get; set; }

    // text
    [JsonPropertyName("text")] public string? Text { get; set; }

    // stroke, screen
    [JsonPropertyName("id")] public uint? Id { get; set; }
    [JsonPropertyName("points")] public List<float>? Points { get; set; }
    [JsonPropertyName("done")] public bool? Done { get; set; }
    [JsonPropertyName("clear")] public bool? Clear { get; set; }

    public static AssistMessage AnswerTo(string what, string outcome) => new() { Kind = Answer, What = what, Outcome = outcome };
}

public static class AssistWhat
{
    public const string Host = "host";
    public const string Info = "info";
    public const string Restart = "restart";
    public const string Elevate = "elevate";
}

public static class AssistOutcome
{
    public const string Waiting = "waiting";
    public const string Denied = "denied";
    public const string Busy = "busy";
    public const string Done = "done";
    public const string Failed = "failed";
    public const string Unsupported = "unsupported";
}

public sealed class AssistScreen
{
    [JsonPropertyName("id")] public uint Id { get; set; }
    [JsonPropertyName("name")] public string Name { get; set; } = "";
    [JsonPropertyName("width")] public uint Width { get; set; }
    [JsonPropertyName("height")] public uint Height { get; set; }
    [JsonPropertyName("is_main")] public bool IsMain { get; set; }
}

public sealed class AssistFacts
{
    [JsonPropertyName("system")] public string System { get; set; } = "";
    [JsonPropertyName("computer")] public string Computer { get; set; } = "";
    [JsonPropertyName("processor")] public string Processor { get; set; } = "";
    [JsonPropertyName("memory_bytes")] public ulong MemoryBytes { get; set; }
    [JsonPropertyName("memory_free_bytes")] public ulong MemoryFreeBytes { get; set; }
    [JsonPropertyName("disks")] public List<AssistDisk> Disks { get; set; } = new();
    [JsonPropertyName("running_s")] public ulong RunningSeconds { get; set; }
}

public sealed class AssistDisk
{
    [JsonPropertyName("name")] public string Name { get; set; } = "";
    [JsonPropertyName("total_bytes")] public ulong TotalBytes { get; set; }
    [JsonPropertyName("free_bytes")] public ulong FreeBytes { get; set; }
}

public sealed unsafe partial class SelfRemoteBridge
{
    [DllImport("selfremote_core", CallingConvention = CallingConvention.Cdecl)]
    private static extern int selfremote_send_assist_json(IntPtr runtime, byte* json);

    [DllImport("selfremote_core", CallingConvention = CallingConvention.Cdecl)]
    private static extern int selfremote_wake(byte* mac);

    public bool SendAssist(AssistMessage message)
    {
        if (_disposed || _runtime == IntPtr.Zero) return false;
        fixed (byte* json = ToNullTerminatedUtf8(JsonSerializer.Serialize(message, WireJsonOptions)))
            return selfremote_send_assist_json(_runtime, json) == 0;
    }

    /// Wakes a computer in this network. True when the packet was sent, nobody answers it.
    public static bool Wake(string mac)
    {
        fixed (byte* text = ToNullTerminatedUtf8(mac))
            return selfremote_wake(text) == 0;
    }
}
