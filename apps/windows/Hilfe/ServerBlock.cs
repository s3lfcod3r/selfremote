#if ANY_SERVER
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

namespace SelfRemote.Hilfe;

/// The last bytes of this file. Empty after building; the server a person downloads the program
/// from writes its address and public key there (container/src/server-block.js).
internal static class ServerBlock
{
    private const int Length = 512;
    private const string Mark = "SELFREMOTE-SERVER-1\n";

    /// Hands the server to the core and returns its address, or null when there is none.
    public static Uri? Apply()
    {
        if (Read() is not [var address, var root, ..]) return null;
        if (selfremote_help_set_server(address, root) == 0) return null;
        return new Uri(address);
    }

    private static string[]? Read()
    {
        try
        {
            using var file = new FileStream(Environment.ProcessPath!, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            if (file.Length < Length) return null;
            file.Seek(-Length, SeekOrigin.End);
            var bytes = new byte[Length];
            file.ReadExactly(bytes);
            string text = Encoding.ASCII.GetString(bytes);
            return text.StartsWith(Mark, StringComparison.Ordinal) ? text[Mark.Length..].Split('\n') : null;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            return null;
        }
    }

    [DllImport("selfremote_core", CallingConvention = CallingConvention.Cdecl)]
    private static extern byte selfremote_help_set_server(
        [MarshalAs(UnmanagedType.LPUTF8Str)] string address, [MarshalAs(UnmanagedType.LPUTF8Str)] string root);
}
#endif
