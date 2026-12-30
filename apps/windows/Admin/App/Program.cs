using System;
using System.IO;
using System.Linq;

namespace SelfRemote.App;

using SelfRemote.Service;
using SelfRemote.Shared;

/// <summary>
/// Custom unified entry point for <c>SelfRemote-Admin.exe</c> supporting:
/// <list type="bullet">
///   <item><description><c>--service</c>: Session 0 Windows Service supervisor (<c>LocalSystem</c>).</description></item>
///   <item><description><c>--service-host</c>: Session 1 headless <c>SYSTEM</c> Host worker with <c>Winlogon</c>/UAC desktop access.</description></item>
///   <item><description><c>--install-service</c> / <c>--uninstall-service</c> / <c>--start-service</c> / <c>--stop-service</c>: SCM management CLI.</description></item>
///   <item><description>Default (no service flags): Standard interactive WPF GUI application.</description></item>
/// </list>
/// </summary>
public static class Program
{
    [STAThread]
    public static int Main(string[] args)
    {
#if ANY_SERVER
        // One computer can only have one service, and it belongs to the installed program.
        if (SelfRemote.Hilfe.ServerBlock.Apply() is not { } server)
        {
            System.Windows.MessageBox.Show(SelfRemote.Hilfe.Texts.NoServer, SelfRemote.Hilfe.Texts.ProgramName);
            return 1;
        }
        AppNames.Server = server.Authority;
        string cacheDir = Path.Combine(AppNames.RoamingDir, "cache");
        Directory.CreateDirectory(cacheDir);
        SelfRemoteBridge.SetGlobalAppDirs(AppNames.RoamingDir, cacheDir);
#else
        if (HasFlag(args, "--service"))
            return SelfRemoteWindowsService.RunServiceDispatcher();

        if (HasFlag(args, "--service-host"))
            return ServiceHostWorker.Run(args);

        if (HasFlag(args, "--install-service"))
            return WindowsServiceManager.RunCliInstall(args);

        if (HasFlag(args, "--uninstall-service"))
            return WindowsServiceManager.RunCliUninstall();

        if (HasFlag(args, "--stop-service"))
            return WindowsServiceManager.RunCliStop();

        if (HasFlag(args, "--start-service"))
            return WindowsServiceManager.RunCliStart();
#endif

        var app = new SelfRemoteApplication();
        app.InitializeComponent();
        return app.Run();
    }

    private static bool HasFlag(string[] args, string flag)
        => args.Any(a => string.Equals(a, flag, StringComparison.OrdinalIgnoreCase));
}
