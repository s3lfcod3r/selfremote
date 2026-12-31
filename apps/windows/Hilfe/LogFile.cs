using System.IO;
using System.Windows;
using SelfRemote.Shared;

namespace SelfRemote.Hilfe;

/// Writes the log to the desktop, where everybody finds it. No dialog: it would block "End" during a session.
internal static class LogFile
{
    private const string Program = "help-windows";

    /// The name of the file, or null when no folder takes it.
    public static string? Save()
    {
        string name = SessionLog.Shared.FileName(Program);
        string text = SessionLog.Shared.Text(Program, Texts.Version);
        foreach (var place in new[] { Environment.SpecialFolder.DesktopDirectory, Environment.SpecialFolder.MyDocuments })
        {
            string folder = Environment.GetFolderPath(place);
            if (folder.Length == 0) continue;
            try
            {
                File.WriteAllText(Path.Combine(folder, name), text);
                return name;
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                SessionLog.Shared.Problem(LogProblem.Files, ex);
            }
        }
        return null;
    }

    /// Cuts the line before the question: the text promises that nobody has access any more.
    public static Action? CutOff { get; set; }

    /// Nobody could press the button any more after a crash.
    public static void OfferAfterCrash()
    {
        int hasAsked = 0;
        AppDomain.CurrentDomain.UnhandledException += (_, e) =>
        {
            if (e.ExceptionObject is not Exception cause || Interlocked.Exchange(ref hasAsked, 1) != 0) return;
            SessionLog.Shared.Crash(cause);
            CutOff?.Invoke();
            var answer = System.Windows.MessageBox.Show(Texts.Crashed, Texts.ProgramName, MessageBoxButton.YesNo, MessageBoxImage.Error);
            if (answer != MessageBoxResult.Yes) return;
            System.Windows.MessageBox.Show(Save() is { } name ? Texts.LogSaved(name) : Texts.LogFailed, Texts.ProgramName);
        };
    }
}
