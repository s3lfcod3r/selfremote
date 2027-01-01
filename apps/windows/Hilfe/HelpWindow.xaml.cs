using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Input;
using System.Windows.Interop;
using SelfRemote.Shared;

namespace SelfRemote.Hilfe;

internal enum HelpView { Connecting, Ready, Asking, Running, Ended, Declined, Offline, Refused }

/// Everything the window shows.
internal sealed record HelpScreen(
    HelpView View,
    string Number = "",
    bool Control = false,
    bool FilesOpen = false,
    bool TerminalOpen = false,
    TimeSpan Elapsed = default,
    bool Interrupted = false,
    VoiceState Voice = VoiceState.Quiet,
    bool FilesAllowed = false,
    bool TerminalAllowed = false,
    HelpTool Question = HelpTool.None,
    bool InfoAllowed = false,
    RightsState Rights = RightsState.Off,
    bool HasUnread = false,
    bool IsBack = false);

public partial class HelpWindow : Window
{
    private const int DwmCornerPreference = 33;
    private const int DwmCornerRound = 2;
    private const double ScreenEdgeGap = 24;
    private const double FullWidth = 432;
    private const double SmallWidth = 200;
    private const string CoffeePage = "https://ko-fi.com/s3lfcod3r";
    private const string NoDigits = "–––";

    private HelpScreen? _shown;
    private bool _isSmall;

    internal event Action<bool, bool>? Answered;
    internal event Action<bool>? ControlChanged;
    internal event Action<bool>? MicrophoneChanged;
    internal event Action<HelpTool, bool>? ToolAnswered;
    private bool _showing;
    internal event Action? EndRequested;
    internal event Action? ChatRequested;
    internal event Action? RestartRequested;

    /// `server` is shown when the program does not belong to a fixed one.
    public HelpWindow(string server = "")
    {
        InitializeComponent();
        ServerName.Text = server;
        Show(ServerPanel, server.Length > 0);
        SourceInitialized += (_, _) =>
        {
            int round = DwmCornerRound;
            Win32Interop.DwmSetWindowAttribute(new WindowInteropHelper(this).Handle, DwmCornerPreference, ref round, sizeof(int));
        };
    }

    internal void Render(HelpScreen screen)
    {
        if (screen == _shown) return;
        var before = _shown?.View;
        bool isNewQuestion = screen.Question != HelpTool.None && screen.Question != _shown?.Question;
        if (isNewQuestion) Fold(false);
        _shown = screen;

        bool live = screen.View == HelpView.Running;
        if (before != screen.View) SetSmall(false);
        Show(LivePanel, live && !_isSmall);
        Show(SmallPanel, live && _isSmall);
        Show(MainPanel, !live);
        Show(ReadyPanel, screen.View is HelpView.Ready or HelpView.Connecting);
        Show(AskPanel, screen.View == HelpView.Asking);
        Show(MessagePanel, screen.View is HelpView.Ended or HelpView.Declined or HelpView.Offline or HelpView.Refused);
        Show(LogPanel, screen.View != HelpView.Asking);
        if (before != screen.View) LogText.Text = LiveLogText.Text = "";
        Frame.SetResourceReference(BorderBrushProperty, live ? "AccentBrush" : "ControlBorder");

        if (live) KeepCorner(() => RenderLive(screen));
        else if (ReadyPanel.Visibility == Visibility.Visible) RenderNumber(screen);
        else if (MessagePanel.Visibility == Visibility.Visible) RenderMessage(screen.View);

        if (before != screen.View) EnterView(screen.View, before);
        if (isNewQuestion) CallAttention();
    }

    private static void Show(UIElement element, bool visible)
        => element.Visibility = visible ? Visibility.Visible : Visibility.Collapsed;

    private void RenderNumber(HelpScreen screen)
    {
        bool ready = screen.View == HelpView.Ready && screen.Number.Length == 9;
        Digits1.Text = ready ? screen.Number[..3] : NoDigits;
        Digits2.Text = ready ? screen.Number[3..6] : NoDigits;
        Digits3.Text = ready ? screen.Number[6..] : NoDigits;
        AutomationProperties.SetName(NumberGrid, ready ? $"{Texts.YourNumber}: {string.Join(' ', screen.Number.ToCharArray())}" : Texts.FetchingNumber);
        CopyButton.IsEnabled = ready;
        CopyButton.Opacity = ready ? 1 : 0.45;
        CopyLabel.Text = Texts.CopyNumber;
        Dot.SetResourceReference(System.Windows.Shapes.Shape.FillProperty, ready ? "OnlineGreen" : "NeutralDot");
        ReadyText.Text = !ready ? Texts.FetchingNumber : screen.IsBack ? Texts.Back : Texts.Ready;
    }

    private void RenderMessage(HelpView view)
    {
        (MessageTitle.Text, MessageText.Text, MessageButton.Content) = view switch
        {
            HelpView.Ended => (Texts.Ended, Texts.EndedText, Texts.NewNumber),
            HelpView.Declined => (Texts.Declined, Texts.EndedText, Texts.NewNumber),
            HelpView.Refused => (Texts.Refused, Texts.RefusedText, Texts.TryAgain),
            _ => (Texts.Offline, Texts.OfflineText, Texts.TryAgain)
        };
        Show(CoffeePanel, view == HelpView.Ended);
        bool retry = view is HelpView.Offline or HelpView.Refused;
        MessageButton.Style = (Style)FindResource(retry ? "PlainButton" : "MainButton");
    }

    private void RenderLive(HelpScreen screen)
    {
        ElapsedText.Text = $"{(int)screen.Elapsed.TotalMinutes:00}:{screen.Elapsed.Seconds:00}";
        SmallElapsed.Text = ElapsedText.Text;
        LiveTitle.Text = screen.Interrupted ? Texts.Interrupted : Texts.Running;
        SmallPanel.ToolTip = LiveTitle.Text;
        Show(InterruptedText, screen.Interrupted);
        ElapsedText.Opacity = SmallElapsed.Opacity = screen.Interrupted ? 0.45 : 1;
        Show(SmallFiles, screen.FilesAllowed);
        Show(SmallTerminal, screen.TerminalAllowed);
        _showing = true;
        ControlSwitch.IsChecked = screen.Control;
        MicSwitch.IsChecked = screen.Voice == VoiceState.On;
        _showing = false;
        VoiceText.Text = screen.Voice switch
        {
            VoiceState.On => Texts.MicrophoneOn,
            VoiceState.Missing => Texts.MicrophoneMissing,
            VoiceState.SpokenTo => Texts.SomebodyTalks,
            _ => ""
        };
        Show(VoiceText, VoiceText.Text.Length > 0);
        Show(SmallMic, screen.Voice == VoiceState.On);
        Show(FilesRow, screen.FilesAllowed);
        Show(TerminalRow, screen.TerminalAllowed);
        FilesText.Text = screen.FilesOpen ? Texts.FilesOpen : Texts.FilesAllowed;
        TerminalText.Text = screen.TerminalOpen ? Texts.TerminalOpen : Texts.TerminalAllowed;
        Show(RightsRow, screen.Rights != RightsState.Off);
        Show(RightsButton, screen.Rights == RightsState.On);
        Show(SmallRights, screen.Rights == RightsState.On);
        RightsText.Text = screen.Rights == RightsState.On ? Texts.RightsAllowed : Texts.RightsAsking;
        Show(ChatDot, screen.HasUnread);
        Show(SmallChat, screen.HasUnread);
        ChatLabel.Text = screen.HasUnread ? Texts.NewMessage : Texts.Messages;
        RenderQuestion(screen.Question);
    }

    private void RenderQuestion(HelpTool question)
    {
        Show(QuestionPanel, question != HelpTool.None);
        Show(SwitchPanel, question == HelpTool.None);
        (QuestionTitle.Text, QuestionText.Text) = question switch
        {
            HelpTool.Files => (Texts.AskFiles, Texts.AskFilesText),
            HelpTool.Terminal => (Texts.AskTerminal, Texts.AskTerminalText),
            HelpTool.Info => (Texts.AskInfo, Texts.AskInfoText),
            HelpTool.Restart => (Texts.AskRestart, Texts.AskRestartText),
            HelpTool.Elevate => (Texts.AskRights, Texts.AskRightsText),
            _ => ("", "")
        };
    }

    /// Moves the window where the person expects it: in front for a question, into the corner during a session.
    private void EnterView(HelpView view, HelpView? before)
    {
        Topmost = view is HelpView.Asking or HelpView.Running;
        UpdateLayout();
        if (view == HelpView.Running)
        {
            var area = SystemParameters.WorkArea;
            Left = area.Right - ActualWidth - ScreenEdgeGap;
            Top = area.Bottom - ActualHeight - ScreenEdgeGap;
        }
        else if (before == HelpView.Running)
        {
            Center();
        }
        if (view == HelpView.Asking)
        {
            ControlChoice.IsChecked = true;
            CallAttention();
        }
    }

    private void Center()
    {
        var area = SystemParameters.WorkArea;
        Left = area.Left + (area.Width - ActualWidth) / 2;
        Top = area.Top + (area.Height - ActualHeight) / 2;
    }

    private void CallAttention()
    {
        if (WindowState == WindowState.Minimized) WindowState = WindowState.Normal;
        Activate();
        // No button has the focus: someone who is typing must not allow access by pressing Enter.
        Keyboard.ClearFocus();
        FlashWindow(new WindowInteropHelper(this).Handle, true);
        System.Media.SystemSounds.Asterisk.Play();
    }

    private void OnDrag(object sender, MouseButtonEventArgs e)
    {
        if (e.ButtonState != MouseButtonState.Pressed) return;
        DragMove();
        KeepOnScreen();
    }

    private void SetSmall(bool small)
    {
        _isSmall = small;
        Width = small ? SmallWidth : FullWidth;
    }

    /// Folds or unfolds the session bar. The corner nearest to the edge of the screen stays where it is.
    internal void Fold(bool small)
    {
        if (_shown?.View != HelpView.Running || small == _isSmall) return;
        KeepCorner(() =>
        {
            SetSmall(small);
            Show(LivePanel, !small);
            Show(SmallPanel, small);
        });
    }

    private void KeepCorner(Action change)
    {
        var area = SystemParameters.WorkArea;
        double height = ActualHeight, width = ActualWidth;
        double right = Left + ActualWidth, bottom = Top + ActualHeight;
        bool keepRight = Left + ActualWidth / 2 > area.Left + area.Width / 2;
        bool keepBottom = Top + ActualHeight / 2 > area.Top + area.Height / 2;
        change();
        UpdateLayout();
        if (ActualHeight == height && ActualWidth == width) return;
        if (keepRight) Left = right - ActualWidth;
        if (keepBottom) Top = bottom - ActualHeight;
        KeepOnScreen();
    }

    /// All screens together: the bar may be on the second one.
    private void KeepOnScreen()
    {
        double left = SystemParameters.VirtualScreenLeft, top = SystemParameters.VirtualScreenTop;
        Left = Math.Max(left, Math.Min(Left, left + SystemParameters.VirtualScreenWidth - ActualWidth));
        Top = Math.Max(top, Math.Min(Top, top + SystemParameters.VirtualScreenHeight - ActualHeight));
    }

    private void OnFold(object sender, RoutedEventArgs e) => Fold(true);
    private void OnUnfold(object sender, RoutedEventArgs e) => Fold(false);

    private void OnMinimize(object sender, RoutedEventArgs e) => WindowState = WindowState.Minimized;
    private void OnClose(object sender, RoutedEventArgs e) => Close();
    private void OnAllow(object sender, RoutedEventArgs e) => Answered?.Invoke(true, ControlChoice.IsChecked == true);
    private void OnToolAllow(object sender, RoutedEventArgs e) => AnswerTool(true);
    private void OnToolDecline(object sender, RoutedEventArgs e) => AnswerTool(false);
    private void OnFilesOff(object sender, RoutedEventArgs e) => ToolAnswered?.Invoke(HelpTool.Files, false);
    private void OnRightsOff(object sender, RoutedEventArgs e) => ToolAnswered?.Invoke(HelpTool.Elevate, false);
    private void OnChat(object sender, RoutedEventArgs e) => ChatRequested?.Invoke();
    private void OnTerminalOff(object sender, RoutedEventArgs e) => ToolAnswered?.Invoke(HelpTool.Terminal, false);

    private void AnswerTool(bool allowed)
    {
        if (_shown is { Question: not HelpTool.None and var tool }) ToolAnswered?.Invoke(tool, allowed);
    }

    private void OnDecline(object sender, RoutedEventArgs e) => Answered?.Invoke(false, false);
    private void OnEnd(object sender, RoutedEventArgs e) => EndRequested?.Invoke();
    private void OnCoffee(object sender, RoutedEventArgs e)
    {
        try
        {
            Process.Start(new ProcessStartInfo(CoffeePage) { UseShellExecute = true })?.Dispose();
        }
        catch (Win32Exception ex)
        {
            SelfRemoteLogger.Shared.Warn("COFFEE", ex.Message);
        }
    }

    private void OnSaveLog(object sender, RoutedEventArgs e)
        => KeepCorner(() => LogText.Text = LiveLogText.Text = "\n" + (LogFile.Save() is { } name ? Texts.LogSaved(name) : Texts.LogFailed));

    private void OnRestart(object sender, RoutedEventArgs e) => RestartRequested?.Invoke();
    // Not Click: screen readers switch without one.
    private void OnControlSwitch(object sender, RoutedEventArgs e)
    {
        if (!_showing) ControlChanged?.Invoke(ControlSwitch.IsChecked == true);
    }

    private void OnMicSwitch(object sender, RoutedEventArgs e)
    {
        if (!_showing) MicrophoneChanged?.Invoke(MicSwitch.IsChecked == true);
    }

    private void OnCopy(object sender, RoutedEventArgs e)
    {
        if (_shown is not { View: HelpView.Ready } screen) return;
        try
        {
            System.Windows.Clipboard.SetDataObject($"{screen.Number[..3]} {screen.Number[3..6]} {screen.Number[6..]}", copy: true);
            CopyLabel.Text = Texts.Copied;
        }
        catch (COMException ex)
        {
            // Another program holds the clipboard; the number stays readable.
            SelfRemoteLogger.Shared.Warn("COPY", ex.Message);
        }
    }

    [DllImport("user32.dll")]
    private static extern bool FlashWindow(IntPtr window, bool invert);
}
