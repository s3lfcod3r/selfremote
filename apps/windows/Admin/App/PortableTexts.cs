#if PORTABLE
using System.Globalization;
using System.Runtime.InteropServices;

// Own calls into Windows go to the system folder. The parts packed into this file are found anyway.
[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.System32)]

namespace SelfRemote.Hilfe;

/// What SystemLibraries says when it stops the portable admin program.
internal static class Texts
{
    private static bool IsGerman => CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "de";

    public static string ProgramName => "SelfRemote Admin";

    public static string NoServer => IsGerman
        ? "Dieses Programm weiß nicht, zu welchem Server es gehört. Lade es noch einmal in der Web-Oberfläche deines Servers herunter."
        : "This program does not know which server it belongs to. Download it again from the web interface of your server.";

    public static string ForeignFile => IsGerman
        ? "Neben dem Programm liegt die Datei „BCrypt.dll“. Sie gehört nicht dazu und könnte schädlich sein. Verschiebe SelfRemote Admin in einen leeren Ordner und öffne es dort."
        : "There is a file called “BCrypt.dll” next to the program. It does not belong to it and could be harmful. Move SelfRemote Admin to an empty folder and open it there.";
}
#endif
