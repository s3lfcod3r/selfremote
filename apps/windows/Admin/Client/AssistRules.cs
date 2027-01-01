using System.Globalization;

namespace SelfRemote.Client;

/// Limits and small calculations of the helping tools, without any window. Checked in TerminalTests.
public static class AssistRules
{
    public const int MaxChatLength = 2_000;
    public const int MaxWakeMacs = 4;
    /// This long the admin looks for a computer that restarts.
    public static readonly TimeSpan ReturnTime = TimeSpan.FromMinutes(15);

    private static readonly string[] Units = { "B", "KB", "MB", "GB", "TB" };

    /// aa:bb:cc:dd:ee:ff, or null when it is no usable address of a network card.
    public static string? NormalMac(string? raw)
    {
        string text = (raw ?? "").Trim();
        if (!text.All(c => char.IsAsciiHexDigit(c) || c is ':' or '-' or '.')) return null;
        string digits = new string(text.Where(char.IsAsciiHexDigit).ToArray()).ToLowerInvariant();
        if (digits.Length != 12 || digits is "000000000000" or "ffffffffffff") return null;
        return string.Join(":", digits.Chunk(2).Select(pair => new string(pair)));
    }

    public static List<string> WakeMacs(IEnumerable<string?>? raw)
        => (raw ?? Array.Empty<string?>()).Select(NormalMac).OfType<string>().Distinct().Take(MaxWakeMacs).ToList();

    /// Nine digits, or empty.
    public static string ReturnNumber(string? raw)
        => raw is { Length: 9 } && raw.All(char.IsAsciiDigit) ? raw : "";

    /// Empty when there is nothing to send. Never cuts a character in half.
    public static string ChatText(string? raw)
    {
        string text = (raw ?? "").Replace("\r\n", "\n").Trim();
        if (text.Length <= MaxChatLength) return text;
        int end = char.IsHighSurrogate(text[MaxChatLength - 1]) ? MaxChatLength - 1 : MaxChatLength;
        return text[..end];
    }

    public static string ScreenshotName(DateTime now)
        => $"SelfRemote-{now.ToString("yyyy-MM-dd-HHmmss", CultureInfo.InvariantCulture)}.png";

    public static string Size(ulong bytes, CultureInfo culture)
    {
        double value = bytes;
        int unit = 0;
        while (value >= 1024 && unit < Units.Length - 1) { value /= 1024; unit++; }
        return $"{value.ToString(unit == 0 || value >= 100 ? "0" : "0.#", culture)} {Units[unit]}";
    }

    public static (int Days, int Hours, int Minutes) Uptime(ulong seconds)
    {
        ulong minutes = seconds / 60;
        return ((int)Math.Min(minutes / 1440, 99_999), (int)(minutes / 60 % 24), (int)(minutes % 60));
    }
}

public sealed record StrokePart(uint Id, List<float> Points, bool Done);

/// Collects the points of a line and hands them out in messages of a sensible size.
public sealed class StrokeBuffer
{
    public const int MaxPointsPerPart = 256;
    public const int MaxPointsPerStroke = 4_000;

    private readonly List<StrokePart> _ready = new();
    private readonly List<float> _open = new();
    private uint _id;
    private int _count;

    public bool IsActive { get; private set; }

    public void Begin(double x, double y)
    {
        if (IsActive) Close(done: true);
        _id++;
        _count = 0;
        IsActive = true;
        Append(x, y);
    }

    public void Add(double x, double y)
    {
        if (!IsActive) return;
        Append(x, y);
        // A very long line goes on as the next one, from the same place.
        if (_count >= MaxPointsPerStroke) Begin(x, y);
    }

    /// Everything since the last call. With `done` the line is finished.
    public List<StrokePart> Take(bool done)
    {
        if (IsActive) Close(done);
        var parts = _ready.ToList();
        _ready.Clear();
        return parts;
    }

    private void Append(double x, double y)
    {
        _open.Add((float)Math.Clamp(x, 0, 1));
        _open.Add((float)Math.Clamp(y, 0, 1));
        _count++;
    }

    private void Close(bool done)
    {
        const int PartLength = MaxPointsPerPart * 2;
        int start = 0;
        while (_open.Count - start > PartLength)
        {
            _ready.Add(new StrokePart(_id, _open.GetRange(start, PartLength), false));
            start += PartLength;
        }
        if (done || _open.Count > start)
            _ready.Add(new StrokePart(_id, _open.GetRange(start, _open.Count - start), done));
        _open.Clear();
        if (done) IsActive = false;
    }
}
