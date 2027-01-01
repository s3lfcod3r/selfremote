using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using static SelfRemote.Hilfe.Rights.RightsNative;

namespace SelfRemote.Hilfe.Rights;

/// Second step. Lives exactly as long as the agent and the help program.
internal static class RightsService
{
    // Kept here, because Windows calls them long after they were handed over.
    private static readonly ServiceMain Main = RunService;
    private static readonly ServiceControl Control = OnControl;
    private static readonly ManualResetEvent Stop = new(false);
    private static uint _helper;
    private static string _pipe = "";

    public static int Run(uint helper, string pipe)
    {
        (_helper, _pipe) = (helper, pipe);
        IntPtr name = Marshal.StringToHGlobalUni("SelfRemote");
        try
        {
            var table = new[] { new ServiceEntry { Name = name, Main = Marshal.GetFunctionPointerForDelegate(Main) }, default };
            return StartServiceCtrlDispatcherW(table) ? 0 : 1;
        }
        finally
        {
            Marshal.FreeHGlobal(name);
        }
    }

    private static uint OnControl(uint control, uint type, IntPtr data, IntPtr context)
    {
        if (control is ControlStop or ControlShutdown) Stop.Set();
        return 0;
    }

    private static void RunService(uint count, IntPtr arguments)
    {
        IntPtr handle = RegisterServiceCtrlHandlerExW("SelfRemote", Control, IntPtr.Zero);
        if (handle == IntPtr.Zero) return;
        Report(handle, StatusRunning);
        try
        {
            KeepAgent();
        }
        catch (Exception ex) when (ex is System.ComponentModel.Win32Exception or IOException or InvalidOperationException)
        {
            // The help program waits for the agent and then says that it did not work.
        }
        finally
        {
            RemoveFolder();
            Report(handle, StatusStopped);
        }
    }

    private static void Report(IntPtr handle, uint state)
    {
        var status = new ServiceStatus { Type = OwnProcess, State = state, Accepted = state == StatusRunning ? AcceptStopAndShutdown : 0 };
        SetServiceStatus(handle, ref status);
    }

    private static void KeepAgent()
    {
        IntPtr helper = OpenProcess(Synchronize | QueryLimited, false, _helper);
        if (helper == IntPtr.Zero) throw LastError();
        // Closing the job ends the agent, also when this service is killed.
        IntPtr job = IntPtr.Zero;
        try
        {
            if (!ProcessIdToSessionId(_helper, out uint session) || session == 0) throw new InvalidOperationException("No desktop.");
            job = CreateJob();
            IntPtr agent = StartAgent(session, job);
            try
            {
                WaitForMultipleObjects(3, [agent, helper, Stop.SafeWaitHandle.DangerousGetHandle()], false, Infinite);
                TerminateProcess(agent, 0);
            }
            finally
            {
                CloseHandle(agent);
            }
        }
        finally
        {
            if (job != IntPtr.Zero) CloseHandle(job);
            CloseHandle(helper);
        }
    }

    private static IntPtr CreateJob()
    {
        IntPtr job = CreateJobObjectW(IntPtr.Zero, IntPtr.Zero);
        if (job == IntPtr.Zero) throw LastError();
        var limits = new ExtendedJobLimits { Flags = KillOnClose };
        if (SetInformationJobObject(job, JobLimits, ref limits, (uint)Marshal.SizeOf<ExtendedJobLimits>())) return job;
        var error = LastError();
        CloseHandle(job);
        throw error;
    }

    /// The same account as this service, but on the desktop the person is looking at.
    private static IntPtr StartAgent(uint session, IntPtr job)
    {
        string program = Environment.ProcessPath!;
        IntPtr own = IntPtr.Zero, token = IntPtr.Zero;
        try
        {
            if (!OpenProcessToken(GetCurrentProcess(), AllTokenAccess, out own) ||
                !DuplicateTokenEx(own, MaximumAllowed, IntPtr.Zero, SecurityIdentification, PrimaryToken, out token) ||
                !SetTokenInformation(token, SessionOfToken, ref session, sizeof(uint))) throw LastError();
            var startup = new StartupInfo { Size = Marshal.SizeOf<StartupInfo>(), Desktop = @"winsta0\default" };
            var command = new StringBuilder($"\"{program}\" {RightsSetup.AgentWord} {_helper} {_pipe}");
            // No environment of its own: the agent takes over the folder for the libraries from this service.
            if (!CreateProcessAsUserW(token, program, command, IntPtr.Zero, IntPtr.Zero, false, NoWindow | Suspended, IntPtr.Zero,
                    Path.GetDirectoryName(program)!, ref startup, out var agent)) throw LastError();
            bool isInJob = AssignProcessToJobObject(job, agent.Process);
            if (isInJob) ResumeThread(agent.Thread);
            CloseHandle(agent.Thread);
            if (isInJob) return agent.Process;
            TerminateProcess(agent.Process, 1);
            CloseHandle(agent.Process);
            throw new InvalidOperationException("The agent could not be bound to the service.");
        }
        finally
        {
            if (token != IntPtr.Zero) CloseHandle(token);
            if (own != IntPtr.Zero) CloseHandle(own);
        }
    }

    /// A running program cannot remove itself, so Windows does it a moment later.
    private static void RemoveFolder()
    {
        string folder = Path.GetDirectoryName(Environment.ProcessPath!)!;
        bool isOurs = Path.GetFileName(folder).StartsWith(RightsSetup.FolderPrefix, StringComparison.Ordinal)
            && string.Equals(Path.GetDirectoryName(folder), RightsSetup.ParentFolder, StringComparison.OrdinalIgnoreCase);
        if (!isOurs) return;
        string system = Environment.SystemDirectory;
        string wait = $"\"{Path.Combine(system, "ping.exe")}\" -n 2 127.0.0.1 >nul";
        try
        {
            Process.Start(new ProcessStartInfo(Path.Combine(system, "cmd.exe"))
            {
                Arguments = $"/d /c for /l %i in (1,1,30) do @if exist \"{folder}\" ({wait} & rmdir /s /q \"{folder}\" 2>nul)",
                WorkingDirectory = system, UseShellExecute = false, CreateNoWindow = true
            })?.Dispose();
        }
        catch (System.ComponentModel.Win32Exception)
        {
            // The next request for administrator rights removes it.
        }
    }
}
