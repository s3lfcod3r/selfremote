using System.Text;

namespace SelfRemote.Client;

[Flags]
public enum CellStyle : byte
{
    None = 0,
    Bold = 1,
    Faint = 2,
    Italic = 4,
    Underline = 8,
    Inverse = 16,
    /// Right half of a double-width character.
    Tail = 32
}

/// Colors: -1 = default, 0..255 = palette, from 0x1000000 = RGB.
public struct Cell
{
    public int Rune;
    public int Fg;
    public int Bg;
    public CellStyle Style;

    public static readonly Cell Blank = new() { Rune = ' ', Fg = -1, Bg = -1 };
}

/// Text screen of a remote terminal: reads the VT output and keeps the visible cells plus the scrolled lines.
/// Has no user interface, so it can be tested on its own.
public sealed class TerminalScreen
{
    private const int MaxHistory = 5000;
    private const int MaxSequence = 4096;

    private enum State { Text, Escape, EscapeSkip, Csi, Osc, OscEscape }

    private readonly Decoder _decoder = Encoding.UTF8.GetDecoder();
    private readonly List<Cell[]> _history = new();
    private readonly StringBuilder _sequence = new();
    private Cell[][] _screen;
    private Cell[][]? _mainScreen;
    private State _state = State.Text;
    private char _highSurrogate;
    private Cell _pen = Cell.Blank;
    private int _top, _bottom;
    private bool _wrapPending, _autoWrap = true;
    private (int X, int Y, Cell Pen) _saved = (0, 0, Cell.Blank);

    public int Cols { get; private set; }
    public int Rows { get; private set; }
    public int CursorX { get; private set; }
    public int CursorY { get; private set; }
    public bool CursorVisible { get; private set; } = true;
    public bool ApplicationCursorKeys { get; private set; }
    public bool BracketedPaste { get; private set; }
    public string Title { get; private set; } = "";
    public int HistoryCount => _history.Count;
    public int TotalLines => _history.Count + Rows;

    /// Answers the program on the other side asked for (cursor position, terminal type).
    public Action<string>? Reply { get; set; }

    public TerminalScreen(int cols, int rows)
    {
        Cols = Math.Max(2, cols);
        Rows = Math.Max(2, rows);
        _screen = NewScreen(Rows);
        _bottom = Rows - 1;
    }

    public Cell[] Line(int index) => index < _history.Count ? _history[index] : _screen[index - _history.Count];

    public string LineText(int index, int from = 0, int to = int.MaxValue)
    {
        var line = Line(index);
        var text = new StringBuilder();
        for (int x = Math.Max(0, from); x < Math.Min(line.Length, to); x++)
        {
            if ((line[x].Style & CellStyle.Tail) == 0)
                text.Append(char.ConvertFromUtf32(line[x].Rune));
        }
        return text.ToString().TrimEnd();
    }

    public void Resize(int cols, int rows)
    {
        cols = Math.Max(2, cols);
        rows = Math.Max(2, rows);
        if (cols == Cols && rows == Rows) return;

        int overflow = Math.Max(0, CursorY - (rows - 1));
        if (_mainScreen == null)
        {
            for (int i = 0; i < overflow; i++) PushHistory(_screen[i]);
        }
        _screen = Fit(_screen, overflow, cols, rows);
        if (_mainScreen != null) _mainScreen = Fit(_mainScreen, 0, cols, rows);
        Cols = cols;
        Rows = rows;
        _top = 0;
        _bottom = rows - 1;
        CursorY = Math.Clamp(CursorY - overflow, 0, rows - 1);
        CursorX = Math.Clamp(CursorX, 0, cols - 1);
        _wrapPending = false;
    }

    public void Feed(ReadOnlySpan<byte> data)
    {
        var chars = new char[_decoder.GetCharCount(data, flush: false)];
        int count = _decoder.GetChars(data, chars, flush: false);
        for (int i = 0; i < count; i++) Step(chars[i]);
    }

    private static Cell[] NewLine(int cols, Cell fill)
    {
        var line = new Cell[cols];
        Array.Fill(line, fill);
        return line;
    }

    private Cell[][] NewScreen(int rows) => Enumerable.Range(0, rows).Select(_ => NewLine(Cols, Cell.Blank)).ToArray();

    private static Cell[][] Fit(Cell[][] old, int skip, int cols, int rows)
    {
        var next = new Cell[rows][];
        for (int y = 0; y < rows; y++)
        {
            next[y] = NewLine(cols, Cell.Blank);
            if (y + skip < old.Length)
                Array.Copy(old[y + skip], next[y], Math.Min(cols, old[y + skip].Length));
        }
        return next;
    }

    private void PushHistory(Cell[] line)
    {
        _history.Add(line);
        if (_history.Count > MaxHistory) _history.RemoveRange(0, _history.Count - MaxHistory);
    }

    private void Step(char c)
    {
        switch (_state)
        {
            case State.Text: StepText(c); break;
            case State.Escape: StepEscape(c); break;
            case State.EscapeSkip: _state = State.Text; break;
            case State.Csi: StepCsi(c); break;
            case State.Osc: StepOsc(c); break;
            case State.OscEscape: EndOsc(); if (c != '\\') Step(c); break;
        }
    }

    private void StepText(char c)
    {
        if (c == '\x1b') { _state = State.Escape; return; }
        if (c < ' ') { Control(c); return; }
        if (c == '\x7f') return;
        if (char.IsHighSurrogate(c)) { _highSurrogate = c; return; }
        if (char.IsLowSurrogate(c))
        {
            if (_highSurrogate != 0) Put(char.ConvertToUtf32(_highSurrogate, c));
            _highSurrogate = '\0';
            return;
        }
        Put(c);
    }

    private void Control(char c)
    {
        switch (c)
        {
            case '\r': CursorX = 0; _wrapPending = false; break;
            case '\n': case '\v': case '\f': LineFeed(); break;
            case '\b': CursorX = Math.Max(0, CursorX - 1); _wrapPending = false; break;
            case '\t': CursorX = Math.Min(Cols - 1, (CursorX / 8 + 1) * 8); break;
        }
    }

    private static int WidthOf(int rune)
    {
        if (rune < 0x300) return 1;
        if (rune <= 0x36F || rune is 0x200B or 0x200C or 0x200D or 0x20E3 || (rune >= 0xFE00 && rune <= 0xFE0F)) return 0;
        bool wide = (rune >= 0x1100 && rune <= 0x115F) || (rune >= 0x2E80 && rune <= 0xA4CF)
            || (rune >= 0xAC00 && rune <= 0xD7A3) || (rune >= 0xF900 && rune <= 0xFAFF)
            || (rune >= 0xFE30 && rune <= 0xFE6F) || (rune >= 0xFF00 && rune <= 0xFF60)
            || (rune >= 0xFFE0 && rune <= 0xFFE6) || (rune >= 0x1F300 && rune <= 0x1FAFF)
            || (rune >= 0x20000 && rune <= 0x3FFFD);
        return wide ? 2 : 1;
    }

    private void Put(int rune)
    {
        int width = WidthOf(rune);
        if (width == 0) return;
        if (_wrapPending || CursorX + width > Cols)
        {
            if (_autoWrap)
            {
                CursorX = 0;
                LineFeed();
            }
            else
            {
                CursorX = Cols - width;
            }
            _wrapPending = false;
        }
        var line = _screen[CursorY];
        var cell = _pen;
        cell.Rune = rune;
        line[CursorX] = cell;
        if (width == 2)
        {
            cell.Rune = ' ';
            cell.Style |= CellStyle.Tail;
            line[CursorX + 1] = cell;
        }
        CursorX += width;
        if (CursorX >= Cols)
        {
            CursorX = Cols - 1;
            _wrapPending = true;
        }
    }

    private void LineFeed()
    {
        _wrapPending = false;
        if (CursorY == _bottom) ScrollUp(1);
        else if (CursorY < Rows - 1) CursorY++;
    }

    private Cell Fill()
    {
        var cell = Cell.Blank;
        cell.Bg = _pen.Bg;
        return cell;
    }

    private void ScrollUp(int count) => ShiftUp(_top, count, keepHistory: _top == 0 && _mainScreen == null);

    private void ShiftUp(int from, int count, bool keepHistory)
    {
        for (int n = Math.Min(count, _bottom - from + 1); n > 0; n--)
        {
            if (keepHistory) PushHistory(_screen[from]);
            for (int y = from; y < _bottom; y++) _screen[y] = _screen[y + 1];
            _screen[_bottom] = NewLine(Cols, Fill());
        }
    }

    private void ShiftDown(int from, int count)
    {
        for (int n = Math.Min(count, _bottom - from + 1); n > 0; n--)
        {
            for (int y = _bottom; y > from; y--) _screen[y] = _screen[y - 1];
            _screen[from] = NewLine(Cols, Fill());
        }
    }

    private void StepEscape(char c)
    {
        _state = State.Text;
        switch (c)
        {
            case '[': _sequence.Clear(); _state = State.Csi; break;
            case ']': case 'P': case '_': case '^': case 'X': _sequence.Clear(); _sequence.Append(c); _state = State.Osc; break;
            case '(': case ')': case '*': case '+': case '#': case '%': _state = State.EscapeSkip; break;
            case '7': _saved = (CursorX, CursorY, _pen); break;
            case '8': RestoreCursor(); break;
            case 'D': LineFeed(); break;
            case 'E': CursorX = 0; LineFeed(); break;
            case 'M': if (CursorY == _top) ShiftDown(_top, 1); else MoveTo(CursorX, CursorY - 1); break;
            case 'c': Reset(); break;
        }
    }

    private void Reset()
    {
        _mainScreen = null;
        _screen = NewScreen(Rows);
        _pen = Cell.Blank;
        _top = 0;
        _bottom = Rows - 1;
        _autoWrap = CursorVisible = true;
        ApplicationCursorKeys = BracketedPaste = false;
        MoveTo(0, 0);
    }

    private void StepOsc(char c)
    {
        if (c == '\a') { EndOsc(); return; }
        if (c == '\x1b') { _state = State.OscEscape; return; }
        if (_sequence.Length < MaxSequence) _sequence.Append(c);
    }

    private void EndOsc()
    {
        _state = State.Text;
        string text = _sequence.ToString();
        if (text.StartsWith("]0;", StringComparison.Ordinal) || text.StartsWith("]2;", StringComparison.Ordinal))
            Title = text[3..];
    }

    private void StepCsi(char c)
    {
        if (c == '\x1b') { _state = State.Escape; return; }
        if (c < ' ') { Control(c); return; }
        if (c is < '@' or > '~')
        {
            if (_sequence.Length < MaxSequence) _sequence.Append(c);
            return;
        }
        _state = State.Text;
        string body = _sequence.ToString();
        char mark = body.Length > 0 && body[0] is '?' or '>' or '=' or '<' ? body[0] : '\0';
        if (mark != '\0') body = body[1..];
        // An intermediate character ("$", " ", "!") makes it a different command, none of which we need.
        if (body.Any(ch => ch is >= ' ' and <= '/')) return;
        var args = body.Split(';').Select(part => part.Split(':')[0]).Select(part => int.TryParse(part, out int v) ? v : 0).ToArray();
        if (mark == '?') PrivateMode(c, args);
        else if (mark == '\0') Command(c, args, body);
    }

    private void Command(char c, int[] args, string body)
    {
        int Arg(int i, int fallback = 1) => i < args.Length && args[i] > 0 ? Math.Min(args[i], 100_000) : fallback;
        switch (c)
        {
            case 'A': MoveTo(CursorX, Math.Max(CursorY >= _top ? _top : 0, CursorY - Arg(0))); break;
            case 'B': case 'e': MoveTo(CursorX, Math.Min(CursorY <= _bottom ? _bottom : Rows - 1, CursorY + Arg(0))); break;
            case 'C': case 'a': MoveTo(CursorX + Arg(0), CursorY); break;
            case 'D': MoveTo(CursorX - Arg(0), CursorY); break;
            case 'E': MoveTo(0, CursorY + Arg(0)); break;
            case 'F': MoveTo(0, CursorY - Arg(0)); break;
            case 'G': case '`': MoveTo(Arg(0) - 1, CursorY); break;
            case 'd': MoveTo(CursorX, Arg(0) - 1); break;
            case 'H': case 'f': MoveTo(Arg(1) - 1, Arg(0) - 1); break;
            case 'J': EraseDisplay(args[0]); break;
            case 'K': EraseLine(args[0]); break;
            case 'X': Erase(CursorY, CursorX, CursorX + Arg(0)); break;
            case 'P': DeleteChars(Arg(0)); break;
            case '@': InsertChars(Arg(0)); break;
            case 'L': if (InRegion) ShiftDown(CursorY, Arg(0)); break;
            case 'M': if (InRegion) ShiftUp(CursorY, Arg(0), keepHistory: false); break;
            case 'S': ScrollUp(Arg(0)); break;
            case 'T': ShiftDown(_top, Arg(0)); break;
            case 'r': SetRegion(Arg(0) - 1, Arg(1, Rows) - 1); break;
            case 's': _saved = (CursorX, CursorY, _pen); break;
            case 'u': RestoreCursor(); break;
            case 'm': SetPen(body); break;
            case 'n':
                if (args[0] == 6) Reply?.Invoke($"\x1b[{CursorY + 1};{CursorX + 1}R");
                else if (args[0] == 5) Reply?.Invoke("\x1b[0n");
                break;
            case 'c': Reply?.Invoke("\x1b[?61;22c"); break;
        }
    }

    private bool InRegion => CursorY >= _top && CursorY <= _bottom;

    private void PrivateMode(char c, int[] args)
    {
        if (c is not ('h' or 'l')) return;
        bool on = c == 'h';
        foreach (int mode in args)
        {
            switch (mode)
            {
                case 1: ApplicationCursorKeys = on; break;
                case 7: _autoWrap = on; break;
                case 25: CursorVisible = on; break;
                case 2004: BracketedPaste = on; break;
                case 47: case 1047: case 1049: SwitchScreen(on); break;
            }
        }
    }

    private void SwitchScreen(bool alternate)
    {
        if (alternate == (_mainScreen != null)) return;
        if (alternate)
        {
            _saved = (CursorX, CursorY, _pen);
            _mainScreen = _screen;
            _screen = NewScreen(Rows);
        }
        else
        {
            _screen = _mainScreen!;
            _mainScreen = null;
            RestoreCursor();
        }
        _top = 0;
        _bottom = Rows - 1;
    }

    private void MoveTo(int x, int y)
    {
        CursorX = Math.Clamp(x, 0, Cols - 1);
        CursorY = Math.Clamp(y, 0, Rows - 1);
        _wrapPending = false;
    }

    private void RestoreCursor()
    {
        MoveTo(_saved.X, _saved.Y);
        _pen = _saved.Pen;
    }

    private void SetRegion(int top, int bottom)
    {
        bottom = Math.Min(bottom, Rows - 1);
        if (top >= bottom) return;
        _top = top;
        _bottom = bottom;
        MoveTo(0, 0);
    }

    private void Erase(int y, int from, int to)
    {
        for (int x = from; x < Math.Min(to, Cols); x++) _screen[y][x] = Fill();
    }

    private void EraseLine(int mode)
    {
        _wrapPending = false;
        Erase(CursorY, mode == 0 ? CursorX : 0, mode == 1 ? CursorX + 1 : Cols);
    }

    private void EraseDisplay(int mode)
    {
        if (mode == 3) { _history.Clear(); return; }
        if (mode != 2) EraseLine(mode);
        int from = mode == 0 ? CursorY + 1 : 0, to = mode == 1 ? CursorY : Rows;
        for (int y = from; y < to; y++) Erase(y, 0, Cols);
    }

    private void DeleteChars(int count)
    {
        var line = _screen[CursorY];
        count = Math.Min(count, Cols - CursorX);
        Array.Copy(line, CursorX + count, line, CursorX, Cols - CursorX - count);
        Erase(CursorY, Cols - count, Cols);
    }

    private void InsertChars(int count)
    {
        var line = _screen[CursorY];
        count = Math.Min(count, Cols - CursorX);
        Array.Copy(line, CursorX, line, CursorX + count, Cols - CursorX - count);
        Erase(CursorY, CursorX, CursorX + count);
    }

    private void SetPen(string body)
    {
        // "38:2::r:g:b" is the same as "38;2;r;g;b"; the empty part is a color space nobody uses.
        var v = body.Replace("::", ":").Split(';', ':').Select(p => int.TryParse(p, out int n) ? n : 0).ToArray();
        for (int i = 0; i < v.Length; i++)
        {
            switch (v[i])
            {
                case 0: _pen = Cell.Blank; break;
                case 1: _pen.Style |= CellStyle.Bold; break;
                case 2: _pen.Style |= CellStyle.Faint; break;
                case 3: _pen.Style |= CellStyle.Italic; break;
                case 4: _pen.Style |= CellStyle.Underline; break;
                case 7: _pen.Style |= CellStyle.Inverse; break;
                case 22: _pen.Style &= ~(CellStyle.Bold | CellStyle.Faint); break;
                case 23: _pen.Style &= ~CellStyle.Italic; break;
                case 24: _pen.Style &= ~CellStyle.Underline; break;
                case 27: _pen.Style &= ~CellStyle.Inverse; break;
                case >= 30 and <= 37: _pen.Fg = v[i] - 30; break;
                case 38: _pen.Fg = ExtendedColor(v, ref i, _pen.Fg); break;
                case 39: _pen.Fg = -1; break;
                case >= 40 and <= 47: _pen.Bg = v[i] - 40; break;
                case 48: _pen.Bg = ExtendedColor(v, ref i, _pen.Bg); break;
                case 49: _pen.Bg = -1; break;
                case >= 90 and <= 97: _pen.Fg = v[i] - 90 + 8; break;
                case >= 100 and <= 107: _pen.Bg = v[i] - 100 + 8; break;
            }
        }
    }

    private static int ExtendedColor(int[] v, ref int i, int current)
    {
        if (i + 2 < v.Length && v[i + 1] == 5)
        {
            i += 2;
            return v[i] & 255;
        }
        if (i + 4 < v.Length && v[i + 1] == 2)
        {
            i += 4;
            return 0x1000000 | (v[i - 2] & 255) << 16 | (v[i - 1] & 255) << 8 | (v[i] & 255);
        }
        return current;
    }
}
