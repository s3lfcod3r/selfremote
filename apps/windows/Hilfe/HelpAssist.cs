using System.ComponentModel;
using System.IO;
using System.Windows.Threading;
using Microsoft.Win32;
using SelfRemote.Hilfe.Rights;
using SelfRemote.Host;
using SelfRemote.Shared;

namespace SelfRemote.Hilfe;

internal enum RightsState { Off, Asking, On }

/// The part of a session beyond picture, mouse and files: screens, drawing, messages, facts about the
/// computer, a restart and administrator rights. Runs on the thread of the window.
internal sealed class HelpAssist : IDisposable
{
    private static readonly TimeSpan AnswerTravelTime = TimeSpan.FromMilliseconds(900);
    private static readonly TimeSpan RestartPatience = TimeSpan.FromMinutes(3);

    private readonly Dispatcher _ui;
    private readonly SelfRemoteBridge _bridge;
    private readonly MultiWindowCaptureManager _capture;
    private readonly InputInjector _input;
    private readonly CancellationTokenSource _ending = new();
    private volatile RightsHelper? _rights;
    private bool _isOver;

    public RightsState Rights { get; private set; }

    public event Action<AssistMessage, ScreenArea>? Drawn;
    public event Action? DrawingOver;
    public event Action<string>? TextArrived;

    /// Before mouse and keyboard change hands, so that no key stays down.
    public Action? BeforeInputChanges { get; set; }

    public HelpAssist(Dispatcher ui, SelfRemoteBridge bridge, MultiWindowCaptureManager capture, InputInjector input)
    {
        (_ui, _bridge, _capture, _input) = (ui, bridge, capture, input);
        _capture.OpenDesktop = screen => _rights?.OpenDesktop(screen);
        Show(ScreenArea.Find(0));
        SystemEvents.DisplaySettingsChanged += OnScreensChanged;
    }

    /// True when the agent took it.
    public bool TryInject(ControlEventMessage message)
    {
        if (_rights is not { } rights || message.Type is not ("mouse" or "scroll" or "key" or "text_commit")) return false;
        rights.Send(message);
        _capture.NotifyUserInput(message.WindowId ?? 0);
        return true;
    }

    public void SendHost() => _bridge.SendAssist(new AssistMessage
    {
        Kind = AssistMessage.Host, CanChat = true, CanDraw = true, CanInfo = true, CanRestart = true,
        CanElevate = Rights == RightsState.Off, IsElevated = Rights == RightsState.On,
        Screens = ScreenArea.Describe(), Screen = _capture.Screen.Id
    });

    public void Handle(AssistMessage message)
    {
        switch (message.Kind)
        {
            case AssistMessage.ChatText when !string.IsNullOrWhiteSpace(message.Text):
                TextArrived?.Invoke(message.Text);
                break;
            case AssistMessage.Stroke:
                Drawn?.Invoke(message, _capture.Screen);
                break;
            case AssistMessage.ShowScreen when message.Id is { } id:
                Show(ScreenArea.Find(id));
                SendHost();
                break;
            case AssistMessage.Ask when message.What == AssistWhat.Host:
                SendHost();
                break;
            // Only arrives when the person already said yes; the core asks otherwise.
            case AssistMessage.Ask when message.What == AssistWhat.Info:
                SendFacts();
                break;
            case AssistMessage.Ask when message.What == AssistWhat.Elevate:
                StartRights();
                break;
        }
    }

    public bool SendText(string text) => _bridge.SendAssist(new AssistMessage { Kind = AssistMessage.ChatText, Text = text });

    /// The person answered the question, or took the permission back.
    public void Decided(HelpTool tool, bool allowed, bool wasAsked)
    {
        if (WordFor(tool) is not { } what) return;
        if (!allowed)
        {
            if (tool == HelpTool.Elevate) StopRights();
            if (wasAsked) Answer(what, AssistOutcome.Denied);
            return;
        }
        switch (tool)
        {
            case HelpTool.Info: SendFacts(); break;
            case HelpTool.Restart: Restart(); break;
            default: StartRights(); break;
        }
    }

    private static string? WordFor(HelpTool tool) => tool switch
    {
        HelpTool.Info => AssistWhat.Info,
        HelpTool.Restart => AssistWhat.Restart,
        HelpTool.Elevate => AssistWhat.Elevate,
        _ => null
    };

    private void Answer(string what, string outcome) => _bridge.SendAssist(AssistMessage.AnswerTo(what, outcome));

    private void Show(ScreenArea screen)
    {
        if (screen == _capture.Screen) return;
        BeforeInputChanges?.Invoke();
        DrawingOver?.Invoke();
        _input.Screen = screen;
        _rights?.Show(screen);
        _capture.ShowScreen(screen);
    }

    /// From a thread of Windows: a screen was plugged in, switched off or has another size now.
    private void OnScreensChanged(object? sender, EventArgs e) => _ui.BeginInvoke(() =>
    {
        if (_isOver) return;
        Show(ScreenArea.Find(_capture.Screen.Id));
        SendHost();
    });

    private async void SendFacts()
    {
        try
        {
            var facts = await Task.Run(ComputerFacts.Collect);
            if (!_isOver) _bridge.SendAssist(new AssistMessage { Kind = AssistMessage.Answer, What = AssistWhat.Info, Outcome = AssistOutcome.Done, Facts = facts });
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or Win32Exception or System.Security.SecurityException)
        {
            SessionLog.Shared.Problem(LogProblem.Other, ex);
            if (!_isOver) Answer(AssistWhat.Info, AssistOutcome.Failed);
        }
    }

    private async void Restart()
    {
        try
        {
            if (_bridge.HelpPrepareReturn() is not { } coming) throw new InvalidOperationException("No number for later.");
            HelpReturn.Prepare(coming.Secret);
            _bridge.SendAssist(new AssistMessage { Kind = AssistMessage.Answer, What = AssistWhat.Restart, Outcome = AssistOutcome.Done, Number = coming.Number });
            await Task.Delay(AnswerTravelTime);
            if (_isOver)
            {
                HelpReturn.Forget();
                return;
            }
            HelpReturn.RestartWindows();
            await Task.Delay(RestartPatience);
            // Somebody stopped it. Then nothing may open at the next start.
            if (HelpReturn.IsEnding) return;
            HelpReturn.Forget();
            if (!_isOver) Answer(AssistWhat.Restart, AssistOutcome.Failed);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or Win32Exception or InvalidOperationException
            or System.Security.Cryptography.CryptographicException or System.Security.SecurityException)
        {
            SessionLog.Shared.Problem(LogProblem.Restart, ex);
            HelpReturn.Forget();
            if (!_isOver) Answer(AssistWhat.Restart, AssistOutcome.Failed);
        }
    }

    private async void StartRights()
    {
        if (Rights == RightsState.On) Answer(AssistWhat.Elevate, AssistOutcome.Done);
        if (Rights != RightsState.Off) return;
        Rights = RightsState.Asking;
        var rights = await RightsHelper.StartAsync(_ending.Token);
        if (_isOver || Rights != RightsState.Asking)
        {
            rights?.Dispose();
            return;
        }
        if (rights == null)
        {
            Rights = RightsState.Off;
            _bridge.HelpSetTool((byte)HelpTool.Elevate, false);
            Answer(AssistWhat.Elevate, AssistOutcome.Failed);
            SendHost();
            return;
        }
        rights.CursorChanged = kind => _bridge.SendCursorUpdate(kind);
        rights.Lost = () => _ui.BeginInvoke(() =>
        {
            if (_rights != rights) return;
            _bridge.HelpSetTool((byte)HelpTool.Elevate, false);
            StopRights();
        });
        rights.Show(_capture.Screen);
        BeforeInputChanges?.Invoke();
        _rights = rights;
        Rights = RightsState.On;
        _capture.RestartDesktop();
        Answer(AssistWhat.Elevate, AssistOutcome.Done);
        SendHost();
    }

    private void StopRights()
    {
        var rights = _rights;
        bool wasOn = Rights != RightsState.Off;
        BeforeInputChanges?.Invoke();
        _rights = null;
        Rights = RightsState.Off;
        rights?.Dispose();
        if (_isOver || !wasOn) return;
        _capture.RestartDesktop();
        SendHost();
    }

    public void Dispose()
    {
        if (_isOver) return;
        _isOver = true;
        SystemEvents.DisplaySettingsChanged -= OnScreensChanged;
        _ending.Cancel();
        StopRights();
        DrawingOver?.Invoke();
    }
}
