using System.ComponentModel;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Windows;

namespace SelfRemote.Client;

using SelfRemote.Shared;

public sealed record RemoteReply(bool Ok, string Error, JsonElement Result);

public sealed record RemoteEntry(
    [property: JsonPropertyName("name")] string Name,
    [property: JsonPropertyName("path")] string Path,
    [property: JsonPropertyName("is_dir")] bool IsDir,
    [property: JsonPropertyName("is_symlink")] bool IsSymlink,
    [property: JsonPropertyName("size")] ulong Size,
    [property: JsonPropertyName("modified_ms")] ulong ModifiedMs);

public sealed record RemotePlace(
    [property: JsonPropertyName("label")] string Label,
    [property: JsonPropertyName("path")] string Path,
    [property: JsonPropertyName("kind")] string Kind);

public sealed record RemoteRoots(
    [property: JsonPropertyName("home_path")] string HomePath,
    [property: JsonPropertyName("path_separator")] string Separator,
    [property: JsonPropertyName("roots")] List<RemotePlace> Places);

public sealed record RemoteFolder(
    [property: JsonPropertyName("path")] string Path,
    [property: JsonPropertyName("parent_path")] string ParentPath,
    [property: JsonPropertyName("entries")] List<RemoteEntry> Entries);

/// File manager and terminal of one session. Everything here runs on the user interface thread.
public sealed class RemoteTools
{
    private static readonly TimeSpan ReplyTimeout = TimeSpan.FromSeconds(20);
    /// A running transfer reports several times per second; this long without news means it is dead.
    private static readonly TimeSpan TransferSilence = TimeSpan.FromSeconds(40);

    private sealed class Transfer
    {
        public readonly TaskCompletionSource<string?> Done = new();
        public required IProgress<(ulong Done, ulong Total)> Progress;
        public DateTime LastNews = DateTime.UtcNow;
    }

    private readonly RemotePeerSession _session;
    private readonly Dictionary<ulong, TaskCompletionSource<RemoteReply>> _replies = new();
    private readonly Dictionary<string, Transfer> _transfers = new();
    private readonly Dictionary<uint, RemoteTerminalWindow> _terminals = new();
    private RemoteFilesWindow? _files;
    private ulong _lastRequest;
    private uint _lastTerminal;

    public RemoteTools(RemotePeerSession session)
    {
        _session = session;
        session.PropertyChanged += OnSessionChanged;
    }

    public string Alias => _session.Alias;
    public bool IsConnected => _session.IsConnected;
    public event Action? ConnectionChanged;

    public void ShowFiles()
    {
        if (_files == null)
        {
            _files = new RemoteFilesWindow(this);
            _files.Closed += (_, _) => _files = null;
            _files.Show();
            return;
        }
        if (_files.WindowState == WindowState.Minimized) _files.WindowState = WindowState.Normal;
        _files.Activate();
    }

    public void ShowTerminal()
    {
        uint id = ++_lastTerminal;
        var window = new RemoteTerminalWindow(_session, id);
        _terminals[id] = window;
        window.Closed += (_, _) =>
        {
            _terminals.Remove(id);
            _session.Bridge.TerminalClose(id);
        };
        window.Show();
    }

    public void CloseWindows()
    {
        _files?.Close();
        foreach (var window in _terminals.Values.ToList()) window.Close();
    }

    /// Returns true when the message belonged to the file manager or a terminal.
    public bool Handle(ControlEventMessage evt)
    {
        switch (evt.Type)
        {
            case "fs_response":
                OnReply(evt);
                return true;
            case "fs_transfer_progress":
                OnTransferNews(evt);
                return true;
            case "term_open_resp":
                if (_terminals.TryGetValue(evt.TermId ?? 0, out var opened))
                    opened.OnOpened(evt.Ok ?? false, evt.Error ?? "", evt.ShellName ?? "");
                return true;
            case "term_data":
                if (_terminals.TryGetValue(evt.TermId ?? 0, out var terminal) && evt.DataB64 is { } data)
                    terminal.OnData(Convert.FromBase64String(data));
                return true;
            case "term_close":
                if (_terminals.TryGetValue(evt.TermId ?? 0, out var ended)) ended.OnEnded();
                return true;
            default:
                return false;
        }
    }

    public async Task<RemoteReply> AskAsync(string op, object? args = null)
    {
        if (!IsConnected) return Failed(L10n.T("tools.not_connected"));
        ulong id = ++_lastRequest;
        var request = new Dictionary<string, object> { ["req_id"] = id, ["op"] = op };
        foreach (var p in args?.GetType().GetProperties() ?? Array.Empty<System.Reflection.PropertyInfo>())
            request[p.Name] = p.GetValue(args)!;
        var reply = new TaskCompletionSource<RemoteReply>();
        _replies[id] = reply;
        _session.Bridge.FileRequest(JsonSerializer.Serialize(request));
        try
        {
            return await Task.WhenAny(reply.Task, Task.Delay(ReplyTimeout)) == reply.Task
                ? await reply.Task
                : Failed(L10n.T("tools.no_answer"));
        }
        finally
        {
            _replies.Remove(id);
        }
    }

    /// Returns null on success, otherwise the reason; an empty reason means cancelled.
    public Task<string?> UploadAsync(string localPath, string remotePath, IProgress<(ulong, ulong)> progress, CancellationToken cancel)
        => RunTransferAsync(progress, cancel, id => _session.Bridge.FileUpload(id, localPath, remotePath));

    public Task<string?> DownloadAsync(string remotePath, string localPath, IProgress<(ulong, ulong)> progress, CancellationToken cancel)
        => RunTransferAsync(progress, cancel, id =>
        {
            ulong request = ++_lastRequest;
            var reply = new TaskCompletionSource<RemoteReply>();
            _replies[request] = reply;
            _ = reply.Task.ContinueWith(t =>
            {
                _replies.Remove(request);
                if (!t.Result.Ok) Finish(id, t.Result.Error);
            }, TaskScheduler.FromCurrentSynchronizationContext());
            _session.Bridge.FileDownload(request, id, remotePath, localPath);
        });

    private async Task<string?> RunTransferAsync(IProgress<(ulong, ulong)> progress, CancellationToken cancel, Action<string> start)
    {
        if (cancel.IsCancellationRequested) return "";
        if (!IsConnected) return L10n.T("tools.not_connected");
        string id = Guid.NewGuid().ToString("N");
        var transfer = new Transfer { Progress = progress };
        _transfers[id] = transfer;
        using var registration = cancel.Register(() =>
        {
            _session.Bridge.FileCancel(id);
            Finish(id, "");
        });
        start(id);
        while (await Task.WhenAny(transfer.Done.Task, Task.Delay(1000)) != transfer.Done.Task)
        {
            if (DateTime.UtcNow - transfer.LastNews <= TransferSilence) continue;
            _session.Bridge.FileCancel(id);
            Finish(id, L10n.T("tools.no_answer"));
        }
        return await transfer.Done.Task;
    }

    private void Finish(string id, string? error)
    {
        if (_transfers.Remove(id, out var transfer)) transfer.Done.TrySetResult(error);
    }

    private void OnReply(ControlEventMessage evt)
    {
        if (_replies.TryGetValue(evt.ReqId ?? 0, out var reply))
            reply.TrySetResult(new RemoteReply(evt.Ok ?? false, evt.Error ?? "", evt.ResultJson ?? default));
    }

    private void OnTransferNews(ControlEventMessage evt)
    {
        string id = evt.TransferId ?? "";
        if (!_transfers.TryGetValue(id, out var transfer)) return;
        transfer.LastNews = DateTime.UtcNow;
        transfer.Progress.Report((evt.TransferredBytes ?? 0, evt.TotalBytes ?? 0));
        switch (evt.State)
        {
            case 0: Finish(id, null); break;
            case 3: Finish(id, string.IsNullOrEmpty(evt.Error) ? L10n.T("tools.failed") : evt.Error); break;
            case 4: Finish(id, ""); break;
        }
    }

    private void OnSessionChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName != nameof(RemotePeerSession.IsConnected)) return;
        if (!IsConnected)
        {
            foreach (var reply in _replies.Values.ToList()) reply.TrySetResult(Failed(L10n.T("tools.not_connected")));
            foreach (string id in _transfers.Keys.ToList()) Finish(id, L10n.T("tools.not_connected"));
            foreach (var terminal in _terminals.Values.ToList()) terminal.OnEnded();
        }
        ConnectionChanged?.Invoke();
    }

    private static RemoteReply Failed(string error) => new(false, error, default);
}
