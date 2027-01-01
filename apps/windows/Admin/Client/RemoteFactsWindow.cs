using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using WpfButton = System.Windows.Controls.Button;

namespace SelfRemote.Client;

using SelfRemote.Shared;

/// What the other computer told about itself, after the person allowed it.
public sealed class RemoteFactsWindow : Window
{
    private readonly Grid _rows = new();

    public RemoteFactsWindow()
    {
        Width = 440;
        SizeToContent = SizeToContent.Height;
        MaxHeight = 640;
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        SetResourceReference(BackgroundProperty, "AppWindowBg");

        _rows.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(130) });
        _rows.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        var close = new WpfButton
        {
            Content = L10n.T("btn.close"),
            Padding = new Thickness(16, 7, 16, 7),
            Margin = new Thickness(0, 16, 0, 0),
            HorizontalAlignment = System.Windows.HorizontalAlignment.Right,
            IsCancel = true,
            IsDefault = true,
            Style = (Style)System.Windows.Application.Current.FindResource("SecondaryButtonStyle")
        };
        close.Click += (_, _) => Close();
        var column = new StackPanel { Margin = new Thickness(20) };
        column.Children.Add(_rows);
        column.Children.Add(close);
        Content = new ScrollViewer { VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = column };
    }

    public void ShowFacts(string alias, AssistFacts facts)
    {
        Title = L10n.F("assist.info_title", alias);
        _rows.Children.Clear();
        _rows.RowDefinitions.Clear();
        AddRow("assist.info_system", facts.System);
        AddRow("assist.info_name", facts.Computer);
        AddRow("assist.info_processor", facts.Processor);
        if (facts.MemoryBytes > 0) AddRow("assist.info_memory", FreeOf(facts.MemoryFreeBytes, facts.MemoryBytes));
        if (facts.Disks is { Count: > 0 } disks)
            AddRow("assist.info_disks", string.Join("\n", disks.Select(d => $"{d.Name}  {FreeOf(d.FreeBytes, d.TotalBytes)}")));
        if (facts.RunningSeconds > 0) AddRow("assist.info_running", Running(facts.RunningSeconds));
    }

    private void AddRow(string labelKey, string? value)
    {
        if (string.IsNullOrWhiteSpace(value)) return;
        int row = _rows.RowDefinitions.Count;
        _rows.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        AddText(L10n.T(labelKey), "TextSecondary", row, 0);
        AddText(value, "TextPrimary", row, 1);
    }

    private void AddText(string text, string brush, int row, int column)
    {
        var block = new TextBlock { Text = text, FontSize = 13, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 5, 10, 5) };
        block.SetResourceReference(TextBlock.ForegroundProperty, brush);
        Grid.SetRow(block, row);
        Grid.SetColumn(block, column);
        _rows.Children.Add(block);
    }

    private static string FreeOf(ulong free, ulong total)
        => L10n.F("assist.info_free", AssistRules.Size(free, CultureInfo.CurrentCulture), AssistRules.Size(total, CultureInfo.CurrentCulture));

    private static string Running(ulong seconds)
    {
        var (days, hours, minutes) = AssistRules.Uptime(seconds);
        if (days == 0) return L10n.F("assist.running_hours", hours, minutes);
        return L10n.F(days == 1 ? "assist.running_day" : "assist.running_days", days, hours);
    }
}
