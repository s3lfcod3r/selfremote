using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using WpfButton = System.Windows.Controls.Button;
using WpfContextMenu = System.Windows.Controls.ContextMenu;
using WpfPlacementMode = System.Windows.Controls.Primitives.PlacementMode;
using WpfSeparator = System.Windows.Controls.Separator;

namespace SelfRemote.Client;

using SelfRemote.Host;
using SelfRemote.Shared;

/// Screens, chat and the rare tools in the bar above the picture. Drawing is in ProxyWindow.Draw.cs.
public partial class ProxyWindow
{
    private const double PillBaseMinWidth = 396;
    private const double PillBaseMaxWidth = 540;
    private static readonly SolidColorBrush ActiveText = Frozen(85, 211, 180);
    private static readonly SolidColorBrush NormalText = Frozen(226, 232, 240);

    private sealed class AssistButtons
    {
        public required StackPanel Panel { get; init; }
        public required WpfButton Screen { get; init; }
        public required WpfButton Draw { get; init; }
        public required WpfButton Chat { get; init; }
        public required WpfButton More { get; init; }
        /// No room: everything is behind "More".
        public bool IsCompact { get; set; }
    }

    private RemoteAssist? _assist;
    private Action? _onCancelReturn;
    private AssistButtons? _pillAssist;
    private AssistButtons? _detachedAssist;
    private bool _isSavingScreenshot;

    private bool IsFullDesktop => _currentWindowId == MultiWindowCaptureManager.FullDesktopWindowId;
    private bool CanSwitchScreen => IsFullDesktop && _assist is { Screens.Count: > 1 };
    private bool CanDrawHere => IsFullDesktop && _assist is { CanDraw: true };
    private bool HasChat => _assist is { } assist && (assist.CanChat || assist.Chat.Count > 0);

    public void AttachAssist(RemoteAssist assist, Action onCancelReturn)
    {
        _assist = assist;
        _onCancelReturn = onCancelReturn;
        _pillAssist = CreateAssistButtons();
        AssistHost.Children.Add(_pillAssist.Panel);
        SetupDrawing();
        assist.Changed += SyncAssist;
        SizeChanged += (_, _) => SyncAssist();
        Closed += (_, _) =>
        {
            assist.Changed -= SyncAssist;
            StopDrawing();
        };
        SyncAssist();
    }

    public void ShowReturnCancel(bool visible) => ReturnCancelBtn.Visibility = visible ? Visibility.Visible : Visibility.Collapsed;

    private void ReturnCancelBtn_Click(object sender, RoutedEventArgs e) => _onCancelReturn?.Invoke();

    private AssistButtons CreateAssistButtons()
    {
        WpfButton Create(RoutedEventHandler onClick)
        {
            var button = new WpfButton
            {
                Padding = new Thickness(7, 3, 7, 3),
                Margin = new Thickness(0, 0, 4, 0),
                FontSize = 11,
                Visibility = Visibility.Collapsed,
                Style = (Style)FindResource("DarkCapsuleButtonStyle")
            };
            button.Click += onClick;
            return button;
        }

        var buttons = new AssistButtons
        {
            Panel = new StackPanel { Orientation = System.Windows.Controls.Orientation.Horizontal },
            Screen = Create((s, _) => OpenAssistMenu(s, AddScreenItems)),
            Draw = Create((_, _) => ToggleDrawing()),
            Chat = Create((_, _) => _assist?.ShowChat(this)),
            More = Create(OnMoreClick)
        };
        foreach (var button in new[] { buttons.Screen, buttons.Draw, buttons.Chat, buttons.More })
            buttons.Panel.Children.Add(button);
        return buttons;
    }

    /// Brings the bar, the notice and drawing in line with what the other side offers.
    private void SyncAssist()
    {
        if (_assist == null) return;
        if (_isDrawing && !CanDrawHere) StopDrawing();
        if (_pillAssist != null) SyncPill(_pillAssist);
        if (_detachedAssist != null)
        {
            ApplyAssist(_detachedAssist);
            RepositionDetachedBar();
        }
        string? notice = _assist.Notice ?? (_isDrawing ? L10n.T("assist.draw_hint") : null);
        AssistNoticeText.Text = notice ?? "";
        AssistNotice.Visibility = notice != null && !IsFloatingPopover ? Visibility.Visible : Visibility.Collapsed;
    }

    private void SyncPill(AssistButtons pill)
    {
        pill.IsCompact = false;
        ApplyAssist(pill);
        double room = (ActualWidth > 10 ? ActualWidth : Width) - PillBaseMinWidth - 16;
        if (WidthOf(pill) > room)
        {
            pill.IsCompact = true;
            ApplyAssist(pill);
        }
        HoverTitlebarPill.MaxWidth = PillBaseMaxWidth + WidthOf(pill);
    }

    private static double WidthOf(AssistButtons? buttons)
    {
        if (buttons == null) return 0;
        buttons.Panel.Measure(new System.Windows.Size(double.PositiveInfinity, double.PositiveInfinity));
        return buttons.Panel.DesiredSize.Width;
    }

    private void ApplyAssist(AssistButtons buttons)
    {
        bool roomy = !buttons.IsCompact;
        bool isUnread = _assist is { Unread: > 0 };
        static Visibility Show(bool visible) => visible ? Visibility.Visible : Visibility.Collapsed;

        buttons.Screen.Visibility = Show(roomy && CanSwitchScreen);
        buttons.Screen.Content = $"{ScreenLabel()} ▾";
        buttons.Screen.ToolTip = L10n.T("assist.screen_tip");

        buttons.Draw.Visibility = Show(roomy && CanDrawHere);
        buttons.Draw.Content = L10n.T("assist.draw");
        buttons.Draw.ToolTip = L10n.T("assist.draw_tip");
        buttons.Draw.Foreground = _isDrawing ? ActiveText : NormalText;

        buttons.Chat.Visibility = Show(roomy && HasChat);
        buttons.Chat.Content = L10n.T("assist.chat") + (isUnread ? " ●" : "");
        buttons.Chat.ToolTip = L10n.T(isUnread ? "assist.chat_new" : "assist.chat_tip");
        buttons.Chat.Foreground = isUnread ? ActiveText : NormalText;

        bool dotOnMore = !roomy && isUnread;
        buttons.More.Visibility = Show(!IsFloatingPopover);
        buttons.More.Content = L10n.T("assist.more") + (dotOnMore ? " ●" : " ▾");
        buttons.More.Foreground = dotOnMore || (!roomy && _isDrawing) ? ActiveText : NormalText;
    }

    private string ScreenLabel()
    {
        int index = _assist?.Screens.ToList().FindIndex(s => s.Id == _assist.Screen) ?? -1;
        return index < 0 ? L10n.T("assist.screen") : $"{L10n.T("assist.screen")} {index + 1}";
    }

    private void OnMoreClick(object sender, RoutedEventArgs e)
    {
        bool isCompact = ReferenceEquals(sender, _pillAssist?.More) && _pillAssist.IsCompact;
        OpenAssistMenu(sender, menu => AddMoreItems(menu, isCompact));
    }

    private void OpenAssistMenu(object sender, Action<WpfContextMenu> fill)
    {
        if (_assist == null || sender is not UIElement anchor) return;
        var menu = new WpfContextMenu { PlacementTarget = anchor, Placement = WpfPlacementMode.Bottom, StaysOpen = false };
        fill(menu);
        OpenPillContextMenu(menu);
    }

    private void AddScreenItems(WpfContextMenu menu)
    {
        if (_assist is not { } assist) return;
        int number = 0;
        foreach (var screen in assist.Screens)
        {
            number++;
            string name = screen.Name.Trim();
            string text = $"{number}  {(name.Length > 0 ? name : L10n.T("assist.screen"))}  ({screen.Width} × {screen.Height})";
            if (screen.IsMain) text += $"  {L10n.T("assist.screen_main")}";
            uint id = screen.Id;
            AssistMenu.Add(menu, text, () => assist.ShowScreen(id), isChecked: id == assist.Screen);
        }
    }

    private void AddMoreItems(WpfContextMenu menu, bool isCompact)
    {
        if (_assist is not { } assist) return;
        if (isCompact)
        {
            if (CanSwitchScreen)
            {
                AddScreenItems(menu);
                menu.Items.Add(new WpfSeparator());
            }
            if (CanDrawHere) AssistMenu.Add(menu, L10n.T("assist.draw"), ToggleDrawing, _isDrawing);
            if (HasChat) AssistMenu.Add(menu, L10n.T("assist.chat") + (assist.Unread > 0 ? " ●" : ""), () => assist.ShowChat(this));
        }
        AssistMenu.Add(menu, L10n.T("assist.shot"), () => _ = SaveScreenshotAsync()).IsEnabled = Renderer.CurrentBitmap != null;
        if (AssistMenu.HasComputerItems(assist))
        {
            menu.Items.Add(new WpfSeparator());
            AssistMenu.AddComputerItems(menu, assist, this);
        }
    }

    private async Task SaveScreenshotAsync()
    {
        if (_isSavingScreenshot || Renderer.CurrentBitmap is not { } picture) return;
        _isSavingScreenshot = true;
        try
        {
            string? text = await ScreenshotSaver.SaveAsync(picture, this);
            if (text != null) _assist?.Notify(text);
        }
        catch (Exception ex)
        {
            SelfRemoteLogger.Shared.Warn("CLIENT", $"screenshot failed: {ex.GetType().Name}");
            _assist?.Notify(L10n.T("assist.shot_failed"));
        }
        finally
        {
            _isSavingScreenshot = false;
        }
    }

    private static SolidColorBrush Frozen(byte r, byte g, byte b)
    {
        var brush = new SolidColorBrush(System.Windows.Media.Color.FromRgb(r, g, b));
        brush.Freeze();
        return brush;
    }
}
