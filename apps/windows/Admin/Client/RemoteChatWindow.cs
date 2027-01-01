using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using WpfButton = System.Windows.Controls.Button;
using WpfTextBox = System.Windows.Controls.TextBox;
using WpfControl = System.Windows.Controls.Control;
using WpfKeyEventArgs = System.Windows.Input.KeyEventArgs;
using WpfHorizontal = System.Windows.HorizontalAlignment;

namespace SelfRemote.Client;

using SelfRemote.Shared;

/// Written messages of one session. Plain text only, nothing is stored.
public sealed class RemoteChatWindow : Window
{
    private readonly RemoteAssist _assist;
    private readonly StackPanel _lines = new() { Margin = new Thickness(14, 12, 14, 4) };
    private readonly ScrollViewer _scroller;
    private readonly WpfTextBox _input;
    private readonly WpfButton _sendButton;
    private readonly TextBlock _empty;

    public RemoteChatWindow(RemoteAssist assist)
    {
        _assist = assist;
        Title = L10n.F("assist.chat_title", assist.Alias);
        Width = 380;
        Height = 480;
        MinWidth = 280;
        MinHeight = 240;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        SetResourceReference(BackgroundProperty, "AppWindowBg");

        _empty = new TextBlock
        {
            Text = L10n.T("assist.chat_empty"),
            FontSize = 12.5,
            TextWrapping = TextWrapping.Wrap,
            TextAlignment = TextAlignment.Center,
            Margin = new Thickness(0, 24, 0, 0)
        };
        _empty.SetResourceReference(TextBlock.ForegroundProperty, "TextSecondary");
        _lines.Children.Add(_empty);
        _scroller = new ScrollViewer { VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = _lines };

        _input = CreateInput();
        _sendButton = new WpfButton
        {
            Content = L10n.T("assist.chat_send"),
            Padding = new Thickness(14, 8, 14, 8),
            Margin = new Thickness(8, 0, 0, 0),
            VerticalAlignment = VerticalAlignment.Bottom,
            Style = (Style)System.Windows.Application.Current.FindResource("PrimaryButtonStyle")
        };
        _sendButton.Click += (_, _) => SendInput();

        var bottom = new DockPanel { Margin = new Thickness(14, 8, 14, 14) };
        DockPanel.SetDock(_sendButton, Dock.Right);
        bottom.Children.Add(_sendButton);
        bottom.Children.Add(_input);
        var root = new DockPanel();
        DockPanel.SetDock(bottom, Dock.Bottom);
        root.Children.Add(bottom);
        root.Children.Add(_scroller);
        Content = root;

        foreach (var line in assist.Chat) AddLine(line);
        SyncState();
        assist.ChatAdded += AddLine;
        assist.Changed += SyncState;
        Closed += (_, _) =>
        {
            assist.ChatAdded -= AddLine;
            assist.Changed -= SyncState;
        };
        Activated += (_, _) =>
        {
            _input.Focus();
            assist.MarkChatRead();
        };
        Loaded += (_, _) => _scroller.ScrollToEnd();
    }

    private WpfTextBox CreateInput()
    {
        var input = new WpfTextBox
        {
            MaxLength = AssistRules.MaxChatLength,
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            MinHeight = 36,
            MaxHeight = 110,
            FontSize = 13,
            Style = (Style)System.Windows.Application.Current.FindResource("RoundedTextBoxStyle")
        };
        System.Windows.Automation.AutomationProperties.SetName(input, L10n.T("assist.chat_input"));
        input.PreviewKeyDown += OnInputKeyDown;
        return input;
    }

    /// Enter sends, Shift+Enter starts a new line.
    private void OnInputKeyDown(object sender, WpfKeyEventArgs e)
    {
        if (e.Key != Key.Enter || (Keyboard.Modifiers & ModifierKeys.Shift) != 0) return;
        e.Handled = true;
        SendInput();
    }

    private void SendInput()
    {
        if (_assist.SendChat(_input.Text)) _input.Clear();
        _input.Focus();
    }

    private void SyncState() => _sendButton.IsEnabled = _assist.IsConnected && _assist.CanChat;

    private void AddLine(ChatLine line)
    {
        bool isAtEnd = _scroller.VerticalOffset >= _scroller.ScrollableHeight - 8;
        _lines.Children.Remove(_empty);
        _lines.Children.Add(CreateBubble(line));
        // The memory keeps no more than this either.
        while (_lines.Children.Count > Math.Max(1, _assist.Chat.Count)) _lines.Children.RemoveAt(0);
        if (isAtEnd || line.IsMine) _scroller.ScrollToEnd();
    }

    private static Border CreateBubble(ChatLine line)
    {
        // A text box without a frame, so that an address or a command can be copied.
        var text = new WpfTextBox
        {
            Text = line.Text,
            IsReadOnly = true,
            IsTabStop = false,
            TextWrapping = TextWrapping.Wrap,
            BorderThickness = new Thickness(0),
            Background = System.Windows.Media.Brushes.Transparent,
            FontSize = 13
        };
        text.SetResourceReference(WpfControl.ForegroundProperty, "TextPrimary");
        var bubble = new Border
        {
            Child = text,
            MaxWidth = 420,
            Padding = new Thickness(8, 6, 8, 6),
            CornerRadius = new CornerRadius(10),
            BorderThickness = new Thickness(1),
            Margin = line.IsMine ? new Thickness(40, 0, 0, 8) : new Thickness(0, 0, 40, 8),
            HorizontalAlignment = line.IsMine ? WpfHorizontal.Right : WpfHorizontal.Left
        };
        bubble.SetResourceReference(Border.BackgroundProperty, line.IsMine ? "AccentSoftBg" : "CardBg");
        bubble.SetResourceReference(Border.BorderBrushProperty, line.IsMine ? "AccentSoftBorder" : "CardBorder");
        return bubble;
    }
}
