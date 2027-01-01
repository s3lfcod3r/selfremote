using System.Windows;
using System.Windows.Controls;
using WpfContextMenu = System.Windows.Controls.ContextMenu;
using WpfMenuItem = System.Windows.Controls.MenuItem;

namespace SelfRemote.Client;

using SelfRemote.Shared;

/// The rare tools, the same in the picture and on the start page.
public static class AssistMenu
{
    public static void AddComputerItems(WpfContextMenu menu, RemoteAssist assist, Window owner)
    {
        if (assist.CanInfo)
            Add(menu, L10n.T("assist.info"), () => assist.Ask(AssistWhat.Info));
        if (assist.IsElevated)
            Add(menu, L10n.T("assist.elevated_on"), () => { }, isChecked: true).IsEnabled = false;
        else if (assist.CanElevate)
            Add(menu, L10n.T("assist.elevate"), () => assist.Ask(AssistWhat.Elevate));
        if (assist.CanRestart)
            Add(menu, L10n.T("assist.restart"), () => ConfirmRestart(assist, owner));
    }

    public static bool HasComputerItems(RemoteAssist assist)
        => assist.CanInfo || assist.CanElevate || assist.IsElevated || assist.CanRestart;

    /// The text is never read as markup, and an underscore in a name stays an underscore.
    public static WpfMenuItem Add(WpfContextMenu menu, string text, Action action, bool isChecked = false)
    {
        var item = new WpfMenuItem { Header = new TextBlock { Text = text } };
        if (isChecked) item.Icon = new TextBlock { Text = "✓" };
        System.Windows.Automation.AutomationProperties.SetName(item, text);
        item.Click += (_, _) => action();
        menu.Items.Add(item);
        return item;
    }

    private static void ConfirmRestart(RemoteAssist assist, Window owner)
    {
        var answer = System.Windows.MessageBox.Show(owner, L10n.F("assist.restart_confirm", assist.Alias), "SelfRemote",
            MessageBoxButton.YesNo, MessageBoxImage.Question, MessageBoxResult.No);
        if (answer == MessageBoxResult.Yes) assist.Ask(AssistWhat.Restart);
    }
}
