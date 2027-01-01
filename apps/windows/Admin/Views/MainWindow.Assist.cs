using System.Windows;
using System.Windows.Controls;
using SelfRemote.Client;
using SelfRemote.Shared;
using Button = System.Windows.Controls.Button;
using WpfContextMenu = System.Windows.Controls.ContextMenu;

namespace SelfRemote.Views;

/// Chat and the rare tools on the card of a running connection, and waking an own computer.
public partial class MainWindow
{
    /// A woken computer needs a while, so its state is looked up again at these times.
    private static readonly int[] WakeProbeSeconds = { 20, 20, 20, 30 };

    private sealed record AssistCardRefs(Button Chat, Button More, TextBlock Notice);

    private AssistCardRefs CreateAssistCardRefs(RemotePeerSession sess)
    {
        Button Create() => new()
        {
            Padding = new Thickness(12, 6, 12, 6),
            FontSize = 12,
            Margin = new Thickness(0, 0, 8, 8),
            Style = (Style)FindResource("SecondaryButtonStyle")
        };

        var notice = new TextBlock
        {
            FontSize = 12.5,
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(0, 6, 0, 0)
        };
        notice.SetResourceReference(TextBlock.ForegroundProperty, "AccentText");
        var refs = new AssistCardRefs(Create(), Create(), notice);
        refs.Chat.Click += (_, _) => sess.Assist.ShowChat();
        refs.More.Click += (_, _) =>
        {
            var menu = new WpfContextMenu { PlacementTarget = refs.More, Placement = System.Windows.Controls.Primitives.PlacementMode.Bottom };
            AssistMenu.AddComputerItems(menu, sess.Assist, this);
            menu.IsOpen = menu.Items.Count > 0;
        };
        return refs;
    }

    private static void UpdateAssistCard(AssistCardRefs refs, RemoteAssist assist)
    {
        static Visibility Show(bool visible) => visible ? Visibility.Visible : Visibility.Collapsed;

        refs.Chat.Content = L10n.T("assist.chat") + (assist.Unread > 0 ? " ●" : "");
        refs.Chat.ToolTip = L10n.T(assist.Unread > 0 ? "assist.chat_new" : "assist.chat_tip");
        refs.Chat.Visibility = Show(assist.CanChat || assist.Chat.Count > 0);
        refs.More.Content = L10n.T("assist.more") + " ▾";
        refs.More.Visibility = Show(AssistMenu.HasComputerItems(assist));
        refs.Notice.Text = assist.Notice ?? "";
        refs.Notice.Visibility = Show(assist.Notice != null);
    }

    private bool CanWake(ManagedRemoteDevice device)
        => device.WakeMacs.Count > 0
           && !_state.DeviceBook.GetPresence(device.Id).IsOnline()
           && _state.GetSession(device.Id) is not ({ IsConnected: true } or { IsConnecting: true });

    private Button CreateWakeButton(ManagedRemoteDevice device, Thickness padding, Thickness margin)
    {
        var button = new Button
        {
            Content = L10n.T("assist.wake"),
            ToolTip = L10n.T("assist.wake_tip"),
            Padding = padding,
            Margin = margin,
            Style = (Style)FindResource("SecondaryButtonStyle")
        };
        button.Click += async (_, _) =>
        {
            button.IsEnabled = false;
            try { await WakeAsync(device); }
            finally { button.IsEnabled = true; }
        };
        return button;
    }

    private async Task WakeAsync(ManagedRemoteDevice device)
    {
        var macs = AssistRules.WakeMacs(device.WakeMacs);
        // Every card is called, not just the first that works.
        bool isSent = await Task.Run(() => macs.Count(SelfRemoteBridge.Wake) > 0);
        System.Windows.MessageBox.Show(this, L10n.T(isSent ? "assist.wake_sent" : "assist.wake_failed"), "SelfRemote",
            MessageBoxButton.OK, isSent ? MessageBoxImage.Information : MessageBoxImage.Warning);
        if (isSent) _ = LookForWokenAsync(device.Id);
    }

    private async Task LookForWokenAsync(string deviceId)
    {
        foreach (int seconds in WakeProbeSeconds)
        {
            await Task.Delay(TimeSpan.FromSeconds(seconds));
            if (_state.DeviceBook.GetPresence(deviceId).IsOnline()) return;
            _state.ProbeAllSavedDevicesNow();
        }
    }
}
