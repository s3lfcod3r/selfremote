using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;

namespace SelfRemote.Hilfe;

/// Written messages of one session. They are only here, in memory, and go with the window.
public partial class ChatWindow : Window
{
    private const int MostLines = 300;
    private const double Gap = 10;

    internal event Func<string, bool>? Sending;

    /// Closed by the person once: then new messages only light up the button.
    internal bool HasBeenOpen { get; set; }

    public ChatWindow() => InitializeComponent();

    /// Next to the session bar, where there is more room.
    internal void PlaceBeside(Window bar)
    {
        double left = bar.Left - Width - Gap;
        Left = left >= SystemParameters.VirtualScreenLeft ? left : bar.Left + bar.ActualWidth + Gap;
        Top = Math.Max(SystemParameters.VirtualScreenTop, bar.Top + bar.ActualHeight - Height);
    }

    internal void Add(string text, bool isOwn)
    {
        var line = new TextBlock { Text = text, TextWrapping = TextWrapping.Wrap, FontSize = 14, LineHeight = 20 };
        var frame = new Border
        {
            Child = line, CornerRadius = new CornerRadius(8), Padding = new Thickness(11, 7, 11, 8), BorderThickness = new Thickness(1),
            Margin = isOwn ? new Thickness(36, 4, 0, 4) : new Thickness(0, 4, 36, 4),
            HorizontalAlignment = isOwn ? System.Windows.HorizontalAlignment.Right : System.Windows.HorizontalAlignment.Left
        };
        frame.SetResourceReference(Border.BackgroundProperty, "ControlBg");
        frame.SetResourceReference(Border.BorderBrushProperty, isOwn ? "AccentBrush" : "ControlBorder");
        Lines.Children.Add(frame);
        while (Lines.Children.Count > MostLines) Lines.Children.RemoveAt(0);
        Scroller.ScrollToEnd();
    }

    private void Submit()
    {
        string text = Entry.Text.Trim();
        if (text.Length == 0 || Sending?.Invoke(text) != true) return;
        Add(text, isOwn: true);
        Entry.Clear();
    }

    private void OnSend(object sender, RoutedEventArgs e) => Submit();

    private void OnKey(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (e.Key != Key.Enter || Keyboard.Modifiers.HasFlag(ModifierKeys.Shift)) return;
        e.Handled = true;
        Submit();
    }

    private void OnDrag(object sender, MouseButtonEventArgs e)
    {
        if (e.ButtonState == MouseButtonState.Pressed) DragMove();
    }

    private void OnClose(object sender, RoutedEventArgs e) => Hide();
}
