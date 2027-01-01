using System.IO;
using System.Security.Principal;
using System.Windows.Threading;
using SelfRemote.Host;
using SelfRemote.Shared;

namespace SelfRemote.Hilfe;

internal enum HelpPhase { Ready, Asking, Running, Over }

/// What mouse and keyboard alone do not include. The numbers are those of the core.
internal enum HelpTool { None, Files, Terminal, Info, Restart, Elevate }

internal enum HelpNetwork { Connecting, Reachable, Offline, Refused }

/// What the core reports, unpacked from one number.
internal readonly record struct HelpStatus(
    HelpPhase Phase, bool Control, bool FilesOpen, bool TerminalOpen, bool Interrupted, HelpNetwork Network, uint RequestId,
    bool FilesAllowed, bool TerminalAllowed, HelpTool Question, bool InfoAllowed)
{
    public static HelpStatus Unpack(ulong bits) => new(
        (HelpPhase)(bits & 3),
        (bits & 4) != 0,
        (bits & 8) != 0,
        (bits & 16) != 0,
        (bits & 32) != 0,
        (HelpNetwork)((bits >> 8) & 3),
        (uint)(bits >> 32),
        (bits & 64) != 0,
        (bits & 128) != 0,
        (HelpTool)((bits >> 10) & 7),
        (bits & (1 << 13)) != 0);
}

/// One number and at most one help session. The core refuses everything until <see cref="Answer"/>
/// said yes; this class only carries the picture, sound and input. A new number needs a new object.
internal sealed class HelpSession : IDisposable
{
    private const ushort AnyPort = 1; // The core picks a free one; 0 would switch the internet part off.
    private const int FramesPerSecond = 60;
    private const int MousePressed = 1;
    private const int MouseReleased = 2;
    private static readonly TimeSpan FileGroupDelay = TimeSpan.FromMilliseconds(140);
    private static readonly TimeSpan CallbackGrace = TimeSpan.FromSeconds(2);

    private readonly Dispatcher _ui;
    private readonly SelfRemoteBridge _bridge;
    private readonly MultiWindowCaptureManager _capture = new();
    private readonly MobileViewportCoordinator _viewport = new(WorkFolder.FullPath);
    private readonly InputInjector _input = new();
    private readonly SleepPreventer _awake = new();
    private readonly ClipboardSyncManager _clipboard = new();
    private readonly Dictionary<uint, List<string>> _droppedFiles = new();
    private readonly object _heldLock = new();
    private readonly Dictionary<uint, ControlEventMessage> _heldKeys = new();
    private readonly Dictionary<uint, ControlEventMessage> _heldButtons = new();
    private readonly PictureCounter _pictures = new();
    private StreamNetworkTier? _way;
    private bool _stopped;

    public VoiceCall Voice { get; }
    public HelpAssist Assist { get; }

    /// `returnSecret` brings back the number from before a restart.
    public HelpSession(Dispatcher ui, string? returnSecret = null)
    {
        _ui = ui;
        _bridge = new SelfRemoteBridge(returnSecret: returnSecret);
        Voice = new VoiceCall(_bridge);
        Assist = new HelpAssist(ui, _bridge, _capture, _input) { BeforeInputChanges = ReleaseHeldInput };
        WireCapture();
        WireInput();
        WireClipboard();
        _bridge.OnStatus = message => OnUi(() => HandleStatus(message));
        _bridge.OnControlEvent = HandleControlEvent;
        if (_bridge.StartHost(AnyPort) == null)
        {
            Assist.Dispose();
            _bridge.Dispose();
            throw new InvalidOperationException("The core did not start.");
        }
    }

    /// Nine digits, or empty while there is none.
    public string Number => _bridge.GetIdentitySnapshot()?.DeviceCode ?? "";

    public HelpStatus Status => _stopped ? new HelpStatus { Phase = HelpPhase.Over } : HelpStatus.Unpack(_bridge.HelpStatus());

    public bool Answer(uint requestId, bool allow, bool control)
        => _bridge.HelpAnswer(requestId, (byte)(!allow ? 0 : control ? 2 : 1));

    public void SetControl(bool allowed)
    {
        _bridge.HelpSetControl(allowed);
        if (allowed)
        {
            _clipboard.Start();
            SendAppList(includeInstalled: false);
            return;
        }
        _clipboard.Stop();
        ReleaseHeldInput();
    }

    /// Answers the open question, or takes a permission back.
    public void SetTool(HelpTool tool, bool allowed)
    {
        bool wasAsked = Status.Question == tool;
        // Without the question there is nothing to allow: it may have been withdrawn a moment ago.
        if (!_bridge.HelpSetTool((byte)tool, allowed) || (allowed && !wasAsked)) return;
        Assist.Decided(tool, allowed, wasAsked);
    }

    /// The core lets nothing through while a question is open, so a held key would stay down.
    public void OnQuestion() => ReleaseHeldInput();

    /// After a crash, from any thread: only cuts the line, everything else goes with the program.
    public void CutOff() => _bridge.StopHost();

    /// Ends the session at once and makes the number worthless.
    public void Stop()
    {
        if (_stopped) return;
        _stopped = true;
        Voice.Dispose();
        Assist.Dispose();
        _bridge.StopHost();
        StopStreams();
        _viewport.RestoreAll();
    }

    public void Dispose()
    {
        Stop();
        _capture.Dispose();
        _input.Dispose();
        _bridge.Dispose();
    }

    /// Like Dispose, but leaves callbacks that are already on their way time to finish.
    public void DisposeLater()
    {
        Stop();
        var timer = new DispatcherTimer(DispatcherPriority.Background, _ui) { Interval = CallbackGrace };
        timer.Tick += (_, _) =>
        {
            timer.Stop();
            Dispose();
        };
        timer.Start();
    }

    private void OnUi(Action action) => _ui.BeginInvoke(() =>
    {
        if (!_stopped) action();
    });

    private void WireCapture()
    {
        _capture.UiDispatcher = _ui;
        _capture.DynamicResolutionEnabled = true;
        _capture.TargetFps = FramesPerSecond;
        _capture.OnEncodedFrame = (codec, flags, window, pts, width, height, data) =>
        {
            _pictures.Add((int)width, (int)height, data.Length);
            _bridge.SendVideoFrame(codec, flags, window, pts, width, height, data);
        };
        _capture.OnEncodedAudio = (codec, flags, channels, rate, pts, data)
            => _bridge.SendAudioFrame(codec, flags, channels, rate, pts, data);
        _capture.OnTopologyChanged = items => _bridge.SendWindowTopology(items);
        _capture.SetAudioPreferences(enabled: true, muteHost: false);
        _viewport.OnWindowFitted = window => OnUi(() => _capture.RequestKeyframe(window));
    }

    private void WireInput()
    {
        using var identity = WindowsIdentity.GetCurrent();
        _input.IsCurrentProcessAdmin = new WindowsPrincipal(identity).IsInRole(WindowsBuiltInRole.Administrator);
        // The pointer follows, so that the person sees what is being shown and hover menus open.
        _input.SilentMode = false;
        _input.HoverCursorSync = true;
        _input.OnBeforeCloseWindow = window => _viewport.RestoreBeforeClosing(window);
        _input.OnCursorKindChanged = kind => _bridge.SendCursorUpdate(kind);
        _input.OnNormalWindowInteracted = window => _capture.NotifyWindowInteracted(window);
        _input.OnUserInputActivity = window => _capture.NotifyUserInput(window);
    }

    private void WireClipboard()
    {
        _clipboard.UiDispatcher = _ui;
        _clipboard.OnSendText = (hash, text) => _bridge.SendClipboardText(hash, text);
        _clipboard.OnSendImage = (hash, mime, data) => _bridge.SendClipboardImage(hash, mime, data);
        _clipboard.OnSendFiles = paths =>
        {
            if (!Status.FilesAllowed) return;
            foreach (string path in paths)
                _bridge.SendFileBlob(0, 0, 0, path);
        };
    }

    private void HandleStatus(string message)
    {
        if (message.StartsWith("client connected:", StringComparison.OrdinalIgnoreCase))
        {
            _awake.SetEnabled(true);
            _capture.RelayBudget = null;
            _capture.ClientQuality = new();
            if (Status.Control) _clipboard.Start();
            SendAppList(includeInstalled: false);
            Assist.SendHost();
            _capture.RequestAllKeyframes();
        }
        else if (message.Contains("disconnected", StringComparison.OrdinalIgnoreCase))
        {
            StopStreams();
        }
    }

    private void StopStreams()
    {
        _capture.StopAll();
        _clipboard.Stop();
        _awake.SetEnabled(false);
        ReleaseHeldInput();
    }

    private void HandleControlEvent(ControlEventMessage message)
    {
        switch (message.Type)
        {
            case "link_quality":
                OnUi(() =>
                {
                    _capture.NetworkTier = StreamNetworkTierExtensions.Parse(message.LinkMode);
                    _capture.LinkRttMs = message.RttMs ?? 0;
                    NoteWay(_capture.NetworkTier);
                });
                break;
            case "relay_budget":
                var budget = RelayStreamBudget.FromEvent(message);
                OnUi(() =>
                {
                    if (budget?.MaxBitrateKbps != _capture.RelayBudget?.MaxBitrateKbps)
                        SessionLog.Shared.Note(LogWord.Budget, (LogNumber.Limit, budget?.MaxBitrateKbps ?? 0));
                    _capture.RelayBudget = budget;
                });
                break;
            case "stream_quality":
                OnUi(() => _capture.ClientQuality = QualityFrom(message));
                break;
            case "congestion_hint":
                OnUi(() =>
                {
                    SessionLog.Shared.Note(LogWord.Congested);
                    _capture.HandleCongestion(message.WindowId ?? 0);
                });
                break;
            case "list_apps_req":
                OnUi(() => SendAppList(message.IncludeInstalled ?? false));
                break;
            case "mobile_viewport":
                FitForPhone(message);
                break;
            case "app_action":
                Task.Run(() =>
                {
                    WindowCatalog.ExecuteAppAction(message.Action ?? 0, message.BundleId ?? "", message.Pid ?? 0,
                        message.WindowId ?? 0, _capture, _viewport);
                    OnUi(() => SendAppList(includeInstalled: false));
                });
                break;
            case "start_session":
                OnUi(() => StartStream(message.BundleId ?? "", message.WindowId ?? 0));
                break;
            case "stop_session":
                if (message.WindowId is { } stopped) OnUi(() => _capture.StopWindow(stopped));
                break;
            case "request_keyframe":
                OnUi(() => _capture.RequestKeyframe(message.WindowId ?? 0));
                break;
            case "audio_control":
                // The sound of this computer always stays on for the person in front of it.
                OnUi(() => _capture.SetAudioPreferences(message.AudioEnabled ?? true, muteHost: false));
                break;
            case "voice":
                Voice.Play(message.DataB64);
                break;
            case "clipboard_sync":
                TakeClipboard(message);
                break;
            case "file_drop":
                OnUi(() => CollectFile(message));
                break;
            case "assist":
                if (message.Assist is { } assist) OnUi(() => Assist.Handle(assist));
                break;
            default:
                RememberHeldInput(message);
                Inject(message);
                break;
        }
    }

    public void ReportPictures() => _pictures.Report(SessionLog.Shared, _capture.LinkRttMs);

    private void NoteWay(StreamNetworkTier way)
    {
        if (_way == way) return;
        _way = way;
        SessionLog.Shared.Note(way switch
        {
            StreamNetworkTier.Lan => LogWord.WayHomeNetwork,
            StreamNetworkTier.WanDirect => LogWord.WayDirect,
            _ => LogWord.WayServer
        }, (LogNumber.Rtt, _capture.LinkRttMs));
    }

    private void StartStream(string app, uint window)
    {
        if (window != 0) _capture.FocusAndShareSpecificWindow(app, window);
        else _capture.AddSharedApp(app);
    }

    private static ClientStreamQualityConfig QualityFrom(ControlEventMessage message)
    {
        bool hevcUnsupported = message.HevcUnsupported ?? false;
        return new ClientStreamQualityConfig(
            Mode: message.QualityMode ?? 0,
            MaxLongEdge: (int)(message.MaxLongEdge ?? 0),
            MaxFps: (int)(message.MaxFps ?? 0),
            MaxBitrateKbps: (int)(message.MaxBitrateKbps ?? 0),
            PreferHevc: (message.PreferHevc ?? false) && !hevcUnsupported,
            HevcUnsupported: hevcUnsupported);
    }

    private void FitForPhone(ControlEventMessage message)
    {
        long orderBefore = _capture.MobileSessionOrderSeq;
        Task.Run(() =>
        {
            _viewport.HandleViewportRequest(message);
            OnUi(() =>
            {
                if (_capture.MobileSessionOrderSeq == orderBefore)
                    _capture.OnMobileViewportTargetReceived(message.Enabled ?? false, message.TargetWindowId ?? 0);
                _capture.SyncNow();
            });
        });
    }

    /// "View only" means the screen: other window titles and installed programs stay private.
    private void SendAppList(bool includeInstalled)
    {
        bool control = Status.Control;
        Task.Run(() =>
        {
            try
            {
                var apps = WindowCatalog.BuildHostAppSummaries(control && includeInstalled, _viewport);
                _bridge.SendAppList(control
                    ? apps
                    : apps.Where(a => a.BundleId == MultiWindowCaptureManager.FullDesktopBundleId).ToList());
            }
            catch (Exception ex)
            {
                SessionLog.Shared.Problem(LogProblem.Windows, ex);
            }
        });
    }

    private void TakeClipboard(ControlEventMessage message)
    {
        var commit = _input.BeginPendingClipboardCommit();
        _ui.BeginInvoke(() =>
        {
            try
            {
                if (_stopped) return;
                _clipboard.ApplyRemoteClipboard(message.ContentHash ?? "", message.ClipKind ?? 0, message.Text,
                    message.MimeType, message.ImageB64, sourceBridge: _bridge);
            }
            finally
            {
                commit.Complete();
            }
        });
    }

    /// Several files arrive one by one; they belong into the clipboard together.
    private void CollectFile(ControlEventMessage message)
    {
        if (message.WindowId is not { } window || string.IsNullOrEmpty(message.LocalPath) || !File.Exists(message.LocalPath))
            return;
        if (_droppedFiles.TryGetValue(window, out var waiting))
        {
            waiting.Add(message.LocalPath);
            return;
        }
        var files = new List<string> { message.LocalPath };
        _droppedFiles[window] = files;
        var timer = new DispatcherTimer(DispatcherPriority.Normal, _ui) { Interval = FileGroupDelay };
        timer.Tick += (_, _) =>
        {
            timer.Stop();
            _droppedFiles.Remove(window);
            if (_stopped) return;
            _clipboard.ApplyRemoteClipboardFiles(files, forceWriteForDropPaste: window != 0);
            if (window != 0) _input.PasteDroppedFiles(window, files);
        };
        timer.Start();
    }

    private void RememberHeldInput(ControlEventMessage message)
    {
        lock (_heldLock)
        {
            if (message.Type == "key" && message.KeyCode is { } key)
            {
                if (message.IsDown == true) _heldKeys[key] = message;
                else _heldKeys.Remove(key);
            }
            else if (message.Type == "mouse")
            {
                uint button = message.Button ?? 0;
                if (message.EventType == MousePressed) _heldButtons[button] = message;
                else if (message.EventType == MouseReleased) _heldButtons.Remove(button);
            }
        }
    }

    /// Once input is refused, the "key up" from the other side is refused as well.
    private void ReleaseHeldInput()
    {
        List<ControlEventMessage> releases;
        lock (_heldLock)
        {
            releases = _heldKeys.Values
                .Select(k => new ControlEventMessage { Type = "key", WindowId = k.WindowId, KeyCode = k.KeyCode, IsDown = false, IsRepeat = false, Modifiers = 0 })
                .Concat(_heldButtons.Values.Select(b => new ControlEventMessage
                {
                    Type = "mouse", WindowId = b.WindowId, X = b.X, Y = b.Y, EventType = MouseReleased,
                    Button = b.Button, ClickCount = b.ClickCount, Modifiers = 0
                }))
                .ToList();
            _heldKeys.Clear();
            _heldButtons.Clear();
        }
        foreach (var release in releases) Inject(release);
    }

    private void Inject(ControlEventMessage message)
    {
        if (!Assist.TryInject(message)) _input.HandleControlEvent(message);
    }
}
