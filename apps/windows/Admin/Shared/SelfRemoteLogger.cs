using System.IO;
using System.Text;

namespace SelfRemote.Shared;

public enum SelfRemoteLogLevel
{
    Debug = 0,
    Info = 1,
    Warn = 2,
    Error = 3
}

public static class SelfRemoteLogLevelExtensions
{
    public static string GetTag(this SelfRemoteLogLevel level) => level switch
    {
        SelfRemoteLogLevel.Debug => "DEBUG",
        SelfRemoteLogLevel.Info  => "INFO ",
        SelfRemoteLogLevel.Warn  => "WARN ",
        SelfRemoteLogLevel.Error => "ERROR",
        _ => "INFO "
    };

    public static string GetLabel(this SelfRemoteLogLevel level) => level switch
    {
        SelfRemoteLogLevel.Debug => L10n.T("log.debug"),
        SelfRemoteLogLevel.Info  => L10n.T("log.info"),
        SelfRemoteLogLevel.Warn  => L10n.T("log.warn"),
        SelfRemoteLogLevel.Error => L10n.T("log.error"),
        _ => L10n.T("log.debug")
    };
}

public sealed record SelfRemoteLogEntry(
    ulong Id,
    SelfRemoteLogLevel Level,
    string Category,
    string Formatted
);

/// <summary>
/// Thread-safe structured engineering logger with severity levels, an in-memory 2000-entry ring buffer,
/// and rolling 8 MiB file persistence at <c>%LOCALAPPDATA%\SelfRemote-Admin\Logs\selfremote.log</c>.
/// </summary>
public sealed class SelfRemoteLogger
{
    public static SelfRemoteLogger Shared { get; } = new();

    public string LogDirectoryPath { get; }
    public string LogFilePath { get; }

    private readonly object _lock = new();
    private readonly List<SelfRemoteLogEntry> _ringBuffer = new(2048);
    private ulong _nextId = 1;
    private const int MaxMemoryEntries = 2000;
    private const long MaxFileBytes = 8 * 1024 * 1024;

    public Action<SelfRemoteLogEntry>? OnEntryAppended { get; set; }

    private SelfRemoteLogger()
    {
        var customLogDir = Environment.GetEnvironmentVariable("SELFREMOTE_LOG_DIR");
        var baseDir = !string.IsNullOrWhiteSpace(customLogDir)
            ? customLogDir.Trim()
            : Path.Combine(AppNames.LocalDir, "Logs");
        Directory.CreateDirectory(baseDir);
        LogDirectoryPath = baseDir;
        LogFilePath = Path.Combine(baseDir, "selfremote.log");
    }

    public void Debug(string category, string message) => Log(SelfRemoteLogLevel.Debug, category, message);
    public void Info(string category, string message) => Log(SelfRemoteLogLevel.Info, category, message);
    public void Warn(string category, string message) => Log(SelfRemoteLogLevel.Warn, category, message);
    public void Error(string category, string message) => Log(SelfRemoteLogLevel.Error, category, message);

    /// The file a person can send only learns the kind of a problem. The messages here may hold names and paths.
    private static void KeepKind(SelfRemoteLogLevel level, string category, string message)
    {
        if (level >= SelfRemoteLogLevel.Warn) SessionLog.Shared.Problem(KnownProblems.From(category, message));
    }

    public void Log(SelfRemoteLogLevel level, string category, string message)
    {
        if (string.IsNullOrWhiteSpace(message)) return;
        var trimmed = message.Trim();
        KeepKind(level, category, trimmed);

        SelfRemoteLogEntry entry;
        Action<SelfRemoteLogEntry>? cb;

        lock (_lock)
        {
            var ts = DateTime.Now.ToString("HH:mm:ss.fff");
            var id = _nextId++;
            var line = $"[{ts}] [{level.GetTag()}] [{category}] {trimmed}";
            entry = new SelfRemoteLogEntry(id, level, category, line);
            _ringBuffer.Add(entry);
            if (_ringBuffer.Count > MaxMemoryEntries)
                _ringBuffer.RemoveRange(0, _ringBuffer.Count - MaxMemoryEntries);
            cb = OnEntryAppended;

            AppendLineToDiskNoThrow(line);
        }

        if (cb != null)
        {
            var app = System.Windows.Application.Current;
            if (app?.Dispatcher != null && !app.Dispatcher.CheckAccess())
            {
                app.Dispatcher.BeginInvoke(() => cb(entry));
            }
            else
            {
                cb(entry);
            }
        }
    }

    public List<SelfRemoteLogEntry> RecentEntries(SelfRemoteLogLevel minLevel = SelfRemoteLogLevel.Debug, int limit = 500)
    {
        lock (_lock)
        {
            var filtered = minLevel == SelfRemoteLogLevel.Debug
                ? _ringBuffer
                : _ringBuffer.Where(e => e.Level >= minLevel).ToList();
            if (filtered.Count <= limit)
                return new List<SelfRemoteLogEntry>(filtered);
            return filtered.Skip(filtered.Count - limit).ToList();
        }
    }

    public void Clear()
    {
        lock (_lock)
        {
            _ringBuffer.Clear();
            try
            {
                File.WriteAllText(LogFilePath, "", Encoding.UTF8);
            }
            catch
            {
            }
        }
    }

    public string BuildDiagnosticReport(
        string appVersion,
        string roleSummary,
        string schemeSummary,
        string capabilitiesSummary,
        string stateSnapshot,
        SelfRemoteLogLevel minLevel = SelfRemoteLogLevel.Debug,
        int limit = 500
    )
    {
        var osDesc = System.Runtime.InteropServices.RuntimeInformation.OSDescription;
        var displays = DescribeActiveMonitors();
        var sb = new StringBuilder();
        sb.AppendLine("=== SelfRemote Protokoll ===");
        sb.AppendLine($"Version: {appVersion}");
        sb.AppendLine($"Windows: {osDesc}");
        sb.AppendLine($"Role: {roleSummary}");
        sb.AppendLine($"Scheme: {schemeSummary}");
        sb.AppendLine($"Capabilities: {capabilitiesSummary}");
        sb.AppendLine($"State: {stateSnapshot}");
        sb.AppendLine($"Displays: {displays}");
        sb.AppendLine($"LogFile: {LogFilePath}");
        sb.AppendLine("========================================");
        foreach (var entry in RecentEntries(minLevel, limit))
        {
            sb.AppendLine(entry.Formatted);
        }
        return sb.ToString();
    }

    private static string DescribeActiveMonitors()
    {
        try
        {
            var screens = System.Windows.Forms.Screen.AllScreens;
            if (screens.Length == 0) return "none";
            return string.Join(" | ", screens.Select((s, i) =>
            {
                var tag = s.Primary ? "MAIN" : "EXT";
                var b = s.Bounds;
                return $"#{i}({tag}) {b.X},{b.Y} {b.Width}x{b.Height}";
            }));
        }
        catch
        {
            return "unknown";
        }
    }

    private void AppendLineToDiskNoThrow(string line)
    {
        try
        {
            var fi = new FileInfo(LogFilePath);
            if (fi.Exists && fi.Length >= MaxFileBytes)
            {
                var backup = Path.Combine(LogDirectoryPath, "selfremote.prev.log");
                if (File.Exists(backup)) File.Delete(backup);
                File.Move(LogFilePath, backup);
            }
            File.AppendAllText(LogFilePath, line + Environment.NewLine, Encoding.UTF8);
        }
        catch
        {
        }
    }
}
