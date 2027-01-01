using System.Globalization;
using System.Runtime.InteropServices;
using SelfRemote.Shared;

namespace SelfRemote.Host;

/// <summary>One screen with its place on the desktop, in real pixels.</summary>
public sealed record ScreenArea(uint Id, int Left, int Top, int Width, int Height, double Scale, bool IsMain)
{
    /// <summary>Stands for the main screen, whichever that is when the capture starts.</summary>
    public static ScreenArea Main { get; } = new(0, 0, 0, 0, 0, 1, true);

    public string Name
        => CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "de" ? $"Bildschirm {Id}" : $"Screen {Id}";

    /// <summary>The main screen first, the others from left to right.</summary>
    public static IReadOnlyList<ScreenArea> All()
    {
        var found = new List<ScreenArea>();
        EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, (monitor, _, _, _) =>
        {
            var info = new MonitorInfo { Size = Marshal.SizeOf<MonitorInfo>() };
            if (!GetMonitorInfoW(monitor, ref info)) return true;
            var area = info.Monitor;
            double scale = GetDpiForMonitor(monitor, 0, out uint dpi, out _) == 0 && dpi >= 72 ? dpi / 96.0 : 1.0;
            bool isMain = (info.Flags & IsPrimary) != 0;
            found.Add(new ScreenArea(NumberOf(info.Device, found.Count), area.Left, area.Top, area.Width, area.Height, scale, isMain));
            return true;
        }, IntPtr.Zero);
        return found.OrderByDescending(s => s.IsMain).ThenBy(s => s.Left).ThenBy(s => s.Top).ToList();
    }

    /// <summary>The screen with this number, or the main one when it is gone.</summary>
    public static ScreenArea Find(uint id)
    {
        var all = All();
        return all.FirstOrDefault(s => s.Id == id) ?? all.FirstOrDefault(s => s.IsMain) ?? Main;
    }

    public static List<AssistScreen> Describe() => All().Select(s => new AssistScreen
    {
        Id = s.Id, Name = s.Name, Width = (uint)s.Width, Height = (uint)s.Height, IsMain = s.IsMain
    }).ToList();

    /// <summary>\\.\DISPLAY2 is number 2, and stays that when another screen is switched off.</summary>
    private static uint NumberOf(string device, int position)
    {
        string digits = new(device.Reverse().TakeWhile(char.IsAsciiDigit).Reverse().ToArray());
        return uint.TryParse(digits, NumberStyles.None, CultureInfo.InvariantCulture, out uint number) && number > 0
            ? number
            : (uint)position + 1;
    }

    private const uint IsPrimary = 1;

    private delegate bool MonitorFound(IntPtr monitor, IntPtr context, IntPtr area, IntPtr data);

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct MonitorInfo
    {
        public int Size;
        public Win32Interop.RECT Monitor;
        public Win32Interop.RECT Work;
        public uint Flags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Device;
    }

    [DllImport("user32.dll")]
    private static extern bool EnumDisplayMonitors(IntPtr context, IntPtr clip, MonitorFound found, IntPtr data);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern bool GetMonitorInfoW(IntPtr monitor, ref MonitorInfo info);

    [DllImport("shcore.dll")]
    private static extern int GetDpiForMonitor(IntPtr monitor, int type, out uint x, out uint y);
}
