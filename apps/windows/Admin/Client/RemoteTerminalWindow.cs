using System.Text;
using System.Windows;
using System.Windows.Controls;

namespace SelfRemote.Client;

using SelfRemote.Shared;

/// One command line on the other computer.
public sealed class RemoteTerminalWindow : Window
{
    private readonly RemotePeerSession _session;
    private readonly uint _id;
    private readonly TerminalView _view = new();
    private bool _opening, _running;

    public RemoteTerminalWindow(RemotePeerSession session, uint id)
    {
        _session = session;
        _id = id;
        Title = L10n.F("term.title", session.Alias);
        Width = 860;
        Height = 520;
        MinWidth = 360;
        MinHeight = 200;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        SetResourceReference(BackgroundProperty, "CardBg");
        System.Windows.Automation.AutomationProperties.SetName(_view, "Terminal");
        Content = new Grid { Children = { _view } };
        _view.SendInput = text =>
        {
            if (_running) _session.Bridge.TerminalWrite(_id, Encoding.UTF8.GetBytes(text));
        };
        _view.GridResized = (cols, rows) =>
        {
            if (_running) _session.Bridge.TerminalResize(_id, cols, rows);
        };
        ContentRendered += (_, _) => Open();
        Activated += (_, _) => _view.Focus();
    }

    private void Open()
    {
        if (_opening) return;
        _opening = true;
        _view.Focus();
        if (!_session.IsConnected) { Note(L10n.T("tools.not_connected")); return; }
        // The first output may arrive before the confirmation and can contain a question to answer.
        _running = true;
        _session.Bridge.TerminalOpen(_id, _view.Screen.Cols, _view.Screen.Rows);
    }

    public void OnOpened(bool ok, string error, string shell)
    {
        if (ok) return;
        _running = false;
        Note(L10n.F("term.refused", error));
    }

    public void OnData(byte[] data)
    {
        _view.Feed(data);
        _session.Bridge.TerminalCredit(_id, (uint)data.Length);
    }

    public void OnEnded()
    {
        if (!_running) return;
        _running = false;
        Note(L10n.T("term.ended"));
    }

    private void Note(string text) => _view.Feed(Encoding.UTF8.GetBytes($"\r\n\x1b[0;33m{text}\x1b[0m\r\n"));
}
