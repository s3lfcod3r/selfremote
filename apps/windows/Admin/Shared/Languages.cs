using System.Globalization;
using System.IO;

namespace SelfRemote.Shared;

/// The languages of both programs for Windows. Every text is written in German and English in the code. The others
/// stand in languages/*.tsv, found by exactly these two texts. English is used where Windows speaks another language.
internal static class Languages
{
    private static readonly string[] Columns = ["en", "de", "fr", "it", "es", "pt", "nl", "pl", "cs", "da", "sv", "fi"];
    private static readonly Dictionary<string, Dictionary<(string, string), string>> Loaded = [];

    /// The language of Windows if it exists here, otherwise English.
    public static string System
    {
        get
        {
            string code = CultureInfo.CurrentUICulture.TwoLetterISOLanguageName.ToLowerInvariant();
            return Columns.Contains(code) ? code : "en";
        }
    }

    public static string Pick(string german, string english) => Pick(System, german, english);

    public static string Pick(string code, string german, string english) => code switch
    {
        "de" => german,
        "en" => english,
        _ => Table(code).GetValueOrDefault((english, german), english)
    };

    /// For messages of the core, whose English stands elsewhere. Nothing if the list does not know the text.
    public static string? FromGerman(string code, string german)
        => Table(code).FirstOrDefault(row => row.Key.Item2 == german).Value;

    /// The values go into {0}, {1} …
    public static string Fill(string german, string english, params object[] values)
        => string.Format(CultureInfo.InvariantCulture, Pick(german, english), values);

    private static Dictionary<(string, string), string> Table(string code)
    {
        lock (Loaded)
        {
            if (Loaded.TryGetValue(code, out var known)) return known;
            var table = new Dictionary<(string, string), string>();
            int column = Array.IndexOf(Columns, code);
            using Stream? list = typeof(Languages).Assembly.GetManifestResourceStream("languages.tsv");
            if (list is not null && column > 1)
            {
                using var reader = new StreamReader(list);
                reader.ReadLine();
                while (reader.ReadLine() is { } line)
                {
                    string[] cells = line.Split('\t');
                    if (cells.Length == Columns.Length) table[(Plain(cells[0]), Plain(cells[1]))] = Plain(cells[column]);
                }
            }
            return Loaded[code] = table;
        }
    }

    private static string Plain(string cell)
        => cell.Contains('\\') ? cell.Replace("\\n", "\n").Replace("\\t", "\t").Replace("\\\\", "\\") : cell;
}
