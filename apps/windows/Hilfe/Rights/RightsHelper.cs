using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Security.AccessControl;
using System.Security.Principal;
using System.Text.Json;
using SelfRemote.Host;
using SelfRemote.Shared;
using static SelfRemote.Hilfe.Rights.RightsNative;

namespace SelfRemote.Hilfe.Rights;

/// The side of the help program. The connection, the questions to the person and everything about files stay
/// here with normal rights; only pictures, mouse and keyboard go through the agent. Disposing ends the agent.
internal sealed class RightsHelper : IDisposable
{
    private static readonly TimeSpan AgentPatience = TimeSpan.FromSeconds(40);

    private const int PipeBuffer = 16 * 1024;

    private readonly NamedPipeServerStream _pictures;
    private readonly NamedPipeServerStream _input;
    private readonly object _asking = new();
    private readonly object _writing = new();
    private AgentDesktop? _current;
    private int _isOver;

    public Action<string>? CursorChanged { get; set; }

    /// The agent is gone, for example because somebody ended it in the task manager. From any thread.
    public Action? Lost { get; set; }

    private RightsHelper(string name)
    {
        _pictures = CreatePipe(RightsWire.Pictures(name));
        try { _input = CreatePipe(RightsWire.Input(name)); }
        catch
        {
            _pictures.Dispose();
            throw;
        }
    }

    /// Lets Windows ask the person. Null when they said no or it did not work.
    public static Task<RightsHelper?> StartAsync(CancellationToken cancel)
    {
        var result = new TaskCompletionSource<RightsHelper?>(TaskCreationOptions.RunContinuationsAsynchronously);
        // The question of Windows needs such a thread, and it waits until the person answered.
        var thread = new Thread(() =>
        {
            try { result.SetResult(Start(cancel)); }
            catch (Exception ex) when (ex is Win32Exception or IOException or UnauthorizedAccessException or OperationCanceledException or InvalidOperationException)
            {
                if (ex is not OperationCanceledException) SessionLog.Shared.Problem(LogProblem.Rights, ex);
                result.SetResult(null);
            }
            catch (Exception ex) { result.SetException(ex); }
        }) { IsBackground = true, Name = "SelfRemote rights" };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        return result.Task;
    }

    private static RightsHelper? Start(CancellationToken cancel)
    {
        string program = Environment.ProcessPath!;
        // Nobody can put another file in this place while the person is deciding.
        using var locked = new FileStream(program, FileMode.Open, FileAccess.Read, FileShare.Read);
        string name = RightsSetup.NewName();
        var helper = new RightsHelper(name);
        try
        {
            string id = Environment.ProcessId.ToString(CultureInfo.InvariantCulture);
            using var setup = Process.Start(new ProcessStartInfo(program)
            {
                Arguments = $"{RightsSetup.SetupWord} {id} {name}", Verb = "runas", UseShellExecute = true, WorkingDirectory = Environment.SystemDirectory
            });
            if (setup == null) throw new InvalidOperationException("Windows did not start the setup.");
            using var patience = CancellationTokenSource.CreateLinkedTokenSource(cancel);
            patience.CancelAfter(AgentPatience);
            setup.WaitForExitAsync(patience.Token).GetAwaiter().GetResult();
            if (setup.ExitCode != 0) throw new InvalidOperationException("The setup failed.");
            helper.Accept(patience.Token);
            return helper;
        }
        catch
        {
            helper.Dispose();
            throw;
        }
    }

    private void Accept(CancellationToken cancel)
    {
        // One after the other, in the order of the agent: it waits until its first byte was read.
        foreach (var pipe in new[] { _pictures, _input })
        {
            pipe.WaitForConnectionAsync(cancel).GetAwaiter().GetResult();
            // Windows only tells who is there after something arrived.
            pipe.ReadExactlyAsync(new byte[1], cancel).AsTask().GetAwaiter().GetResult();
            bool isSystem = false;
            pipe.RunAsClient(() =>
            {
                using var who = WindowsIdentity.GetCurrent();
                isSystem = who.IsSystem;
            });
            if (!isSystem) throw new InvalidOperationException("Another program answered.");
        }
        new Thread(ReadCursor) { IsBackground = true, Name = "SelfRemote pointer" }.Start();
    }

    /// Only the system may connect, and only from this computer.
    private static NamedPipeServerStream CreatePipe(string name)
    {
        using var identity = WindowsIdentity.GetCurrent();
        var security = new PipeSecurity();
        security.AddAccessRule(new PipeAccessRule(new SecurityIdentifier(WellKnownSidType.NetworkSid, null), PipeAccessRights.FullControl, AccessControlType.Deny));
        security.AddAccessRule(new PipeAccessRule(new SecurityIdentifier(WellKnownSidType.LocalSystemSid, null), PipeAccessRights.ReadWrite, AccessControlType.Allow));
        security.AddAccessRule(new PipeAccessRule(identity.User!, PipeAccessRights.FullControl, AccessControlType.Allow));
        return NamedPipeServerStreamAcl.Create(name, PipeDirection.InOut, 1, PipeTransmissionMode.Byte,
            PipeOptions.Asynchronous | PipeOptions.FirstPipeInstance, PipeBuffer, PipeBuffer, security);
    }

    public void Show(ScreenArea screen) => Write(InputKind.Screen, screen);

    public void Send(ControlEventMessage message) => Write(InputKind.Event, message);

    private void Write<T>(InputKind kind, T message)
    {
        try { lock (_writing) RightsWire.WriteMessage(_input, kind, message); }
        catch (Exception ex) when (ex is IOException or ObjectDisposedException or InvalidOperationException) { GiveUp(); }
    }

    private void ReadCursor()
    {
        try
        {
            while (true)
            {
                var (kind, json) = RightsWire.ReadMessage(_input);
                if (kind == InputKind.Cursor && JsonSerializer.Deserialize<string>(json) is { } shape) CursorChanged?.Invoke(shape);
            }
        }
        catch (Exception ex) when (ex is IOException or ObjectDisposedException or InvalidOperationException or JsonException) { GiveUp(); }
    }

    private void GiveUp()
    {
        if (Interlocked.Exchange(ref _isOver, 1) == 0) Lost?.Invoke();
    }

    /// The pictures of this screen from the agent, or null when it does not answer.
    public IDesktopSource? OpenDesktop(ScreenArea screen)
    {
        try
        {
            lock (_asking)
            {
                RightsWire.WriteCall(_pictures, PictureCall.Open, screen.Id, screen.Left, screen.Top, screen.Width, screen.Height);
                var (result, width, height) = RightsWire.ReadAnswer(_pictures);
                if (result != 1) return null;
                _current?.FreeMemory();
                return _current = new AgentDesktop(this, width, height);
            }
        }
        catch (Exception ex) when (ex is IOException or ObjectDisposedException or InvalidOperationException)
        {
            GiveUp();
            return null;
        }
    }

    public void Dispose()
    {
        Interlocked.Exchange(ref _isOver, 1);
        // The agent notices that and ends; the service follows and cleans up.
        Close(_pictures);
        Close(_input);
        lock (_asking) _current?.FreeMemory();
    }

    /// A thread may be waiting for an answer. Only disconnecting wakes it up.
    private static void Close(NamedPipeServerStream pipe)
    {
        try { pipe.Disconnect(); }
        catch (Exception ex) when (ex is InvalidOperationException or IOException) { }
        pipe.Dispose();
    }

    private sealed class AgentDesktop(RightsHelper owner, int width, int height) : IDesktopSource
    {
        private const int Gone = -1;
        private IntPtr _section;
        private IntPtr _view;
        private int _bytes;

        public int ScreenWidth => width;
        public int ScreenHeight => height;

        public bool HasNext => Ask(() =>
        {
            RightsWire.WriteCall(owner._pictures, PictureCall.HasNext);
            return RightsWire.ReadAnswer(owner._pictures).Result;
        }) == 1;

        public int Take(ref byte[] buffer, int wantedWidth, int wantedHeight, bool isAhead)
        {
            int bytes = wantedWidth * wantedHeight * 4;
            var target = buffer.Length >= bytes ? buffer : new byte[bytes];
            int result = Ask(() =>
            {
                if (bytes > _bytes && !ShareMemory(bytes)) return Gone;
                RightsWire.WriteCall(owner._pictures, PictureCall.Take, wantedWidth, wantedHeight, isAhead ? 1 : 0);
                int answer = RightsWire.ReadAnswer(owner._pictures).Result;
                if (answer == 1) Marshal.Copy(_view, target, 0, bytes);
                return answer;
            });
            if (result == 1) buffer = target;
            return result;
        }

        private int Ask(Func<int> question)
        {
            try
            {
                lock (owner._asking) return owner._current == this ? question() : Gone;
            }
            catch (Exception ex) when (ex is IOException or ObjectDisposedException or InvalidOperationException)
            {
                owner.GiveUp();
                return Gone;
            }
        }

        private bool ShareMemory(int bytes)
        {
            FreeMemory();
            _section = CreateFileMappingW(new IntPtr(-1), IntPtr.Zero, PageReadWrite, 0, (uint)bytes, null);
            if (_section == IntPtr.Zero) return false;
            _view = MapViewOfFile(_section, MapRead, 0, 0, (nuint)bytes);
            if (_view == IntPtr.Zero) return false;
            RightsWire.WriteCall(owner._pictures, PictureCall.Section, _section, bytes);
            if (RightsWire.ReadAnswer(owner._pictures).Result != 1) return false;
            _bytes = bytes;
            return true;
        }

        /// Only with the lock.
        public void FreeMemory()
        {
            if (_view != IntPtr.Zero) UnmapViewOfFile(_view);
            if (_section != IntPtr.Zero) CloseHandle(_section);
            (_view, _section, _bytes) = (IntPtr.Zero, IntPtr.Zero, 0);
        }

        public void Dispose()
        {
            lock (owner._asking)
            {
                FreeMemory();
                if (owner._current == this) owner._current = null;
            }
        }
    }
}
