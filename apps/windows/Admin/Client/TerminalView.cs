using System.Globalization;
using System.Text;
using System.Windows;
using System.Windows.Input;
using System.Windows.Media;

namespace SelfRemote.Client;

using SelfRemote.Shared;
using Brush = System.Windows.Media.Brush;
using Clipboard = System.Windows.Clipboard;
using Color = System.Windows.Media.Color;
using Point = System.Windows.Point;
using Size = System.Windows.Size;

/// Draws a <see cref="TerminalScreen"/> and turns keys, paste and mouse selection into terminal input.
public sealed class TerminalView : FrameworkElement
{
    private const double TextSize = 13.5;
    private const double Inset = 10;
    private const int WheelLines = 3;

    private static readonly int[] DarkPalette =
    {
        0x3A4654, 0xFF6F68, 0x3FB950, 0xE3B341, 0x6FA8DC, 0xC792EA, 0x43D3AD, 0xBCC8D0,
        0x6B7D8B, 0xFF9A94, 0x56CC66, 0xF2CC60, 0x9CC7EE, 0xDDB3F5, 0x7CE8CB, 0xEEF4F7
    };
    private static readonly int[] LightPalette =
    {
        0x1B252D, 0xB3261E, 0x1A7F37, 0x8A5A00, 0x1F5F99, 0x7B3FA0, 0x12715C, 0x5B6B77,
        0x6B7D8B, 0xC93C37, 0x2DA44E, 0x9A6700, 0x2B78BD, 0x9150B8, 0x1A8A70, 0x33424D
    };

    private readonly Dictionary<int, Brush> _brushes = new();
    private double _cellWidth, _cellHeight;
    private int _scrollBack;
    private bool _selecting, _redrawQueued;
    private (int Line, int Col)? _anchor, _caret;

    public TerminalScreen Screen { get; } = new(80, 24);
    public Action<string>? SendInput { get; set; }
    public Action<int, int>? GridResized { get; set; }

    public TerminalView()
    {
        Focusable = true;
        FocusVisualStyle = null;
        ClipToBounds = true;
        Cursor = System.Windows.Input.Cursors.IBeam;
        InputMethod.SetIsInputMethodEnabled(this, true);
        Screen.Reply = text => SendInput?.Invoke(text);
        ThemeManager.Changed += OnThemeChanged;
        Unloaded += (_, _) => ThemeManager.Changed -= OnThemeChanged;
        GotKeyboardFocus += (_, _) => Redraw();
        LostKeyboardFocus += (_, _) => Redraw();
    }

    protected override System.Windows.Automation.Peers.AutomationPeer OnCreateAutomationPeer() => new Peer(this);

    /// Screen readers read the visible lines here and can enter text.
    private sealed class Peer(TerminalView view)
        : System.Windows.Automation.Peers.FrameworkElementAutomationPeer(view), System.Windows.Automation.Provider.IValueProvider
    {
        public bool IsReadOnly => false;
        public string Value => string.Join("\n", Enumerable.Range(view.FirstLine, view.Screen.Rows).Select(i => view.Screen.LineText(i)));
        public void SetValue(string value) => view.Type(value);
        public override object? GetPattern(System.Windows.Automation.Peers.PatternInterface pattern)
            => pattern == System.Windows.Automation.Peers.PatternInterface.Value ? this : base.GetPattern(pattern);
        protected override System.Windows.Automation.Peers.AutomationControlType GetAutomationControlTypeCore()
            => System.Windows.Automation.Peers.AutomationControlType.Document;
        protected override string GetClassNameCore() => nameof(TerminalView);
    }

    public void Feed(byte[] data)
    {
        int before = Screen.HistoryCount;
        Screen.Feed(data);
        // Someone reading further up keeps their place while new lines arrive.
        if (_scrollBack > 0)
            _scrollBack = Math.Min(Screen.HistoryCount, _scrollBack + Math.Max(0, Screen.HistoryCount - before));
        Redraw();
    }

    public void Paste()
    {
        string text;
        try { text = Clipboard.ContainsText() ? Clipboard.GetText() : ""; }
        catch (System.Runtime.InteropServices.ExternalException) { return; }
        if (text.Length == 0) return;
        // Without the escape character a pasted text cannot end the paste mode early and run commands.
        text = text.Replace("\r\n", "\r").Replace('\n', '\r').Replace("\x1b", "");
        Type(Screen.BracketedPaste ? $"\x1b[200~{text}\x1b[201~" : text);
    }

    private void OnThemeChanged()
    {
        _brushes.Clear();
        Redraw();
    }

    private void Redraw()
    {
        if (_redrawQueued) return;
        _redrawQueued = true;
        Dispatcher.BeginInvoke(System.Windows.Threading.DispatcherPriority.Render, () =>
        {
            _redrawQueued = false;
            InvalidateVisual();
        });
    }

    private FormattedText Text(string text, Brush brush, CellStyle style)
    {
        var face = new Typeface(ThemeManager.MonoFont,
            (style & CellStyle.Italic) != 0 ? FontStyles.Italic : FontStyles.Normal,
            (style & CellStyle.Bold) != 0 ? FontWeights.SemiBold : FontWeights.Normal, FontStretches.Normal);
        return new FormattedText(text, CultureInfo.InvariantCulture, System.Windows.FlowDirection.LeftToRight, face,
            TextSize, brush, VisualTreeHelper.GetDpi(this).PixelsPerDip);
    }

    private void MeasureCell()
    {
        if (_cellWidth > 0) return;
        var sample = Text(new string('M', 40), ThemeManager.Brush("TextPrimary"), CellStyle.None);
        _cellWidth = sample.WidthIncludingTrailingWhitespace / 40;
        _cellHeight = Math.Ceiling(sample.Height);
    }

    protected override Size MeasureOverride(Size available)
        => new(double.IsInfinity(available.Width) ? 640 : available.Width, double.IsInfinity(available.Height) ? 400 : available.Height);

    protected override void OnRenderSizeChanged(SizeChangedInfo info)
    {
        base.OnRenderSizeChanged(info);
        MeasureCell();
        int cols = Math.Clamp((int)((ActualWidth - 2 * Inset) / _cellWidth), 20, 500);
        int rows = Math.Clamp((int)((ActualHeight - 2 * Inset) / _cellHeight), 5, 200);
        if (cols == Screen.Cols && rows == Screen.Rows) return;
        Screen.Resize(cols, rows);
        ClearSelection();
        GridResized?.Invoke(cols, rows);
        Redraw();
    }

    private Brush ColorBrush(int color)
    {
        if (_brushes.TryGetValue(color, out var known)) return known;
        int rgb = color switch
        {
            >= 0x1000000 => color & 0xFFFFFF,
            < 16 => (ThemeManager.IsDark ? DarkPalette : LightPalette)[color],
            < 232 => Cube(color - 16),
            _ => (8 + (color - 232) * 10) * 0x010101
        };
        var brush = new SolidColorBrush(Color.FromRgb((byte)(rgb >> 16), (byte)(rgb >> 8), (byte)rgb));
        brush.Freeze();
        return _brushes[color] = brush;
    }

    private static int Cube(int n)
    {
        static int Level(int v) => v == 0 ? 0 : 55 + v * 40;
        return Level(n / 36) << 16 | Level(n / 6 % 6) << 8 | Level(n % 6);
    }

    private int FirstLine => Screen.HistoryCount - _scrollBack;

    protected override void OnRender(DrawingContext dc)
    {
        MeasureCell();
        dc.DrawRectangle(ThemeManager.Brush("CardBg"), null, new Rect(0, 0, ActualWidth, ActualHeight));
        for (int row = 0; row < Screen.Rows; row++)
            DrawLine(dc, FirstLine + row, Inset + row * _cellHeight);
        DrawCursor(dc);
    }

    private void DrawLine(DrawingContext dc, int index, double y)
    {
        var line = Screen.Line(index);
        int cols = Math.Min(line.Length, Screen.Cols);
        for (int x = 0; x < cols;)
        {
            var cell = line[x];
            int end = x + 1;
            while (end < cols && cell.Rune < 0x250 && SameLook(line[end], cell) && line[end].Rune < 0x250) end++;
            if (cell.Rune >= 0x250 && end < cols && (line[end].Style & CellStyle.Tail) != 0) end++;
            DrawRun(dc, line, x, end, y);
            x = end;
        }
        if (SelectedRange(index, cols) is var (from, to) && to > from)
        {
            dc.PushOpacity(0.35);
            dc.DrawRectangle(ThemeManager.Brush("AccentBrush"), null, CellRect(from, to, y));
            dc.Pop();
        }
    }

    private static bool SameLook(Cell a, Cell b) => a.Fg == b.Fg && a.Bg == b.Bg && a.Style == b.Style;

    private Rect CellRect(int from, int to, double y) => new(Inset + from * _cellWidth, y, (to - from) * _cellWidth, _cellHeight);

    private void DrawRun(DrawingContext dc, Cell[] line, int from, int to, double y)
    {
        var cell = line[from];
        Brush fore = cell.Fg < 0 ? ThemeManager.Brush("TextPrimary") : ColorBrush(cell.Fg);
        Brush? back = cell.Bg < 0 ? null : ColorBrush(cell.Bg);
        if ((cell.Style & CellStyle.Inverse) != 0) (fore, back) = (back ?? ThemeManager.Brush("CardBg"), fore);
        if (back != null) dc.DrawRectangle(back, null, CellRect(from, to, y));

        var text = new StringBuilder();
        for (int x = from; x < to; x++)
        {
            if ((line[x].Style & CellStyle.Tail) == 0) text.Append(char.ConvertFromUtf32(line[x].Rune));
        }
        string content = text.ToString();
        if (string.IsNullOrWhiteSpace(content) && (cell.Style & CellStyle.Underline) == 0) return;
        var formatted = Text(content, fore, cell.Style);
        if ((cell.Style & CellStyle.Underline) != 0) formatted.SetTextDecorations(TextDecorations.Underline);
        if ((cell.Style & CellStyle.Faint) != 0) dc.PushOpacity(0.6);
        dc.DrawText(formatted, new Point(Inset + from * _cellWidth, y));
        if ((cell.Style & CellStyle.Faint) != 0) dc.Pop();
    }

    private void DrawCursor(DrawingContext dc)
    {
        if (!Screen.CursorVisible || _scrollBack > 0) return;
        var box = CellRect(Screen.CursorX, Screen.CursorX + 1, Inset + Screen.CursorY * _cellHeight);
        var accent = ThemeManager.Brush("AccentBrush");
        if (IsKeyboardFocused) dc.DrawRectangle(accent, null, new Rect(box.X, box.Y, 2, box.Height));
        else dc.DrawRectangle(null, new System.Windows.Media.Pen(accent, 1), box);
    }

    private void Type(string text)
    {
        _scrollBack = 0;
        ClearSelection();
        SendInput?.Invoke(text);
    }

    protected override void OnTextInput(TextCompositionEventArgs e)
    {
        base.OnTextInput(e);
        if (!string.IsNullOrEmpty(e.SystemText)) Type("\x1b" + e.SystemText);
        else if (!string.IsNullOrEmpty(e.Text) && e.Text[0] >= ' ' && e.Text[0] != '\x7f') Type(e.Text);
        e.Handled = true;
    }

    protected override void OnKeyDown(System.Windows.Input.KeyEventArgs e)
    {
        base.OnKeyDown(e);
        var mods = Keyboard.Modifiers;
        bool ctrl = mods.HasFlag(ModifierKeys.Control), shift = mods.HasFlag(ModifierKeys.Shift), alt = mods.HasFlag(ModifierKeys.Alt);
        var key = e.Key == Key.System ? e.SystemKey : e.Key;
        // Alt+F4 closes the window here, like everywhere else.
        if (alt && key == Key.F4) return;

        if (ctrl && !alt && (key == Key.V || (shift && key == Key.Insert))) Paste();
        else if (ctrl && !alt && key == Key.C && (shift || SelectedText().Length > 0)) CopySelection();
        else if (shift && key is Key.PageUp or Key.PageDown && !ctrl) ScrollBy(key == Key.PageUp ? Screen.Rows - 1 : 1 - Screen.Rows);
        else if (KeySequence(key, ctrl, shift, alt) is { } sequence) Type(sequence);
        else return;
        e.Handled = true;
    }

    private string? KeySequence(Key key, bool ctrl, bool shift, bool alt)
    {
        int modifier = 1 + (shift ? 1 : 0) + (alt ? 2 : 0) + (ctrl ? 4 : 0);
        string Arrow(char letter) => modifier > 1 ? $"\x1b[1;{modifier}{letter}" : (Screen.ApplicationCursorKeys ? $"\x1bO{letter}" : $"\x1b[{letter}");
        string Edge(char letter) => modifier > 1 ? $"\x1b[1;{modifier}{letter}" : $"\x1b[{letter}";
        string Tilde(int code) => modifier > 1 ? $"\x1b[{code};{modifier}~" : $"\x1b[{code}~";
        string Function(char letter) => modifier > 1 ? $"\x1b[1;{modifier}{letter}" : $"\x1bO{letter}";
        switch (key)
        {
            case Key.Enter: return "\r";
            case Key.Back: return ctrl ? "\b" : "\x7f";
            case Key.Tab when !ctrl && !alt: return shift ? "\x1b[Z" : "\t";
            case Key.Escape: return "\x1b";
            case Key.Up: return Arrow('A');
            case Key.Down: return Arrow('B');
            case Key.Right: return Arrow('C');
            case Key.Left: return Arrow('D');
            case Key.Home: return Edge('H');
            case Key.End: return Edge('F');
            case Key.Insert: return Tilde(2);
            case Key.Delete: return Tilde(3);
            case Key.PageUp: return Tilde(5);
            case Key.PageDown: return Tilde(6);
            case Key.F1: return Function('P');
            case Key.F2: return Function('Q');
            case Key.F3: return Function('R');
            case Key.F4: return Function('S');
            case Key.F5: return Tilde(15);
            case >= Key.F6 and <= Key.F10: return Tilde(17 + (key - Key.F6));
            case Key.F11: return Tilde(23);
            case Key.F12: return Tilde(24);
            case Key.Space when ctrl && !alt: return "\0";
            // Ctrl+Alt is AltGr and arrives as text.
            case >= Key.A and <= Key.Z when ctrl && !alt: return ((char)(1 + (key - Key.A))).ToString();
            default: return null;
        }
    }

    private void ScrollBy(int lines)
    {
        _scrollBack = Math.Clamp(_scrollBack + lines, 0, Screen.HistoryCount);
        Redraw();
    }

    protected override void OnMouseWheel(MouseWheelEventArgs e)
    {
        ScrollBy(Math.Sign(e.Delta) * WheelLines);
        e.Handled = true;
    }

    private (int Line, int Col) CellAt(Point p)
        => (FirstLine + Math.Clamp((int)((p.Y - Inset) / _cellHeight), 0, Screen.Rows - 1),
            Math.Clamp((int)Math.Round((p.X - Inset) / _cellWidth), 0, Screen.Cols));

    protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
    {
        Focus();
        _anchor = _caret = CellAt(e.GetPosition(this));
        _selecting = CaptureMouse();
        Redraw();
        e.Handled = true;
    }

    protected override void OnMouseMove(System.Windows.Input.MouseEventArgs e)
    {
        if (!_selecting) return;
        _caret = CellAt(e.GetPosition(this));
        Redraw();
    }

    protected override void OnMouseLeftButtonUp(MouseButtonEventArgs e)
    {
        _selecting = false;
        ReleaseMouseCapture();
    }

    /// Right click copies the marked text, or pastes when nothing is marked (as in the Windows console).
    protected override void OnMouseRightButtonUp(MouseButtonEventArgs e)
    {
        Focus();
        if (SelectedText().Length > 0) CopySelection();
        else Paste();
        e.Handled = true;
    }

    private void ClearSelection() => _anchor = _caret = null;

    private (int From, int To) SelectedRange(int line, int cols)
    {
        if (_anchor is not { } a || _caret is not { } b || a == b) return (0, 0);
        if (b.CompareTo(a) < 0) (a, b) = (b, a);
        if (line < a.Line || line > b.Line) return (0, 0);
        return (line == a.Line ? a.Col : 0, line == b.Line ? Math.Min(b.Col, cols) : cols);
    }

    private string SelectedText()
    {
        if (_anchor is not { } a || _caret is not { } b || a == b) return "";
        int first = Math.Min(a.Line, b.Line), last = Math.Min(Math.Max(a.Line, b.Line), Screen.TotalLines - 1);
        var lines = new List<string>();
        for (int i = first; i <= last; i++)
        {
            var (from, to) = SelectedRange(i, Screen.Cols);
            lines.Add(Screen.LineText(i, from, to));
        }
        return string.Join(Environment.NewLine, lines);
    }

    private void CopySelection()
    {
        string text = SelectedText();
        if (text.Length > 0)
        {
            try { Clipboard.SetDataObject(text, true); }
            catch (System.Runtime.InteropServices.ExternalException) { return; }
        }
        ClearSelection();
        Redraw();
    }
}
