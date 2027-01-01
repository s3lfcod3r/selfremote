using System.ComponentModel;
using System.Windows;
using System.Windows.Threading;

namespace SelfRemote.Client;

using SelfRemote.Shared;

public sealed record ChatLine(bool IsMine, string Text);

/// Chat, screens, drawing and the questions about facts, restart and rights of one session.
/// Everything here runs on the user interface thread and lives only as long as the session.
public sealed class RemoteAssist
{
    private const int MaxChatLines = 500;
    private static readonly TimeSpan NoticeTime = TimeSpan.FromSeconds(7);

    private readonly RemotePeerSession _session;
    private readonly List<ChatLine> _chat = new();
    private readonly HashSet<string> _asked = new(StringComparer.Ordinal);
    private AssistMessage? _offer;
    private DispatcherTimer? _noticeTimer;
    private RemoteChatWindow? _chatWindow;
    private RemoteFactsWindow? _factsWindow;

    public RemoteAssist(RemotePeerSession session)
    {
        _session = session;
        session.PropertyChanged += OnSessionChanged;
    }

    /// What is offered, the notice or the number of unread messages is different now.
    public event Action? Changed;
    public event Action<ChatLine>? ChatAdded;
    /// Only from an own computer with permanent access.
    public Action<IReadOnlyList<string>>? OnWakeMacs { get; set; }

    public string Alias => _session.Alias;
    public bool IsConnected => _session.IsConnected;
    public bool CanChat => _offer?.CanChat == true;
    public bool CanDraw => _offer?.CanDraw == true;
    public bool CanInfo => _offer?.CanInfo == true;
    public bool CanRestart => _offer?.CanRestart == true;
    public bool CanElevate => _offer?.CanElevate == true;
    public bool IsElevated => _offer?.IsElevated == true;
    public IReadOnlyList<AssistScreen> Screens => _offer?.Screens ?? new List<AssistScreen>();
    public uint Screen => _offer?.Screen ?? 0;
    public IReadOnlyList<ChatLine> Chat => _chat;
    public int Unread { get; private set; }
    public string? Notice { get; private set; }
    public bool HasActiveWindow => _chatWindow?.IsActive == true || _factsWindow?.IsActive == true;

    /// Returns true when the message belonged here.
    public bool Handle(ControlEventMessage evt)
    {
        if (evt.Type != "assist") return false;
        if (evt.Assist is not { } message) return true;
        switch (message.Kind)
        {
            case AssistMessage.Host: OnOffer(message); break;
            case AssistMessage.Answer: OnAnswer(message); break;
            case AssistMessage.ChatText: OnChatText(message.Text); break;
        }
        return true;
    }

    /// Old help programs do not answer this, so nothing new is shown for them.
    public void OnConnected() => _session.Bridge.SendAssist(new AssistMessage { Kind = AssistMessage.Ask, What = AssistWhat.Host });

    public void Ask(string what)
    {
        _asked.Add(what);
        if (Send(new AssistMessage { Kind = AssistMessage.Ask, What = what })) return;
        _asked.Remove(what);
    }

    public void ShowScreen(uint id) => Send(new AssistMessage { Kind = AssistMessage.ShowScreen, Id = id });

    public void SendStroke(StrokePart part) => _session.Bridge.SendAssist(new AssistMessage
    {
        Kind = AssistMessage.Stroke,
        Id = part.Id,
        Points = part.Points,
        Done = part.Done
    });

    public bool SendChat(string raw)
    {
        string text = AssistRules.ChatText(raw);
        if (text.Length == 0 || !Send(new AssistMessage { Kind = AssistMessage.ChatText, Text = text })) return false;
        AddChat(new ChatLine(true, text));
        return true;
    }

    public void ShowChat(Window? owner = null)
    {
        if (_chatWindow == null)
        {
            _chatWindow = new RemoteChatWindow(this) { Owner = owner };
            _chatWindow.Closed += (_, _) => _chatWindow = null;
            _chatWindow.Show();
        }
        if (_chatWindow.WindowState == WindowState.Minimized) _chatWindow.WindowState = WindowState.Normal;
        _chatWindow.Activate();
        MarkChatRead();
    }

    public void MarkChatRead()
    {
        if (Unread == 0) return;
        Unread = 0;
        Changed?.Invoke();
    }

    /// A short line in the picture and on the start page. `stays` keeps it until the next one.
    public void Notify(string text, bool stays = false)
    {
        Notice = text;
        _noticeTimer?.Stop();
        if (!stays)
        {
            if (_noticeTimer == null)
            {
                _noticeTimer = new DispatcherTimer { Interval = NoticeTime };
                _noticeTimer.Tick += (_, _) =>
                {
                    ClearNotice();
                    Changed?.Invoke();
                };
            }
            _noticeTimer.Start();
        }
        Changed?.Invoke();
    }

    /// Nothing of a session stays behind, neither the chat nor the facts.
    public void EndSession()
    {
        _chatWindow?.Close();
        _factsWindow?.Close();
        bool hadContent = _offer != null || Notice != null || _chat.Count > 0;
        _chat.Clear();
        Unread = 0;
        ForgetConnection();
        if (hadContent) Changed?.Invoke();
    }

    private void ForgetConnection()
    {
        _offer = null;
        _asked.Clear();
        ClearNotice();
    }

    private void ClearNotice()
    {
        _noticeTimer?.Stop();
        Notice = null;
    }

    private bool Send(AssistMessage message)
    {
        if (IsConnected && _session.Bridge.SendAssist(message)) return true;
        Notify(L10n.T("tools.not_connected"));
        return false;
    }

    private void OnOffer(AssistMessage offer)
    {
        _offer = offer;
        if (!_session.IsHelpProgram)
        {
            var macs = AssistRules.WakeMacs(offer.WakeMacs);
            if (macs.Count > 0) OnWakeMacs?.Invoke(macs);
        }
        Changed?.Invoke();
    }

    private void OnAnswer(AssistMessage answer)
    {
        string what = answer.What ?? "";
        // Only what was asked for here: the other side cannot open windows or name a number on its own.
        bool isCalledOff = what == AssistWhat.Restart && answer.Outcome == AssistOutcome.Failed && _session.CallOffReturn();
        if (!_asked.Contains(what) && !isCalledOff) return;
        if (answer.Outcome == AssistOutcome.Waiting)
        {
            Notify(L10n.T("assist.waiting"), stays: true);
            return;
        }
        _asked.Remove(what);
        switch (answer.Outcome)
        {
            case AssistOutcome.Done: OnDone(what, answer); break;
            case AssistOutcome.Denied: Notify(L10n.T("assist.denied")); break;
            case AssistOutcome.Busy: Notify(L10n.T("assist.busy")); break;
            case AssistOutcome.Unsupported: Notify(L10n.T("assist.unsupported")); break;
            default: Notify(L10n.T("assist.failed")); break;
        }
    }

    private void OnDone(string what, AssistMessage answer)
    {
        switch (what)
        {
            case AssistWhat.Info when answer.Facts is { } facts:
                ClearNotice();
                Changed?.Invoke();
                ShowFacts(facts);
                break;
            case AssistWhat.Restart:
                string number = AssistRules.ReturnNumber(answer.Number);
                if (number.Length > 0) _session.ExpectReturn(number);
                Notify(L10n.T(number.Length > 0 ? "assist.restart_wait" : "assist.restart_plain"), stays: true);
                break;
            case AssistWhat.Elevate:
                Notify(L10n.T("assist.elevated"));
                break;
            default:
                Notify(L10n.T("assist.failed"));
                break;
        }
    }

    private void OnChatText(string? raw)
    {
        string text = AssistRules.ChatText(raw);
        if (text.Length == 0) return;
        bool isSeen = _chatWindow is { IsActive: true };
        if (!isSeen) Unread++;
        AddChat(new ChatLine(false, text));
        if (!isSeen) Notify(L10n.T("assist.chat_new"));
    }

    private void AddChat(ChatLine line)
    {
        _chat.Add(line);
        if (_chat.Count > MaxChatLines) _chat.RemoveAt(0);
        ChatAdded?.Invoke(line);
    }

    private void ShowFacts(AssistFacts facts)
    {
        if (_factsWindow == null)
        {
            _factsWindow = new RemoteFactsWindow();
            _factsWindow.Closed += (_, _) => _factsWindow = null;
        }
        _factsWindow.ShowFacts(Alias, facts);
        _factsWindow.Show();
        _factsWindow.Activate();
    }

    private void OnSessionChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName != nameof(RemotePeerSession.IsConnected)) return;
        if (!IsConnected) ForgetConnection();
        Changed?.Invoke();
    }
}
