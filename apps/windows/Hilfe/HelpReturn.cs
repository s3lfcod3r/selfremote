using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using Microsoft.Win32;
using SelfRemote.Shared;

namespace SelfRemote.Hilfe;

/// A restart with coming back: Windows opens this program once more after the person signed in. It then has
/// the number the other side is waiting for, and asks the person again. Everything about it is used up by that.
internal static class HelpReturn
{
    internal const string StartWord = "--wiederkommen";
    private const string RunOnceKey = @"Software\Microsoft\Windows\CurrentVersion\RunOnce";
    private const string RunOnceName = "SelfRemote-Hilfe";
    private const int LongestCommand = 260;
    private const uint Reboot = 2;
    private const uint PlannedByApplication = 0x80040001;
    private const uint AdjustPrivileges = 0x28;
    private const uint Enabled = 2;
    private static readonly TimeSpan GoodFor = TimeSpan.FromMinutes(30);

    /// Windows is going down. Then what was prepared has to stay.
    public static bool IsEnding { get; set; }

    private static string Folder
        => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "SelfRemote-Hilfe");
    private static string FilePath => Path.Combine(Folder, "return.bin");

    public static void Prepare(string secret)
    {
        string command = $"\"{Environment.ProcessPath}\" {StartWord}";
        if (command.Length > LongestCommand) throw new InvalidOperationException("The path is too long for Windows.");
        Directory.CreateDirectory(Folder);
        byte[] plain = Encoding.UTF8.GetBytes($"{DateTimeOffset.UtcNow.ToUnixTimeSeconds()}\n{secret}");
        try
        {
            File.WriteAllBytes(FilePath, ProtectedData.Protect(plain, null, DataProtectionScope.CurrentUser));
        }
        finally
        {
            CryptographicOperations.ZeroMemory(plain);
        }
        using var key = Registry.CurrentUser.CreateSubKey(RunOnceKey);
        key.SetValue(RunOnceName, command, RegistryValueKind.String);
    }

    /// The secret from before the restart, for one use only. Null when there is none or it is too old.
    public static string? Take()
    {
        try
        {
            if (!File.Exists(FilePath)) return null;
            byte[] hidden = File.ReadAllBytes(FilePath);
            Forget();
            string[] parts = Encoding.UTF8.GetString(ProtectedData.Unprotect(hidden, null, DataProtectionScope.CurrentUser)).Split('\n');
            if (parts.Length != 2 || !long.TryParse(parts[0], out long seconds)) return null;
            var age = DateTimeOffset.UtcNow - DateTimeOffset.FromUnixTimeSeconds(seconds);
            return age >= TimeSpan.Zero && age < GoodFor ? parts[1] : null;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or CryptographicException or ArgumentOutOfRangeException)
        {
            SessionLog.Shared.Problem(LogProblem.Restart, ex);
            return null;
        }
    }

    public static void Forget()
    {
        try
        {
            using (var key = Registry.CurrentUser.OpenSubKey(RunOnceKey, writable: true))
                key?.DeleteValue(RunOnceName, throwOnMissingValue: false);
            if (Directory.Exists(Folder)) Directory.Delete(Folder, recursive: true);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            SessionLog.Shared.Problem(LogProblem.Restart, ex);
        }
    }

    /// Without force: a program with unsaved work may still stop it, and the person decides.
    public static void RestartWindows()
    {
        if (!OpenProcessToken(GetCurrentProcess(), AdjustPrivileges, out IntPtr token)) throw new Win32Exception();
        try
        {
            var wish = new Privilege { Count = 1, Attributes = Enabled };
            if (!LookupPrivilegeValueW(null, "SeShutdownPrivilege", out wish.Id)
                || !AdjustTokenPrivileges(token, false, ref wish, 0, IntPtr.Zero, IntPtr.Zero)) throw new Win32Exception();
        }
        finally
        {
            CloseHandle(token);
        }
        if (!ExitWindowsEx(Reboot, PlannedByApplication)) throw new Win32Exception();
    }

    [StructLayout(LayoutKind.Sequential, Pack = 4)]
    private struct Privilege
    {
        public uint Count;
        public long Id;
        public uint Attributes;
    }

    [DllImport("kernel32.dll")]
    private static extern IntPtr GetCurrentProcess();

    [DllImport("kernel32.dll")]
    private static extern bool CloseHandle(IntPtr handle);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);

    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern bool LookupPrivilegeValueW(string? system, string name, out long id);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern bool AdjustTokenPrivileges(IntPtr token, bool disableAll, ref Privilege wish, uint size, IntPtr before, IntPtr needed);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool ExitWindowsEx(uint how, uint reason);
}
