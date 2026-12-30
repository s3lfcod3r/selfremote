using System.IO;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace SelfRemote.Hilfe;

/// Keeps foreign libraries out. The program lies in a download folder, where a file such as
/// uxtheme.dll could come from anybody. By default .NET looks next to the program first.
internal static class SystemLibraries
{
    private const uint SearchSystem32Only = 0x800;
    private const uint IconWarning = 0x30;
    private const int ForeignFileExitCode = 3;

    /// Folders with the libraries packed into this program, never the folder of the program itself.
    private static readonly string[] PackedFolders = FindPackedFolders();

    /// Runs before anything else in this program, even before Main.
    [ModuleInitializer]
    internal static void Protect()
    {
        SetDefaultDllDirectories(SearchSystem32Only);
        RefuseForeignBCrypt();
        AppDomain.CurrentDomain.AssemblyLoad += (_, loaded) => Guard(loaded.LoadedAssembly);
        foreach (Assembly assembly in AppDomain.CurrentDomain.GetAssemblies()) Guard(assembly);
    }

    /// .NET takes random numbers from BCrypt.dll and always looks next to the program first.
    /// This cannot be redirected, so the program does not start beside such a file.
    private static void RefuseForeignBCrypt()
    {
        string folder = Path.GetDirectoryName(Environment.ProcessPath) ?? "";
        if (File.Exists(Path.Combine(folder, "BCrypt.dll")))
        {
            MessageBoxW(IntPtr.Zero, Texts.ForeignFile, Texts.ProgramName, IconWarning);
            Environment.Exit(ForeignFileExitCode);
        }
        // Loads the real one now. .NET keeps it, so a file that appears later has no effect.
        _ = HashCode.Combine(0);
    }

    private static void Guard(Assembly assembly)
    {
        try { NativeLibrary.SetDllImportResolver(assembly, Resolve); }
        catch (Exception ex) when (ex is InvalidOperationException or ArgumentException)
        {
            // Already guarded, or an assembly made at run time that has no libraries.
        }
    }

    private static IntPtr Resolve(string name, Assembly assembly, DllImportSearchPath? search)
    {
        if (Path.GetFileName(name) != name) return IntPtr.Zero;
        string file = name.EndsWith(".dll", StringComparison.OrdinalIgnoreCase) ? name : name + ".dll";
        foreach (string folder in PackedFolders.Prepend(Environment.SystemDirectory))
        {
            string path = Path.Combine(folder, file);
            if (File.Exists(path) && NativeLibrary.TryLoad(path, out IntPtr handle)) return handle;
        }
        return IntPtr.Zero;
    }

    private static string[] FindPackedFolders()
    {
        string own = Path.GetDirectoryName(Environment.ProcessPath) ?? "";
        string all = AppContext.GetData("NATIVE_DLL_SEARCH_DIRECTORIES") as string ?? "";
        return all.Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries)
            .Append(AppContext.BaseDirectory)
            .Select(Path.TrimEndingDirectorySeparator)
            .Where(folder => !folder.Equals(Path.TrimEndingDirectorySeparator(own), StringComparison.OrdinalIgnoreCase))
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .ToArray();
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool SetDefaultDllDirectories(uint flags);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int MessageBoxW(IntPtr owner, string text, string title, uint type);
}
