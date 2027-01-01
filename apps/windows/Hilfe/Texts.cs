using System.Globalization;

namespace SelfRemote.Hilfe;

/// German on German computers, English everywhere else.
internal static class Texts
{
    private static readonly bool German =
        CultureInfo.CurrentUICulture.TwoLetterISOLanguageName.Equals("de", StringComparison.OrdinalIgnoreCase);

    private static string Pick(string german, string english) => German ? german : english;

    public static string ProgramName => Pick("SelfRemote Hilfe", "SelfRemote Help");
    public static string Version { get; } = typeof(Texts).Assembly.GetName().Version?.ToString(3) ?? "";
    public static string Minimize => Pick("Minimieren", "Minimize");
    public static string Close => Pick("Schließen", "Close");

    public static string HelpFrom => Pick("Hilfe über", "Help through");
    public static string NoServer => Pick(
        "Dieses Programm weiß nicht, zu wem es gehört. Lade es noch einmal von der Seite herunter, die dir die helfende Person genannt hat.",
        "This program does not know who it belongs to. Download it again from the page the person helping you told you about.");

    public static string SaveLog => Pick("Protokoll speichern", "Save log");
    public static string LogSaved(string name) => Pick(
        $"Gespeichert auf dem Desktop: {name}. Du kannst die Datei deinem Helfer schicken. Bildschirminhalte, Passwörter und Dateinamen stehen nicht darin.",
        $"Saved on the desktop: {name}. You can send the file to the person helping you. It contains no screen contents, passwords or file names.");
    public static string LogFailed => Pick("Das Protokoll ließ sich nicht speichern.", "The log could not be saved.");
    public static string Crashed => Pick(
        "Das Programm ist auf einen Fehler gestoßen und wird beendet. Niemand hat mehr Zugriff. Soll ein Protokoll auf dem Desktop gespeichert werden, das du deinem Helfer schicken kannst?",
        "The program ran into an error and will close. Nobody has access any more. Should a log be saved on the desktop that you can send to the person helping you?");

    public static string YourNumber => Pick("Deine Nummer", "Your number");
    public static string Trust => Pick(
        "Gib die Nummer nur jemandem, den du kennst und dem du vertraust.",
        "Only give this number to someone you know and trust.");
    public static string TrustText => Pick(
        "Microsoft, deine Bank oder die Polizei rufen nie an, um auf deinen Computer zu kommen.",
        "Microsoft, your bank or the police never call you to get into your computer.");
    public static string CopyNumber => Pick("Nummer kopieren", "Copy number");
    public static string Copied => Pick("Kopiert", "Copied");
    public static string FetchingNumber => Pick("Deine Nummer wird geholt …", "Getting your number …");
    public static string Ready => Pick(
        "Bereit. Lies die Nummer am Telefon vor. Eine Verbindung gibt es erst, wenn du sie erlaubst. Schließt du das Fenster, ist alles aus.",
        "Ready. Read the number out on the phone. Nobody can connect until you allow it. Closing this window ends everything.");

    public static string AskTitle => Pick("Fernhilfe erlauben?", "Allow remote help?");
    public static string AskText => Pick(
        "Sprichst du gerade mit der Person, die dir helfen soll? Nur dann erlauben.",
        "Are you talking to the person who is meant to help you right now? Only then allow it.");
    public static string Control => Pick("Sehen und steuern", "View and control");
    public static string ControlText => Pick("Maus und Tastatur sind freigegeben. Für Dateien wirst du extra gefragt.", "Mouse and keyboard are shared. You will be asked separately about files.");
    public static string ViewOnly => Pick("Nur zusehen", "View only");
    public static string ViewOnlyText => Pick("Nur der Bildschirm ist zu sehen", "Only the screen can be seen");
    public static string Decline => Pick("Ablehnen", "Decline");
    public static string Allow => Pick("Erlauben", "Allow");

    public static string Running => Pick("Fernhilfe läuft", "Remote help is running");
    public static string Interrupted => Pick("Kurz unterbrochen", "Interrupted");
    public static string InterruptedText => Pick(
        "Dieselbe Person kann noch zwei Minuten lang zurückkommen. Mit „Beenden“ verhinderst du das.",
        "The same person can come back for two more minutes. Choose “End” to prevent that.");
    public static string End => Pick("Beenden", "End");
    public static string Fold => Pick("Kleiner machen", "Make smaller");
    public static string Unfold => Pick("Größer machen", "Make bigger");
    public static string Move => Pick("Zum Verschieben ziehen", "Drag to move");
    public static string ShareInput => Pick("Maus und Tastatur freigeben", "Share mouse and keyboard");
    public static string Microphone => Pick("Mein Mikrofon einschalten", "Switch on my microphone");
    public static string MicrophoneOn => Pick("Die andere Person hört dich", "The other person hears you");
    public static string MicrophoneMissing => Pick(
        "Es wurde kein Mikrofon gefunden, oder Windows erlaubt es nicht.",
        "There is no microphone, or Windows does not allow it.");
    public static string SomebodyTalks => Pick(
        "Die andere Person spricht mit dir. Schalte dein Mikrofon ein, um zu antworten.",
        "The other person is talking to you. Switch on your microphone to answer.");
    public static string AskFiles => Pick("Zugriff auf deine Dateien erlauben?", "Allow access to your files?");
    public static string AskFilesText => Pick(
        "Die andere Person kann dann Dateien ansehen, kopieren, ändern und löschen. Solange du hier nicht antwortest, reagieren ihre Maus und Tastatur nicht.",
        "The other person can then view, copy, change and delete files. Until you answer, their mouse and keyboard do nothing.");
    public static string AskTerminal => Pick("Befehlszeile erlauben?", "Allow the command line?");
    public static string AskTerminalText => Pick(
        "Damit kann die andere Person Befehle ausführen und alles an diesem Computer ändern. Solange du hier nicht antwortest, reagieren ihre Maus und Tastatur nicht.",
        "With it the other person can run commands and change anything on this computer. Until you answer, their mouse and keyboard do nothing.");
    public static string AskInfo => Pick("Angaben zu diesem Computer zeigen?", "Show facts about this computer?");
    public static string AskInfoText => Pick(
        "Die andere Person sieht dann das System, den Arbeitsspeicher und wie voll die Laufwerke sind. Deine Dateien sieht sie dadurch nicht.",
        "The other person then sees the system, the memory and how full the drives are. This does not show your files.");
    public static string AskRestart => Pick("Diesen Computer neu starten?", "Restart this computer?");
    public static string AskRestartText => Pick(
        "Speichere bitte vorher alles. Nach dem Anmelden öffnet sich dieses Programm einmal von selbst und fragt dich wieder.",
        "Please save everything first. After you sign in, this program opens once by itself and asks you again.");
    public static string AskRights => Pick("Admin-Rechte erlauben?", "Allow administrator rights?");
    public static string AskRightsText => Pick(
        "Die andere Person kann dann auch Abfragen von Windows und Programme mit Admin-Rechten bedienen. Windows fragt dich danach noch einmal. Mit dem Ende der Fernhilfe ist es vorbei.",
        "The other person can then also use questions of Windows and programs with administrator rights. Windows will ask you once more. It ends together with the remote help.");
    public static string RightsAllowed => Pick("Admin-Rechte sind freigegeben", "Administrator rights are shared");
    public static string RightsAsking => Pick("Windows fragt dich gleich nach deiner Zustimmung", "Windows is about to ask for your consent");
    public static string Messages => Pick("Nachrichten", "Messages");
    public static string NewMessage => Pick("Neue Nachricht", "New message");
    public static string YourMessage => Pick("Deine Nachricht", "Your message");
    public static string Send => Pick("Senden", "Send");
    public static string Back => Pick(
        "Der Computer wurde neu gestartet. Sobald sich die andere Person wieder meldet, wirst du gefragt. Schließt du das Fenster, ist alles aus.",
        "The computer was restarted. As soon as the other person is back, you will be asked. Closing this window ends everything.");
    public static string Block => Pick("Sperren", "Block");
    public static string FilesAllowed => Pick("Deine Dateien sind freigegeben", "Your files are shared");
    public static string TerminalAllowed => Pick("Die Befehlszeile ist freigegeben", "The command line is shared");
    public static string FilesOpen => Pick("Deine Dateien sind gerade geöffnet", "Your files are open right now");
    public static string TerminalOpen => Pick("Die Befehlszeile wird gerade benutzt", "The command line is in use right now");

    public static string Ended => Pick("Verbindung beendet", "Connection ended");
    public static string Declined => Pick("Anfrage abgelehnt", "Request declined");
    public static string EndedText => Pick(
        "Niemand hat mehr Zugriff auf deinen Computer. Die alte Nummer gilt nicht mehr.",
        "Nobody has access to your computer any more. The old number no longer works.");
    public static string Free => Pick("SelfRemote ist kostenlos und ohne Werbung.", "SelfRemote is free and has no ads.");
    public static string Coffee => Pick("Mit einem Kaffee unterstützen", "Support it with a coffee");
    public static string NewNumber => Pick("Neue Nummer anzeigen", "Show a new number");

    public static string Offline => Pick("Kein Internet", "No internet");
    public static string OfflineText => Pick(
        "Prüfe dein WLAN oder Netzwerkkabel. Deine Nummer erscheint, sobald die Verbindung wieder da ist.",
        "Check your Wi-Fi or network cable. Your number appears as soon as the connection is back.");
    public static string Refused => Pick("Gerade keine Nummer möglich", "No number available right now");
    public static string RefusedText => Pick(
        "Der Dienst antwortet, vergibt aber gerade keine Nummer. Versuche es in ein paar Minuten noch einmal.",
        "The service responds but is not handing out numbers right now. Try again in a few minutes.");
    public static string TryAgain => Pick("Noch einmal versuchen", "Try again");

    public static string ForeignFile => Pick(
        "Neben dem Programm liegt die Datei „BCrypt.dll“. Sie gehört nicht dazu und könnte schädlich sein. Verschiebe SelfRemote Hilfe in einen leeren Ordner und öffne es dort.",
        "There is a file called “BCrypt.dll” next to the program. It does not belong to it and could be harmful. Move SelfRemote Help to an empty folder and open it there.");

    public static string StartFailed => Pick(
        "SelfRemote Hilfe konnte nicht starten. Lade das Programm neu herunter und öffne es noch einmal.",
        "SelfRemote Help could not start. Download the program again and open it once more.");
}
