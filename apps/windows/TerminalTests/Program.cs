using System.Text;
using SelfRemote.Client;
using SelfRemote.Shared;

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

// The log file: whatever is thrown at it, nothing private may come out.
var clock = new DateTime(2026, 12, 31, 17, 0, 0);
var log = new SessionLog(() => clock);
string[] secrets = { "482719356", "remote.example.net", "192.0.2.17", @"C:\Users\Erika\Steuer.pdf", "Erika", "Online-Banking" };
foreach (string secret in secrets)
{
    clock = clock.AddSeconds(10);
    log.Problem(KnownProblems.From("CAPTURE", $"encoder_create failed {secret}"), new InvalidOperationException(secret));
    try { throw new InvalidOperationException(secret, new FileNotFoundException(secret, secret)); }
    catch (Exception ex) { log.Crash(ex); }
}
log.Note(LogWord.WayHomeNetwork, (LogNumber.Rtt, 5));
log.Note(LogWord.Ended, (LogNumber.Seconds, 75));
string text = log.Text("help-windows", "1.4.0");
foreach (string secret in secrets) Check($"log without {secret}", false, text.Contains(secret, StringComparison.OrdinalIgnoreCase));
Check("log names words and numbers", true, text.Contains("17:01:00.000 way home network rtt=5") && text.Contains("ended seconds=75"));
Check("log names the kind of a problem", true, text.Contains("problem encoder kind=InvalidOperationException code=-2146233079"));
Check("log follows a cause", true, text.Contains("because kind=FileNotFoundException"));
Check("log file name", "SelfRemote-Protokoll-help-windows-2026-12-31-1701.txt", log.FileName("help-windows"));
int before = text.Split('\n').Length;
log.Problem(LogProblem.Input); log.Problem(LogProblem.Input);
Check("the same problem at once counts once", before + 1, log.Text("help-windows", "1.4.0").Split('\n').Length);
for (int i = 0; i < 3000; i++) log.Note(LogWord.Congested);
Check("log keeps the last 2000 lines", true, log.Text("x", "1").Split('\n').Length is > 2000 and < 2015);

// The helping tools: what comes from outside is checked, what goes out keeps its limits.
Check("card address", "0a:1b:2c:3d:4e:5f", AssistRules.NormalMac(" 0A-1B-2C-3D-4E-5F ") ?? "");
foreach (string bad in new[] { "", "0a:1b:2c", "00:00:00:00:00:00", "ff:ff:ff:ff:ff:ff", "zz:1b:2c:3d:4e:5f", "0a:1b:2c:3d:4e:5f:6a" })
    Check($"no card address <{bad}>", true, AssistRules.NormalMac(bad) == null);
Check("no more than four cards", 4, AssistRules.WakeMacs(Enumerable.Range(1, 9).Select(i => $"02:00:00:00:00:0{i}")).Count);
Check("the same card once", 1, AssistRules.WakeMacs(new[] { "02:00:00:00:00:01", "02-00-00-00-00-01", null }).Count);
Check("return number", "123456789", AssistRules.ReturnNumber("123456789"));
foreach (string bad in new[] { "12345678", "1234567890", "12345678a", "١٢٣٤٥٦٧٨٩" })
    Check($"no return number <{bad}>", "", AssistRules.ReturnNumber(bad));
Check("chat text is trimmed", "a\nb", AssistRules.ChatText("  a\r\nb \n"));
Check("chat text is limited", AssistRules.MaxChatLength, AssistRules.ChatText(new string('x', 5000)).Length);
Check("no half character", AssistRules.MaxChatLength - 1, AssistRules.ChatText(new string('x', AssistRules.MaxChatLength - 1) + "😀").Length);
Check("screenshot name", "SelfRemote-2027-01-02-030405.png", AssistRules.ScreenshotName(new DateTime(2027, 1, 2, 3, 4, 5)));
Check("size", "1.5 GB", AssistRules.Size(1_610_612_736, System.Globalization.CultureInfo.InvariantCulture));
Check("uptime", (2, 3, 4), AssistRules.Uptime(2 * 86400 + 3 * 3600 + 4 * 60 + 5));

var stroke = new StrokeBuffer();
Check("nothing to send", 0, stroke.Take(done: true).Count);
stroke.Begin(-1, 2);
var parts = stroke.Take(done: true);
Check("a click is one point inside", true, parts.Count == 1 && parts[0].Done && parts[0].Points.SequenceEqual(new[] { 0f, 1f }));
stroke.Begin(0, 0);
uint firstLine = stroke.Take(done: false)[0].Id;
Check("the next line has its own id", true, firstLine != parts[0].Id);
Check("no news, no message", 0, stroke.Take(done: false).Count);
for (int i = 0; i < 9_000; i++) stroke.Add(0.5, 0.5);
parts = stroke.Take(done: false).Concat(stroke.Take(done: true)).ToList();
Check("parts keep the limit", true, parts.All(p => p.Points.Count <= 2 * StrokeBuffer.MaxPointsPerPart));
Check("lines keep the limit", true, parts.GroupBy(p => p.Id).All(l => l.Sum(p => p.Points.Count) <= 2 * StrokeBuffer.MaxPointsPerStroke));
Check("every line ends once", true, parts.GroupBy(p => p.Id).All(l => l.Count(p => p.Done) == 1 && l.Last().Done));
Check("the line is over", false, stroke.IsActive);

Console.WriteLine(failed == 0 ? "All checks passed." : $"{failed} checks failed.");
return failed;
