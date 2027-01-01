using System.IO;
using System.Runtime.InteropServices;

// Stand-ins for parts of the main app, so that this program leaves nothing behind on the computer.

namespace SelfRemote.Shared
{
    /// Same calls as the main app, but messages may contain window titles. Only the kind of a problem is kept.
    public sealed class SelfRemoteLogger
    {
        public static SelfRemoteLogger Shared { get; } = new();

        public void Debug(string category, string message) => Write(category, message);
        public void Info(string category, string message) => Write(category, message);
        public void Warn(string category, string message) => Problem(category, message);
        public void Error(string category, string message) => Problem(category, message);

        private static void Problem(string category, string message)
        {
            SessionLog.Shared.Problem(KnownProblems.From(category, message));
            Write(category, message);
        }

        private static void Write(string category, string message)
            => System.Diagnostics.Debug.WriteLine($"[{category}] {message}");
    }

    public sealed unsafe partial class SelfRemoteBridge
    {
        private const string HelpDll = "selfremote_core";

        [DllImport(HelpDll, CallingConvention = CallingConvention.Cdecl)]
        private static extern IntPtr selfremote_help_runtime_create();

        [DllImport(HelpDll, CallingConvention = CallingConvention.Cdecl)]
        private static extern ulong selfremote_help_status(IntPtr rt);

        [DllImport(HelpDll, CallingConvention = CallingConvention.Cdecl)]
        private static extern int selfremote_help_answer(IntPtr rt, uint requestId, byte answer);

        [DllImport(HelpDll, CallingConvention = CallingConvention.Cdecl)]
        private static extern int selfremote_help_set_control(IntPtr rt, [MarshalAs(UnmanagedType.I1)] bool allowed);

        [DllImport(HelpDll, CallingConvention = CallingConvention.Cdecl)]
        private static extern int selfremote_help_set_tool(IntPtr rt, byte tool, [MarshalAs(UnmanagedType.I1)] bool allowed);

        [DllImport(HelpDll, CallingConvention = CallingConvention.Cdecl)]
        private static extern IntPtr selfremote_help_prepare_return();

        [DllImport(HelpDll, CallingConvention = CallingConvention.Cdecl)]
        private static extern IntPtr selfremote_help_runtime_return(byte* secret);

        private static IntPtr CreateHelpRuntime(string? returnSecret)
        {
            if (returnSecret == null) return selfremote_help_runtime_create();
            fixed (byte* secret = ToNullTerminatedUtf8(returnSecret))
                return selfremote_help_runtime_return(secret);
        }

        /// What this computer needs to be reached once more after a restart.
        internal (string Secret, string Number)? HelpPrepareReturn()
        {
            IntPtr text = selfremote_help_prepare_return();
            if (text == IntPtr.Zero) return null;
            try
            {
                using var json = System.Text.Json.JsonDocument.Parse(Marshal.PtrToStringUTF8(text) ?? "{}");
                string secret = json.RootElement.GetProperty("secret").GetString() ?? "";
                string number = json.RootElement.GetProperty("number").GetString() ?? "";
                return secret.Length > 0 && number.Length == 9 ? (secret, number) : null;
            }
            finally
            {
                SelfRemoteNativeMethods.selfremote_free_string(text);
            }
        }

        internal ulong HelpStatus() => _runtime == IntPtr.Zero ? 3UL : selfremote_help_status(_runtime);

        internal bool HelpAnswer(uint requestId, byte answer)
            => _runtime != IntPtr.Zero && selfremote_help_answer(_runtime, requestId, answer) == 0;

        internal bool HelpSetControl(bool allowed)
            => _runtime != IntPtr.Zero && selfremote_help_set_control(_runtime, allowed) == 0;

        internal bool HelpSetTool(byte tool, bool allowed)
            => _runtime != IntPtr.Zero && selfremote_help_set_tool(_runtime, tool, allowed) == 0;
    }
}

namespace SelfRemote.Service
{
    /// The main app keeps service files here; this program only has its throwaway folder.
    internal static class SelfRemoteServiceConstants
    {
        public static string ProgramDataConfigDir => SelfRemote.Hilfe.WorkFolder.FullPath;
    }
}

namespace SelfRemote.Hilfe
{
    /// Received clipboard files land here. The folder goes away with the program.
    internal static class WorkFolder
    {
        private const string Prefix = "SelfRemote-Hilfe-";

        public static string FullPath { get; } = Path.Combine(Path.GetTempPath(), Prefix + Guid.NewGuid().ToString("N"));

        public static void Create()
        {
            // Left over when the computer was switched off during a session.
            // Only one instance runs at a time, so none of them is in use.
            foreach (string old in Directory.EnumerateDirectories(Path.GetTempPath(), Prefix + "*"))
                Remove(old);
            Directory.CreateDirectory(FullPath);
        }

        public static void Delete() => Remove(FullPath);

        private static void Remove(string folder)
        {
            try
            {
                if (Directory.Exists(folder)) Directory.Delete(folder, recursive: true);
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                SelfRemote.Shared.SelfRemoteLogger.Shared.Warn("FILES", ex.Message);
            }
        }
    }
}
