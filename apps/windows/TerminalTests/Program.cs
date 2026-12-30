using System.Text;
using SelfRemote.Client;

int failed = 0;

void Check(string name, object expected, object actual)
{
    bool ok = Equals(expected, actual);
    if (!ok) failed++;
    Console.WriteLine(ok ? $"OK     {name}" : $"FAILED {name}: expected <{expected}>, got <{actual}>");
}

TerminalScreen Run(string output, int cols = 10, int rows = 3)
{
    var screen = new TerminalScreen(cols, rows);
    // Byte by byte: the network may split the output anywhere, even inside a character.
    foreach (byte b in Encoding.UTF8.GetBytes(output)) screen.Feed(new[] { b });
    return screen;
}

string All(TerminalScreen s) => string.Join("|", Enumerable.Range(0, s.TotalLines).Select(i => s.LineText(i)));

Check("text and new line", "ab|cd|", All(Run("ab\r\ncd")));
Check("umlauts and euro", "äöü €||", All(Run("äöü €")));
Check("wraps at the edge", "0123456789|x|", All(Run("0123456789x")));
Check("no wrap before the next character", 0, Run("0123456789\r").CursorY);
Check("scrolled lines are kept", "1|2|3|4", All(Run("1\r\n2\r\n3\r\n4")));
Check("history size", 1, Run("1\r\n2\r\n3\r\n4").HistoryCount);
Check("cursor position", "|  x|", All(Run("\x1b[2;3Hx")));
Check("erase to the end", "ab||", All(Run("abcdef\x1b[3G\x1b[K")));
Check("clear screen", "||", All(Run("a\r\nb\x1b[2J")));
Check("delete characters", "adef||", All(Run("abcdef\x1b[2G\x1b[2P")));
Check("insert characters", "a  bc||", All(Run("abc\x1b[2G\x1b[2@")));
Check("erase characters", "a  d||", All(Run("abcd\x1b[2G\x1b[2X")));
Check("insert line", "1||2", All(Run("1\r\n2\x1b[2;1H\x1b[L")));
Check("scroll region", "1|3|", All(Run("1\r\n2\r\n3\x1b[2;3r\x1b[3;1H\n")));
Check("red", 1, Run("\x1b[31mx").Line(0)[0].Fg);
Check("rgb", 0x1010203, Run("\x1b[38;2;1;2;3mx").Line(0)[0].Fg);
Check("rgb with colons", 0x1010203, Run("\x1b[38:2::1:2:3mx").Line(0)[0].Fg);
Check("256 colors", 200, Run("\x1b[48;5;200mx").Line(0)[0].Bg);
Check("reset", -1, Run("\x1b[31;1m\x1b[mx").Line(0)[0].Fg);
Check("title does not appear as text", "x||", All(Run("\x1b]0;C:\\Windows\ax")));
Check("title", "Shell", Run("\x1b]0;Shell\x1b\\").Title);
Check("unknown sequences are skipped", "x||", All(Run("\x1b[?9001h\x1b[!p\x1b[>4;2m\x1b(Bx")));
Check("other screen and back", "a||", All(Run("a\x1b[?1049hfull\x1b[?1049l")));
Check("wide character", 2, Run("漢").CursorX);
Check("emoji", "😀||", All(Run("😀")));
Check("hidden cursor", false, Run("\x1b[?25l").CursorVisible);

var answers = new StringBuilder();
var asking = new TerminalScreen(10, 3) { Reply = text => answers.Append(text) };
asking.Feed("ab\x1b[6n\x1b[c"u8);
Check("answers", "\x1b[1;3R\x1b[?61;22c", answers.ToString());

var small = Run("1\r\n2\r\n3");
small.Resize(20, 2);
Check("smaller window keeps the lines", "1|2|3", All(small));
small.Resize(5, 4);
Check("larger window", 4, small.Rows);

// Random output must never crash the window.
var random = new Random(7);
const string Pieces = "\x1b[]0;1?hlHJKPX@LMSTrmABCDd8\r\n\bä漢 9";
var fuzz = new TerminalScreen(7, 4);
for (int i = 0; i < 200_000; i++)
{
    fuzz.Feed(Encoding.UTF8.GetBytes(Pieces[random.Next(Pieces.Length)].ToString()));
    if (i % 997 == 0) fuzz.Resize(random.Next(1, 30), random.Next(1, 12));
}
Check("random output", true, fuzz.CursorX < fuzz.Cols && fuzz.CursorY < fuzz.Rows);

Console.WriteLine(failed == 0 ? "All terminal checks passed." : $"{failed} terminal checks failed.");
return failed;
