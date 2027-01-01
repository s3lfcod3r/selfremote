using System.Globalization;
using System.IO;
using System.Runtime.CompilerServices;
using System.Security.AccessControl;
using System.Security.Cryptography;
using System.Security.Principal;
using Microsoft.Win32;
using static SelfRemote.Hilfe.Rights.RightsNative;

namespace SelfRemote.Hilfe.Rights;

/// The three steps to administrator rights, each a start of this same file:
///   1. Setup:   started through the question of Windows. Copies the program to a folder only administrators
///               can write to, and starts a service from there. Ends at once.
///   2. Service: starts the agent on the desktop of the person and ends with it. Removes the folder.
///   3. Agent:   fetches pictures and passes on mouse and keyboard, for the help program only.
/// Windows forgets the service as soon as it stops: it is marked for deletion right after its start.
internal static class RightsSetup
{
    internal const string SetupWord = "--rechte-einrichten";
    internal const string ServiceWord = "--rechte-dienst";
    internal const string AgentWord = "--rechte-agent";
    internal const string FolderPrefix = "SelfRemote-Hilfe-";
    private const string FileName = "SelfRemote-Hilfe.exe";
    private const string LibraryFolder = "lib";
    private const int NameBytes = 16;
    private const int Failed = 1;

    internal static string ParentFolder => Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);

    public static bool IsMeant(string[] args) => args.Length == 3 && args[0] is SetupWord or ServiceWord or AgentWord;

    /// Runs before the window exists. In the first step nothing may load a library packed into this file,
    /// because those lie in a folder that any program of the person can write to.
    [MethodImpl(MethodImplOptions.NoInlining)]
    public static int Run(string[] args)
    {
        if (!uint.TryParse(args[1], NumberStyles.None, CultureInfo.InvariantCulture, out uint helper) || !IsPipeName(args[2])) return Failed;
        try
        {
            switch (args[0])
            {
                case SetupWord: SetUp(helper, args[2]); return 0;
                case ServiceWord: return RightsService.Run(helper, args[2]);
                default: return RightsAgent.Run(helper, args[2]);
            }
        }
        catch (Exception ex) when (ex is System.ComponentModel.Win32Exception or IOException or UnauthorizedAccessException or InvalidOperationException)
        {
            return Failed;
        }
    }

    internal static string NewName() => Convert.ToHexStringLower(RandomNumberGenerator.GetBytes(NameBytes));

    private static bool IsPipeName(string name) => name.Length == NameBytes * 2 && name.All(char.IsAsciiHexDigitLower);

    private static void SetUp(uint helper, string pipe)
    {
        RemoveLeftovers();
        string name = FolderPrefix + NewName()[..12];
        string folder = Path.Combine(ParentFolder, name);
        CreateSafeFolder(folder);
        try
        {
            string program = Path.Combine(folder, FileName);
            File.Copy(Environment.ProcessPath!, program);
            StartService(name, $"\"{program}\" {ServiceWord} {helper.ToString(CultureInfo.InvariantCulture)} {pipe}", Path.Combine(folder, LibraryFolder));
        }
        catch
        {
            Directory.Delete(folder, recursive: true);
            throw;
        }
    }

    /// Only the system and administrators get in, whatever the folder above allows.
    private static void CreateSafeFolder(string folder)
    {
        var security = new DirectorySecurity();
        security.SetAccessRuleProtection(isProtected: true, preserveInheritance: false);
        foreach (var who in new[] { WellKnownSidType.LocalSystemSid, WellKnownSidType.BuiltinAdministratorsSid })
        {
            security.AddAccessRule(new FileSystemAccessRule(new SecurityIdentifier(who, null), FileSystemRights.FullControl,
                InheritanceFlags.ContainerInherit | InheritanceFlags.ObjectInherit, PropagationFlags.None, AccessControlType.Allow));
        }
        security.SetOwner(new SecurityIdentifier(WellKnownSidType.BuiltinAdministratorsSid, null));
        security.CreateDirectory(folder);
    }

    private static void StartService(string name, string command, string libraries)
    {
        IntPtr manager = OpenSCManagerW(null, null, ManageServices);
        if (manager == IntPtr.Zero) throw LastError();
        IntPtr service = IntPtr.Zero;
        try
        {
            service = CreateServiceW(manager, name, "SelfRemote Hilfe", StartAndDelete, OwnProcess, StartOnDemand, IgnoreErrors,
                command, null, IntPtr.Zero, null, null, null);
            if (service == IntPtr.Zero) throw LastError();
            // .NET unpacks its libraries there instead of a folder for temporary files.
            using (var key = Registry.LocalMachine.OpenSubKey($@"SYSTEM\CurrentControlSet\Services\{name}", writable: true))
            {
                if (key == null) throw new InvalidOperationException("The service has no key.");
                key.SetValue("Environment", new[] { $"DOTNET_BUNDLE_EXTRACT_BASE_DIR={libraries}" }, RegistryValueKind.MultiString);
            }
            if (!StartServiceW(service, 0, IntPtr.Zero)) throw LastError();
        }
        finally
        {
            if (service != IntPtr.Zero)
            {
                DeleteService(service);
                CloseServiceHandle(service);
            }
            CloseServiceHandle(manager);
        }
    }

    /// Left over when the computer was switched off in between. Folders in use cannot be removed and stay.
    private static void RemoveLeftovers()
    {
        foreach (string old in Directory.EnumerateDirectories(ParentFolder, FolderPrefix + "*"))
        {
            try { Directory.Delete(old, recursive: true); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
        }
    }
}
