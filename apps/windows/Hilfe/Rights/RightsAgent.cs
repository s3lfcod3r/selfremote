using System.IO;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text.Json;
using SelfRemote.Host;
using SelfRemote.Shared;
using static SelfRemote.Hilfe.Rights.RightsNative;

namespace SelfRemote.Hilfe.Rights;

/// Third step: runs as the system on the desktop of the person, so that it also sees and reaches the
/// questions of Windows and programs of administrators. It knows pictures, mouse and keyboard and nothing else.
internal static class RightsAgent
{
    private const int ConnectPatienceMs = 20_000;

    public static int Run(uint helper, string name)
    {
        using var identity = WindowsIdentity.GetCurrent();
        if (!identity.IsSystem) return 1;
        try
        {
            using var pictures = Connect(RightsWire.Pictures(name), helper);
            using var input = Connect(RightsWire.Input(name), helper);
            var serving = new Thread(() => ServePictures(pictures, helper)) { IsBackground = true, Name = "SelfRemote pictures" };
            serving.Start();
            ServeInput(input);
            return 0;
        }
        catch (Exception ex) when (ex is IOException or TimeoutException or UnauthorizedAccessException or InvalidDataException or JsonException)
        {
            return 1;
        }
    }

    private static NamedPipeClientStream Connect(string name, uint helper)
    {
        // The other side learns who this is, but cannot act in its name.
        var pipe = new NamedPipeClientStream(".", name, PipeDirection.InOut, PipeOptions.Asynchronous, TokenImpersonationLevel.Identification);
        pipe.Connect(ConnectPatienceMs);
        if (GetNamedPipeServerProcessId(pipe.SafePipeHandle, out uint server) && server == helper)
        {
            pipe.WriteByte(1);
            return pipe;
        }
        pipe.Dispose();
        throw new IOException("The pipe belongs to another program.");
    }

    private static void ServeInput(NamedPipeClientStream pipe)
    {
        using var injector = new InputInjector { IsCurrentProcessAdmin = true, IsRunningAsSystem = true, SilentMode = false, HoverCursorSync = true };
        var writing = new object();
        injector.OnCursorKindChanged = kind =>
        {
            try { lock (writing) RightsWire.WriteMessage(pipe, InputKind.Cursor, kind); }
            catch (Exception ex) when (ex is IOException or ObjectDisposedException) { }
        };
        while (true)
        {
            InputKind kind;
            byte[] json;
            try { (kind, json) = RightsWire.ReadMessage(pipe); }
            catch (EndOfStreamException) { return; }
            if (kind == InputKind.Screen && JsonSerializer.Deserialize<ScreenArea>(json) is { } screen) injector.Screen = screen;
            else if (kind == InputKind.Event && JsonSerializer.Deserialize<ControlEventMessage>(json) is { Type: "mouse" or "scroll" or "key" or "text_commit" } message)
                injector.HandleControlEvent(message);
        }
    }

    private static void ServePictures(NamedPipeClientStream pipe, uint helper)
    {
        using var section = new SharedSection(helper);
        IDesktopSource? desktop = null;
        byte[] picture = [];
        try
        {
            while (true)
            {
                long[] call = RightsWire.ReadCall(pipe);
                switch ((PictureCall)call[0])
                {
                    case PictureCall.Section:
                        RightsWire.WriteAnswer(pipe, section.Take((IntPtr)call[1], call[2]) ? 1 : -1);
                        break;
                    case PictureCall.Open:
                        desktop?.Dispose();
                        desktop = new DesktopGrabber(new ScreenArea((uint)call[1], (int)call[2], (int)call[3], (int)call[4], (int)call[5], 1, false));
                        RightsWire.WriteAnswer(pipe, 1, desktop.ScreenWidth, desktop.ScreenHeight);
                        break;
                    case PictureCall.Take when desktop != null:
                        int width = (int)call[1], height = (int)call[2];
                        bool fits = width is >= 2 and <= RightsWire.MaxSide && height is >= 2 and <= RightsWire.MaxSide && (long)width * height * 4 <= section.Bytes;
                        int result = fits ? desktop.Take(ref picture, width, height, call[3] != 0) : -1;
                        if (result == 1) Marshal.Copy(picture, 0, section.View, width * height * 4);
                        RightsWire.WriteAnswer(pipe, result);
                        break;
                    case PictureCall.HasNext:
                        RightsWire.WriteAnswer(pipe, desktop?.HasNext == true ? 1 : 0);
                        break;
                    default:
                        desktop?.Dispose();
                        desktop = null;
                        RightsWire.WriteAnswer(pipe, -1);
                        break;
                }
            }
        }
        catch (Exception ex) when (ex is IOException or ObjectDisposedException)
        {
            // The help program is gone or took the rights back.
            desktop?.Dispose();
            Environment.Exit(0);
        }
    }

    /// Memory of the help program for the pictures. It stays its memory: this side only gets a copy of the
    /// handle with the same access, so it cannot be led to write anywhere the help program could not.
    private sealed class SharedSection(uint helper) : IDisposable
    {
        private const long MaxBytes = 1L << 30;
        public IntPtr View { get; private set; }
        public long Bytes { get; private set; }

        public bool Take(IntPtr handle, long bytes)
        {
            Dispose();
            if (bytes is <= 0 or > MaxBytes) return false;
            IntPtr process = OpenProcess(DuplicateHandles, false, helper);
            if (process == IntPtr.Zero) return false;
            bool isCopied = DuplicateHandle(process, handle, GetCurrentProcess(), out IntPtr copy, 0, false, SameAccess);
            CloseHandle(process);
            if (!isCopied) return false;
            // Fails when the section is smaller than claimed.
            View = MapViewOfFile(copy, MapWrite, 0, 0, (nuint)bytes);
            CloseHandle(copy);
            Bytes = View == IntPtr.Zero ? 0 : bytes;
            return View != IntPtr.Zero;
        }

        public void Dispose()
        {
            if (View != IntPtr.Zero) UnmapViewOfFile(View);
            (View, Bytes) = (IntPtr.Zero, 0);
        }
    }
}
