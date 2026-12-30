using System.IO;

namespace SelfRemote.Shared;

/// Every name the program leaves on a computer. It differs from the plain
/// "SelfRemote" on purpose: folders of an older SelfRemote may still exist.
public static class AppNames
{
    public const string Program = "SelfRemote-Admin";
    public const string ExeFile = Program + ".exe";

    /// Set when this program was built for any server: which one it got.
    public static string? Server { get; set; }

    /// Everything on the computer is kept apart for each server.
    public static string Own => Server == null ? Program : $"{Program}-{Server.Replace(':', '_')}";

    public static string RoamingDir => Folder(Environment.SpecialFolder.ApplicationData, "APPDATA");
    public static string LocalDir => Folder(Environment.SpecialFolder.LocalApplicationData, "LOCALAPPDATA");
    public static string MachineDir => Folder(Environment.SpecialFolder.CommonApplicationData, "ProgramData");

    private static string Folder(Environment.SpecialFolder folder, string variable)
    {
        string dir = Environment.GetFolderPath(folder);
        if (string.IsNullOrWhiteSpace(dir)) dir = Environment.GetEnvironmentVariable(variable) ?? "";
        // A system process may have no user folders at all.
        return Path.Combine(string.IsNullOrWhiteSpace(dir) ? @"C:\ProgramData" : dir, Own);
    }
}
