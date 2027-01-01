#if PICTURES
using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Reflection;
using SelfRemote.Hilfe.Rights;
using SelfRemote.Host;

namespace SelfRemote.Hilfe;

/// Test build only: tries the parts that need a real Windows, without a window and without touching
/// mouse or keyboard. Pictures of the screen stay in memory; only sizes and times are written down.
internal static class Probe
{
    private const BindingFlags Hidden = BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static;
    private static readonly List<string> Lines = new();
    private static int _failures;
    private static string _file = "";

    public static int Run(string file)
    {
        _file = file;
        Try("facts", Facts);
        Try("screens", Screens);
        Try("returning", Returning);
        Try("agent", Agent);
        Lines.Add(_failures == 0 ? "ALL PASSED" : $"{_failures} FAILED");
        File.WriteAllLines(file, Lines);
        return _failures;
    }

    private static void Try(string name, Action test)
    {
        File.WriteAllLines(_file, Lines.Append($"running {name}"));
        try
        {
            if (!Task.Run(test).Wait(TimeSpan.FromSeconds(12))) throw new TimeoutException("stuck");
            Lines.Add($"passed {name}");
        }
        catch (Exception ex)
        {
            _failures++;
            Lines.Add($"FAILED {name}: {ex}");
        }
    }

    private static void Check(bool isRight, string what)
    {
        if (!isRight) throw new InvalidOperationException(what);
    }

    private static void Facts()
    {
        var facts = ComputerFacts.Collect();
        Check(facts.System.StartsWith("Windows 1", StringComparison.Ordinal), $"system: {facts.System}");
        Check(facts.Processor.Length > 3 && facts.MemoryBytes > facts.MemoryFreeBytes && facts.MemoryFreeBytes > 0, "processor or memory");
        Check(facts.Disks.Count > 0 && facts.Disks.All(d => d.TotalBytes > d.FreeBytes), "disks");
        Check(ComputerFacts.WakeAddresses().All(a => a.Length == 17), "addresses");
        Lines.Add($"  {facts.System}, {facts.Disks.Count} disks, {ComputerFacts.WakeAddresses().Count} cards");
    }

    private static void Screens()
    {
        var all = ScreenArea.All();
        Check(all.Count > 0 && all[0] is { IsMain: true, Left: 0, Top: 0 }, "main screen");
        Check(all.Select(s => s.Id).Distinct().Count() == all.Count, "numbers");
        Check(ScreenArea.Find(9999) == all[0], "a screen that is gone");
        foreach (var screen in all)
        {
            using var desktop = new DesktopGrabber(screen);
            Check(desktop.ScreenWidth == screen.Width && desktop.ScreenHeight == screen.Height, $"size of {screen}");
            Lines.Add($"  {screen.Id}: {screen.Width}x{screen.Height} at {screen.Left},{screen.Top} scale {screen.Scale}, {Fetch(desktop)}");
        }
    }

    private static string Fetch(IDesktopSource desktop)
    {
        byte[] picture = [];
        var watch = Stopwatch.StartNew();
        int pictures = 0, last = 0;
        bool hasContent = false;
        while (watch.ElapsedMilliseconds < 1500)
        {
            last = desktop.Take(ref picture, 1280, 720, isAhead: true);
            if (last != 1) continue;
            pictures++;
            hasContent |= picture.AsSpan(0, 1280 * 720 * 4).IndexOfAnyExcept((byte)0, (byte)255) >= 0;
        }
        Check(pictures > 0 && hasContent, $"no picture, last answer {last}");
        return $"{pictures} pictures in 1.5 s";
    }

    /// Only the file: nothing is entered for the next start of Windows.
    private static void Returning()
    {
        Check(HelpReturn.Take() == null, "nothing prepared");
        string path = (string)typeof(HelpReturn).GetProperty("FilePath", Hidden)!.GetValue(null)!;
        foreach (var (age, expected) in new (int, string?)[] { (60, "secret"), (31 * 60, null), (-60, null) })
        {
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            string text = $"{DateTimeOffset.UtcNow.ToUnixTimeSeconds() - age}\nsecret";
            File.WriteAllBytes(path, System.Security.Cryptography.ProtectedData.Protect(System.Text.Encoding.UTF8.GetBytes(text), null,
                System.Security.Cryptography.DataProtectionScope.CurrentUser));
            Check(HelpReturn.Take() == expected, $"age {age}");
            Check(!File.Exists(path), "used up");
        }
    }

    /// Both ends in one process, over the real pipes and the real shared memory.
    private static void Agent()
    {
        string name = RightsSetup.NewName();
        var helper = (RightsHelper)Activator.CreateInstance(typeof(RightsHelper), Hidden, null, [name], null)!;
        var server = (NamedPipeServerStream)typeof(RightsHelper).GetField("_pictures", Hidden)!.GetValue(helper)!;
        var connect = typeof(RightsAgent).GetMethod("Connect", Hidden)!;
        var agent = (NamedPipeClientStream)connect.Invoke(null, [RightsWire.Pictures(name), (uint)Environment.ProcessId])!;
        server.WaitForConnection();
        server.ReadByte();
        var serve = typeof(RightsAgent).GetMethod("ServePictures", Hidden)!;
        new Thread(() => serve.Invoke(null, [agent, (uint)Environment.ProcessId])) { IsBackground = true }.Start();

        bool isLost = false;
        helper.Lost = () => isLost = true;
        var first = helper.OpenDesktop(ScreenArea.Find(0)) ?? throw new InvalidOperationException("no source");
        Lines.Add($"  through the agent: {Fetch(first)}");
        byte[] large = [];
        int answer = 0;
        for (int i = 0; i < 50 && answer != 1; i++) answer = first.Take(ref large, first.ScreenWidth & ~1, first.ScreenHeight & ~1, isAhead: false);
        Check(answer == 1, "larger picture needs new memory");
        var second = helper.OpenDesktop(ScreenArea.Find(0))!;
        Check(first.Take(ref large, 640, 360, isAhead: false) == -1, "an old source must not answer");
        Fetch(second);
        first.Dispose();
        Check(!isLost && second.Take(ref large, 1280, 720, isAhead: false) >= 0, "the old source took the new one with it");
    }
}
#endif
