using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using SelfRemote.Client;
using SelfRemote.Shared;
using Button = System.Windows.Controls.Button;
using Orientation = System.Windows.Controls.Orientation;

namespace SelfRemote.Views;

/// Navigation, the flat lists of the start page, and the history page.
public partial class MainWindow
{
    private const int HomeDeviceLimit = 5;
    private const int HomeHistoryLimit = 3;
    private const string ActiveTag = "active";

    private string? _lastHomeDevicesSignature;
    private string? _lastHistorySignature;

    private void NavHistoryBtn_Click(object sender, RoutedEventArgs e) => _state.SelectedTab = SidebarTab.History;
    private void NavGeneralBtn_Click(object sender, RoutedEventArgs e) => _state.SelectedTab = SidebarTab.GeneralSettings;
    private void NavShareBtn_Click(object sender, RoutedEventArgs e) => _state.SelectedTab = SidebarTab.Share;

    private bool _hasCopiedPermitId;

    private void CopyPermitIdBtn_Click(object sender, RoutedEventArgs e)
    {
        if (_state.PermitId is not { } id) return;
        _state.CopyTextWithoutSyncEcho(id, L10n.T("key.copied"));
        _hasCopiedPermitId = true;
        CopyPermitIdBtn.Content = L10n.T("key.copied");
    }

    private void SetupKeyBtn_Click(object sender, RoutedEventArgs e)
    {
        if (sender == SetupKeyLinkBtn && _state.PermitId != null)
        {
            // The id has to be copied first, and it is shown there.
            _state.SelectedTab = SidebarTab.GeneralSettings;
            return;
        }
        var picker = new Microsoft.Win32.OpenFileDialog
        {
            Title = L10n.T("key.pick_title"),
            Filter = $"{L10n.T("key.pick_filter")} (*.key)|*.key|*.*|*.*"
        };
        if (picker.ShowDialog(this) != true) return;

        string? error = _state.SetupAdminKey(picker.FileName);
        System.Windows.MessageBox.Show(this, error ?? L10n.T("key.done"), "SelfRemote", MessageBoxButton.OK,
            error == null ? MessageBoxImage.Information : MessageBoxImage.Warning);
    }

    private void SyncNavigation()
    {
        var tab = _state.SelectedTab;
        void Mark(Button button, bool active) => button.Tag = active ? ActiveTag : null;

        Mark(NavRemoteBtn, tab == SidebarTab.RemoteHome);
        Mark(NavDevicesBtn, tab == SidebarTab.DeviceList);
        Mark(NavHistoryBtn, tab == SidebarTab.History);
        Mark(NavSettingsBtn, tab.IsSettingsPage());
        Mark(NavGeneralBtn, tab == SidebarTab.GeneralSettings);
        Mark(NavShareBtn, tab == SidebarTab.Share);
        Mark(NavSecurityBtn, tab == SidebarTab.SecurityPermissions);
        Mark(NavNetworkBtn, tab == SidebarTab.NetworkLogs);
        Mark(NavDiagnosticsBtn, tab == SidebarTab.LinkDiagnostics);

        Visibility Show(bool visible) => visible ? Visibility.Visible : Visibility.Collapsed;
        SettingsTabs.Visibility = Show(tab.IsSettingsPage());
        PageHistory.Visibility = Show(tab == SidebarTab.History);
        PageShare.Visibility = Show(tab == SidebarTab.Share);
        ClearHistoryBtn.Visibility = Show(tab == SidebarTab.History && _state.History.Entries.Count > 0);
    }

    private void RebuildHomeDevices()
    {
        var devices = _state.DeviceBook.Devices.Take(HomeDeviceLimit).ToList();
        ManageAllDevicesLinkBtn.Visibility = devices.Count > 0 ? Visibility.Visible : Visibility.Collapsed;

        string signature = DateTime.Today.ToString("d", CultureInfo.InvariantCulture) + string.Concat(devices.Select(d =>
            $"\n{d.Id}\t{d.Alias}\t{d.FormattedTarget}\t{d.LastConnectedMs}\t{_state.DeviceBook.GetPresence(d.Id).IsOnline()}\t{CanWake(d)}"));
        if (signature == _lastHomeDevicesSignature) return;
        _lastHomeDevicesSignature = signature;

        HomeDevicesPanel.Children.Clear();
        if (devices.Count == 0)
        {
            HomeDevicesPanel.Children.Add(CreateListHint(L10n.T("home.no_devices")));
            return;
        }
        foreach (var device in devices)
            HomeDevicesPanel.Children.Add(CreateDeviceRow(device));
    }

    private UIElement CreateDeviceRow(ManagedRemoteDevice device)
    {
        bool online = _state.DeviceBook.GetPresence(device.Id).IsOnline();
        string detail = online
            ? L10n.F("home.dev_online", device.FormattedTarget)
            : device.LastConnectedMs > 0
                ? L10n.F("home.dev_last", FormatMoment(DateTimeOffset.FromUnixTimeMilliseconds((long)device.LastConnectedMs).LocalDateTime))
                : device.FormattedTarget;

        var right = new StackPanel { Orientation = Orientation.Horizontal };
        if (!online)
            right.Children.Add(CreateListNote(L10n.T("home.dev_offline"), new Thickness(0, 0, 14, 0)));
        if (CanWake(device))
            right.Children.Add(CreateWakeButton(device, new Thickness(16, 8, 16, 8), new Thickness(0, 0, 8, 0)));
        right.Children.Add(CreateRowButton(() => _state.ConnectDevice(device, autoOpenDesktop: true)));
        return CreateListRow("IconComputer", device.Alias, detail, right);
    }

    private void RebuildHistory()
    {
        var entries = _state.History.Entries;
        HomeHistorySection.Visibility = entries.Count > 0 ? Visibility.Visible : Visibility.Collapsed;

        string signature = $"{_state.History.Revision}\t{DateTime.Today:d}";
        if (signature == _lastHistorySignature) return;
        _lastHistorySignature = signature;

        HomeHistoryPanel.Children.Clear();
        foreach (var entry in entries.Take(HomeHistoryLimit))
            HomeHistoryPanel.Children.Add(CreateHistoryRow(entry));

        HistoryPanel.Children.Clear();
        foreach (var entry in entries)
            HistoryPanel.Children.Add(CreateHistoryRow(entry));
        if (entries.Count == 0)
            HistoryPanel.Children.Add(CreateListHint(L10n.T("history.empty")));
    }

    private UIElement CreateHistoryRow(SessionHistoryEntry entry)
    {
        string duration = _state.History.IsRunning(entry)
            ? L10n.T("history.running")
            : entry.Seconds is int seconds ? FormatDuration(TimeSpan.FromSeconds(seconds)) : "";
        return CreateListRow("IconHistory", entry.Name, FormatMoment(entry.StartedUtc.ToLocalTime()),
            CreateListNote(duration, new Thickness(0)));
    }

    private void ClearHistoryBtn_Click(object sender, RoutedEventArgs e)
    {
        var answer = System.Windows.MessageBox.Show(this, L10n.T("history.clear_confirm"), "SelfRemote",
            MessageBoxButton.YesNo, MessageBoxImage.Question, MessageBoxResult.No);
        if (answer != MessageBoxResult.Yes) return;
        _state.History.Clear();
        SyncAllFromState();
    }

    private static string FormatMoment(DateTime local)
    {
        string time = local.ToString("HH:mm", CultureInfo.InvariantCulture);
        if (local.Date == DateTime.Today) return L10n.F("history.today", time);
        if (local.Date == DateTime.Today.AddDays(-1)) return L10n.F("history.yesterday", time);
        return $"{local.ToString("d", CultureInfo.CurrentCulture)}, {time}";
    }

    private static string FormatDuration(TimeSpan span)
    {
        if (span.TotalMinutes < 1) return L10n.T("history.short");
        return span.TotalHours < 1
            ? L10n.F("history.minutes", (int)span.TotalMinutes)
            : L10n.F("history.hours", (int)span.TotalHours, span.Minutes);
    }

    private Button CreateRowButton(Action connect)
    {
        var button = new Button
        {
            Content = L10n.T("btn.connect"),
            Padding = new Thickness(16, 8, 16, 8),
            Style = (Style)FindResource("SecondaryButtonStyle")
        };
        button.Click += (_, _) => connect();
        return button;
    }

    private static TextBlock CreateListNote(string text, Thickness margin)
    {
        var note = new TextBlock { Text = text, FontSize = 13, Margin = margin, VerticalAlignment = VerticalAlignment.Center };
        note.SetResourceReference(TextBlock.ForegroundProperty, "TextSecondary");
        return note;
    }

    private static TextBlock CreateListHint(string text) => CreateListNote(text, new Thickness(6, 16, 6, 16));

    /// Flat list row: line icon, name with detail below, one element on the right.
    private Border CreateListRow(string iconKey, string title, string detail, UIElement right)
    {
        var icon = new System.Windows.Shapes.Path { Style = (Style)FindResource("LineIcon"), Data = (Geometry)FindResource(iconKey) };
        icon.SetResourceReference(System.Windows.Shapes.Shape.StrokeProperty, "TextSecondary");
        var iconBox = new Viewbox { Width = 20, Height = 20, Margin = new Thickness(0, 0, 14, 0), Child = icon };

        var name = new TextBlock { Text = title, FontSize = 14.5, TextTrimming = TextTrimming.CharacterEllipsis };
        name.SetResourceReference(TextBlock.ForegroundProperty, "TextPrimary");
        var texts = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 12, 0) };
        texts.Children.Add(name);
        texts.Children.Add(CreateListNote(detail, new Thickness(0, 1, 0, 0)));

        DockPanel.SetDock(right, Dock.Right);
        var line = new DockPanel();
        line.Children.Add(right);
        line.Children.Add(iconBox);
        line.Children.Add(texts);

        var row = new Border { Child = line, MinHeight = 60, Padding = new Thickness(6, 9, 6, 9), BorderThickness = new Thickness(0, 0, 0, 1) };
        row.SetResourceReference(Border.BorderBrushProperty, "DividerBrush");
        return row;
    }
}
