using System.Diagnostics;
using System.Globalization;
using System.Text;

namespace SelfRemote.Shared;

/// Everything a log file may say. A word that is not here cannot get into one.
internal enum LogWord
{
    Start, Connecting, ServerReachable, ServerOffline, ServerRefused,
    Asked, AnsweredControl, AnsweredView, AnsweredNo, ControlOn, ControlOff,
    FilesAsked, FilesOn, FilesOff, TerminalAsked, TerminalOn, TerminalOff,
    InfoAsked, InfoOn, RestartAsked, RightsAsked, RightsOn, RightsOff, CameBack,
    MicrophoneOn, MicrophoneOff, MicrophoneMissing, Interrupted, Resumed,
    WayHomeNetwork, WayDirect, WayServer, Budget, Congested, Picture, Connected, Disconnected, Ended
}

/// What went wrong, without the words of the system: those may hold paths and names.
internal enum LogProblem
{
    Other, Core, Capture, CaptureLoop, Encoder, Overlap, SecureDesktop, ElevatedWindow, Sound, NoSoundDevice,
    Input, Windows, Files, Clipboard, Rights, Restart, Crash
}

/// The log a person can save and send to whoever helps them. It lives in memory only, and nothing but fixed words
/// and numbers gets in. That is the promise the button makes, so there is no way to hand over a text.
internal sealed class SessionLog
{
    private const int MaxLines = 2000;
    private static readonly TimeSpan SameProblem = TimeSpan.FromSeconds(5);
    private const string OwnCode = "SelfRemote.";

    public static SessionLog Shared { get; } = new(() => DateTime.Now);

    private readonly Func<DateTime> _now;
    private readonly object _lock = new();
    private readonly Queue<string> _lines = new();
    private readonly Dictionary<LogProblem, DateTime> _lastProblem = new();

    public SessionLog(Func<DateTime> now) => _now = now;

    public void Note(LogWord word, params (LogNumber Name, long Value)[] numbers) => Add(Words(word) + Numbers(numbers));

    public void Problem(LogProblem problem, Exception? cause = null)
    {
        lock (_lock)
        {
            // Some come with every picture or every key.
            if (_lastProblem.TryGetValue(problem, out var last) && _now() - last < SameProblem) return;
            _lastProblem[problem] = _now();
        }
        Add($"problem {Words(problem)}{Kind(cause)}");
    }

    public void Crash(Exception cause)
    {
        Add($"problem crash{Kind(cause)}");
        for (Exception? inner = cause; inner != null; inner = inner.InnerException)
        {
            if (inner != cause) Add($"  because{Kind(inner)}");
            foreach (var frame in new StackTrace(inner, fNeedFileInfo: false).GetFrames())
            {
                // Only our own functions: their names stand in the public source code.
                if (frame.GetMethod() is { DeclaringType.FullName: { } type } method && type.StartsWith(OwnCode, StringComparison.Ordinal))
                    Add($"  at {type}.{method.Name}");
            }
        }
    }

    public string Text(string program, string version)
    {
        string[] lines;
        lock (_lock) lines = _lines.ToArray();
        var text = new StringBuilder()
            .AppendLine("SelfRemote log 1")
            .AppendLine($"program: {program} {version}")
            .AppendLine($"system: Windows {Environment.OSVersion.Version} {System.Runtime.InteropServices.RuntimeInformation.OSArchitecture}")
            .AppendLine($"processors: {Environment.ProcessorCount}")
            .AppendLine($"language: {CultureInfo.CurrentUICulture.TwoLetterISOLanguageName}")
            .AppendLine($"saved: {new DateTimeOffset(_now()).ToString("yyyy-MM-ddTHH:mm:sszzz", CultureInfo.InvariantCulture)}")
            .AppendLine("---");
        foreach (string line in lines) text.AppendLine(line);
        return text.ToString();
    }

    public string FileName(string program)
        => $"SelfRemote-Protokoll-{program}-{_now().ToString("yyyy-MM-dd-HHmm", CultureInfo.InvariantCulture)}.txt";

    private void Add(string line)
    {
        lock (_lock)
        {
            _lines.Enqueue($"{_now().ToString("yyyy-MM-dd HH:mm:ss.fff", CultureInfo.InvariantCulture)} {line}");
            while (_lines.Count > MaxLines) _lines.Dequeue();
        }
    }

    private static string Kind(Exception? cause)
        => cause == null ? "" : $" kind={cause.GetType().Name} code={cause.HResult}";

    private static string Numbers((LogNumber Name, long Value)[] numbers)
        => string.Concat(numbers.Select(n => $" {n.Name.ToString().ToLowerInvariant()}={n.Value.ToString(CultureInfo.InvariantCulture)}"));

    /// ServerReachable becomes "server reachable".
    private static string Words(Enum word)
        => string.Concat(word.ToString().Select((c, i) => char.IsUpper(c) && i > 0 ? $" {char.ToLowerInvariant(c)}" : $"{char.ToLowerInvariant(c)}"));
}

internal enum LogNumber { Fps, Width, Height, Kbps, Rtt, Limit, Seconds }

/// Counts the pictures between two lines of the log.
internal sealed class PictureCounter
{
    private static readonly TimeSpan Every = TimeSpan.FromSeconds(5);
    private readonly Stopwatch _since = Stopwatch.StartNew();
    private readonly object _lock = new();
    private int _pictures;
    private long _bytes;
    private (int Width, int Height) _size;

    public void Add(int width, int height, int bytes)
    {
        lock (_lock)
        {
            _pictures++;
            _bytes += bytes;
            _size = (width, height);
        }
    }

    public void Report(SessionLog log, uint rttMs)
    {
        if (_since.Elapsed < Every) return;
        lock (_lock)
        {
            double seconds = _since.Elapsed.TotalSeconds;
            if (_pictures > 0)
                log.Note(LogWord.Picture, (LogNumber.Fps, (long)Math.Round(_pictures / seconds)), (LogNumber.Width, _size.Width),
                    (LogNumber.Height, _size.Height), (LogNumber.Kbps, (long)(_bytes * 8 / seconds / 1000)), (LogNumber.Rtt, rttMs));
            (_pictures, _bytes) = (0, 0);
            _since.Restart();
        }
    }
}

/// Tells from the messages of the shared code what kind of problem it was, and drops the message itself.
internal static class KnownProblems
{
    private static readonly (string Part, LogProblem Problem)[] Parts =
    {
        ("encoder_create failed", LogProblem.Encoder),
        ("Overlapping failed", LogProblem.Overlap),
        ("Secure desktop", LogProblem.SecureDesktop),
        ("Secure Desktop", LogProblem.SecureDesktop),
        ("UIPI blocked", LogProblem.ElevatedWindow),
        ("CaptureLoop exception", LogProblem.CaptureLoop),
        ("WASAPI loopback unavailable", LogProblem.NoSoundDevice)
    };

    public static LogProblem From(string category, string message)
    {
        foreach (var (part, problem) in Parts)
            if (message.Contains(part, StringComparison.Ordinal)) return problem;
        return category switch
        {
            "START" => LogProblem.Core,
            "CAPTURE" => LogProblem.Capture,
            "AUDIO" => LogProblem.Sound,
            "INPUT" => LogProblem.Input,
            "HOST" or "TOPO" or "MOBILE_VP" => LogProblem.Windows,
            "FILES" => LogProblem.Files,
            "COPY" or "CLIPBOARD" => LogProblem.Clipboard,
            "CRASH" => LogProblem.Crash,
            _ => LogProblem.Other
        };
    }
}
