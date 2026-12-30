using System.IO;
using System.Text.Json;
using SelfRemote.Shared;

namespace SelfRemote.Client;

public sealed class SessionHistoryEntry
{
    public string Name { get; init; } = "";
    public DateTime StartedUtc { get; init; }

    /// Null while the session runs, or when the program ended without closing it.
    public int? Seconds { get; init; }
}

/// Past remote sessions of this computer, newest first. Stays in the local config folder.
public sealed class SessionHistoryStore
{
    private const int MaxEntries = 200;
    private const string FileName = "session_history.json";

    private readonly string _filePath;
    private readonly Dictionary<string, SessionHistoryEntry> _running = new(StringComparer.Ordinal);

    public IReadOnlyList<SessionHistoryEntry> Entries { get; private set; }

    /// Grows with every change, so views know when to rebuild.
    public int Revision { get; private set; }

    public SessionHistoryStore(string directory)
    {
        _filePath = Path.Combine(directory, FileName);
        Entries = Load();
    }

    public bool IsRunning(SessionHistoryEntry entry) => _running.ContainsValue(entry);

    /// A reconnect of a session that is still open continues its entry.
    public void Begin(string sessionId, string name)
    {
        if (_running.ContainsKey(sessionId)) return;
        var entry = new SessionHistoryEntry { Name = name, StartedUtc = DateTime.UtcNow };
        _running[sessionId] = entry;
        Replace(Entries.Prepend(entry));
    }

    public void EndAllExcept(IEnumerable<string> openSessionIds)
    {
        var ended = _running.Keys.Except(openSessionIds, StringComparer.Ordinal).ToList();
        if (ended.Count == 0) return;

        var list = Entries;
        foreach (string id in ended)
        {
            _running.Remove(id, out var entry);
            if (entry == null) continue;
            var done = new SessionHistoryEntry
            {
                Name = entry.Name,
                StartedUtc = entry.StartedUtc,
                Seconds = Math.Max(0, (int)(DateTime.UtcNow - entry.StartedUtc).TotalSeconds)
            };
            list = list.Select(e => ReferenceEquals(e, entry) ? done : e).ToList();
        }
        Replace(list);
    }

    /// Deletes all finished sessions; running ones stay.
    public void Clear() => Replace(Entries.Where(IsRunning));

    private void Replace(IEnumerable<SessionHistoryEntry> entries)
    {
        Entries = entries.Take(MaxEntries).ToList();
        Revision++;
        try
        {
            File.WriteAllText(_filePath, JsonSerializer.Serialize(Entries));
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            SelfRemoteLogger.Shared.Warn("HISTORY", $"Verlauf nicht gespeichert: {ex.Message}");
        }
    }

    private IReadOnlyList<SessionHistoryEntry> Load()
    {
        if (!File.Exists(_filePath)) return Array.Empty<SessionHistoryEntry>();
        try
        {
            return JsonSerializer.Deserialize<List<SessionHistoryEntry>>(File.ReadAllText(_filePath))
                ?? new List<SessionHistoryEntry>();
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException)
        {
            SelfRemoteLogger.Shared.Warn("HISTORY", $"Verlauf nicht lesbar: {ex.Message}");
            return Array.Empty<SessionHistoryEntry>();
        }
    }
}
