using System.Diagnostics;
using System.Windows;
using System.Windows.Threading;
using SelfRemote.Shared;

namespace SelfRemote.Hilfe;

/// Connects the window with the session: asks the core a few times a second and shows what it says.
internal sealed class HelpController : IDisposable
{
    private static readonly TimeSpan PollInterval = TimeSpan.FromMilliseconds(250);
    private static readonly TimeSpan ConnectPatience = TimeSpan.FromSeconds(12);

    private readonly HelpWindow _window;
    private readonly DispatcherTimer _timer;
    private readonly Stopwatch _connecting = new();
    private readonly Stopwatch _running = new();
    private HelpSession? _session;
    private bool _declined;
    private HelpTool _question;
    private HelpScreen? _shown;

    public HelpController(HelpWindow window)
    {
        _window = window;
        _window.Answered += Answer;
        _window.ControlChanged += allowed => _session?.SetControl(allowed);
        _window.ToolAnswered += (tool, allowed) =>
        {
            _session?.SetTool(tool, allowed);
            Update();
        };
        _window.MicrophoneChanged += isOn =>
        {
            _session?.Voice.SetMicrophone(isOn);
            Update();
        };
        _window.EndRequested += Finish;
        _window.RestartRequested += Start;
        _timer = new DispatcherTimer(DispatcherPriority.Normal, window.Dispatcher) { Interval = PollInterval };
        _timer.Tick += (_, _) => Update();
    }

    public void Start()
    {
        _session?.DisposeLater();
        _session = null;
        _declined = false;
        _question = HelpTool.None;
        _running.Reset();
        _connecting.Restart();
        Show(new HelpScreen(HelpView.Connecting));
        try
        {
            _session = new HelpSession(_window.Dispatcher);
        }
        catch (Exception ex) when (ex is InvalidOperationException or DllNotFoundException or EntryPointNotFoundException)
        {
            _timer.Stop();
            SessionLog.Shared.Problem(LogProblem.Core, ex);
            System.Windows.MessageBox.Show(Texts.StartFailed, Texts.ProgramName, MessageBoxButton.OK, MessageBoxImage.Error);
            _window.Close();
            return;
        }
        _timer.Start();
    }

    public void CutOff() => _session?.CutOff();

    public void Dispose()
    {
        _timer.Stop();
        _session?.Dispose();
        _session = null;
    }

    private void Update()
    {
        if (_session is not { } session) return;
        var status = session.Status;
        switch (status.Phase)
        {
            case HelpPhase.Asking:
                Show(new HelpScreen(HelpView.Asking));
                break;
            case HelpPhase.Running:
                if (!_running.IsRunning) _running.Start();
                if (status.Question != _question && status.Question != HelpTool.None) session.OnQuestion();
                _question = status.Question;
                session.ReportPictures();
                Show(new HelpScreen(HelpView.Running, "", status.Control, status.FilesOpen, status.TerminalOpen,
                    TimeSpan.FromSeconds((int)_running.Elapsed.TotalSeconds), status.Interrupted, session.Voice.State,
                    status.FilesAllowed, status.TerminalAllowed, status.Question));
                break;
            case HelpPhase.Over:
                Finish();
                break;
            default:
                Show(WaitingScreen(session, status.Network));
                break;
        }
    }

    private void Show(HelpScreen screen)
    {
        SessionNotes.Changed(_shown, screen);
        _shown = screen;
        _window.Render(screen);
    }

    private HelpScreen WaitingScreen(HelpSession session, HelpNetwork network)
    {
        if (network == HelpNetwork.Reachable)
        {
            _connecting.Restart();
            return new HelpScreen(HelpView.Ready, session.Number);
        }
        // Short interruptions happen, for example when the computer wakes up.
        if (_connecting.Elapsed < ConnectPatience) return new HelpScreen(HelpView.Connecting);
        return new HelpScreen(network == HelpNetwork.Refused ? HelpView.Refused : HelpView.Offline);
    }

    private void Answer(bool allow, bool control)
    {
        if (_session is not { } session || session.Status is not { Phase: HelpPhase.Asking } status) return;
        if (session.Answer(status.RequestId, allow, control)) _declined = !allow;
        Update();
    }

    private void Finish()
    {
        _timer.Stop();
        _session?.DisposeLater();
        _session = null;
        Show(new HelpScreen(_declined ? HelpView.Declined : HelpView.Ended));
    }
}
