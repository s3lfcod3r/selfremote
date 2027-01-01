using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Windows;
using SelfRemote.Shared;

// Own calls into Windows go to the system folder. The parts packed into this file are found anyway.
[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.System32)]

namespace SelfRemote.Hilfe;

public static class Program
{
    private const string InstanceName = "SelfRemote.Hilfe.Instance";
    private const string AppModelId = "SelfCoder.SelfRemote.Hilfe";

    [STAThread]
    public static int Main(string[] args)
        => Rights.RightsSetup.IsMeant(args) ? Rights.RightsSetup.Run(args) : RunWindow(args);

    /// Apart from Main, so that nothing of the window is touched on the way to administrator rights.
    [MethodImpl(MethodImplOptions.NoInlining)]
    private static int RunWindow(string[] args)
    {
#if PICTURES
        if (args.Length == 2 && args[0] == "--probe") return Probe.Run(args[1]);
#endif
        using var instance = new Mutex(initiallyOwned: true, InstanceName, out bool first);
        if (!first)
        {
            BringOtherToFront();
            return 0;
        }

#if PICTURES
        // The pictures are in German unless another language is named.
        Thread.CurrentThread.CurrentUICulture = System.Globalization.CultureInfo.GetCultureInfo(args.Length == 3 ? args[2] : "de-DE");
#endif
        Win32Interop.SetCurrentProcessExplicitAppUserModelID(AppModelId);
        var app = new System.Windows.Application { ShutdownMode = ShutdownMode.OnMainWindowClose };
        app.Resources.MergedDictionaries.Add(new ResourceDictionary { Source = new Uri("pack://application:,,,/Style.xaml") });
        ThemeManager.Initialize("system");

#if PICTURES
        if (args.Length is 2 or 3 && args[0] == "--pictures") return Pictures.WriteAll(app, args[1]);
#endif

        LogFile.OfferAfterCrash();
        SessionLog.Shared.Note(LogWord.Start);
        WorkFolder.Create();
        try
        {
            SelfRemoteBridge.SetGlobalAppDirs(WorkFolder.FullPath, WorkFolder.FullPath);
#if ANY_SERVER
            if (ServerBlock.Apply() is not { } server)
            {
                System.Windows.MessageBox.Show(Texts.NoServer, Texts.ProgramName, MessageBoxButton.OK, MessageBoxImage.Information);
                return 1;
            }
            var window = new HelpWindow(server.Host);
#else
            var window = new HelpWindow();
#endif
            // Whatever a restart left behind is used now or never.
            string? returnSecret = HelpReturn.Take();
            if (!args.Contains(HelpReturn.StartWord)) returnSecret = null;
            using var controller = new HelpController(window, returnSecret);
            app.SessionEnding += (_, _) => HelpReturn.IsEnding = true;
            LogFile.CutOff = controller.CutOff;
            window.Loaded += (_, _) => controller.Start();
            return app.Run(window);
        }
        finally
        {
            if (!HelpReturn.IsEnding) HelpReturn.Forget();
            WorkFolder.Delete();
        }
    }

    private static void BringOtherToFront()
    {
        IntPtr other = FindWindow(null, Texts.ProgramName);
        if (other == IntPtr.Zero) return;
        ShowWindow(other, 9 /* restore */);
        SetForegroundWindow(other);
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr FindWindow(string? className, string title);

    [DllImport("user32.dll")]
    private static extern bool ShowWindow(IntPtr window, int command);

    [DllImport("user32.dll")]
    private static extern bool SetForegroundWindow(IntPtr window);
}
