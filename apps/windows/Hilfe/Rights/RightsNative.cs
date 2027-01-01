using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;

namespace SelfRemote.Hilfe.Rights;

/// Calls into Windows for the helper with administrator rights. Nothing here needs a packed library.
internal static class RightsNative
{
    internal const uint Infinite = 0xFFFFFFFF;
    internal const uint Synchronize = 0x00100000;
    internal const uint QueryLimited = 0x1000;
    internal const uint DuplicateHandles = 0x0040;
    internal const uint SameAccess = 2;
    internal const uint MapWrite = 2;
    internal const uint MapRead = 4;
    internal const uint PageReadWrite = 4;

    internal static Win32Exception LastError() => new(Marshal.GetLastWin32Error());

    [DllImport("kernel32.dll", SetLastError = true)]
    internal static extern IntPtr OpenProcess(uint access, bool inherit, uint id);

    [DllImport("kernel32.dll", SetLastError = true)]
    internal static extern bool CloseHandle(IntPtr handle);

    [DllImport("kernel32.dll", SetLastError = true)]
    internal static extern bool ProcessIdToSessionId(uint process, out uint session);

    [DllImport("kernel32.dll")]
    internal static extern IntPtr GetCurrentProcess();

    [DllImport("kernel32.dll", SetLastError = true)]
    internal static extern bool GetNamedPipeServerProcessId(SafeHandle pipe, out uint id);

    [DllImport("kernel32.dll", SetLastError = true)]
    internal static extern bool DuplicateHandle(IntPtr fromProcess, IntPtr handle, IntPtr toProcess, out IntPtr copy, uint access, bool inherit, uint options);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    internal static extern IntPtr CreateFileMappingW(IntPtr file, IntPtr security, uint protection, uint sizeHigh, uint sizeLow, string? name);

    [DllImport("kernel32.dll", SetLastError = true)]
    internal static extern IntPtr MapViewOfFile(IntPtr section, uint access, uint offsetHigh, uint offsetLow, nuint bytes);

    [DllImport("kernel32.dll", SetLastError = true)]
    internal static extern bool UnmapViewOfFile(IntPtr view);

    // Services

    internal const uint ManageServices = 0x0002;
    internal const uint StartAndDelete = 0x0010 | 0x00010000;
    internal const uint OwnProcess = 0x10;
    internal const uint StartOnDemand = 3;
    internal const uint IgnoreErrors = 0;
    internal const uint StatusRunning = 4;
    internal const uint StatusStopped = 1;
    internal const uint AcceptStopAndShutdown = 1 | 4;
    internal const uint ControlStop = 1;
    internal const uint ControlShutdown = 5;

    [StructLayout(LayoutKind.Sequential)]
    internal struct ServiceStatus
    {
        public uint Type, State, Accepted, ExitCode, SpecificExitCode, CheckPoint, WaitHint;
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct ServiceEntry
    {
        public IntPtr Name;
        public IntPtr Main;
    }

    internal delegate void ServiceMain(uint count, IntPtr arguments);
    internal delegate uint ServiceControl(uint control, uint type, IntPtr data, IntPtr context);

    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    internal static extern IntPtr OpenSCManagerW(string? machine, string? database, uint access);

    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    internal static extern IntPtr CreateServiceW(IntPtr manager, string name, string title, uint access, uint type, uint start, uint errors,
        string command, string? group, IntPtr tag, string? dependencies, string? account, string? password);

    [DllImport("advapi32.dll", SetLastError = true)]
    internal static extern bool StartServiceW(IntPtr service, uint count, IntPtr arguments);

    [DllImport("advapi32.dll", SetLastError = true)]
    internal static extern bool DeleteService(IntPtr service);

    [DllImport("advapi32.dll")]
    internal static extern bool CloseServiceHandle(IntPtr handle);

    [DllImport("advapi32.dll", SetLastError = true)]
    internal static extern bool StartServiceCtrlDispatcherW([In] ServiceEntry[] table);

    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    internal static extern IntPtr RegisterServiceCtrlHandlerExW(string name, ServiceControl handler, IntPtr context);

    [DllImport("advapi32.dll", SetLastError = true)]
    internal static extern bool SetServiceStatus(IntPtr handle, ref ServiceStatus status);

    // Starting the agent on the desktop of the person

    internal const uint AllTokenAccess = 0xF01FF;
    internal const uint MaximumAllowed = 0x02000000;
    internal const int SecurityIdentification = 1;
    internal const int PrimaryToken = 1;
    internal const int SessionOfToken = 12;
    internal const uint NoWindow = 0x08000000;
    internal const uint Suspended = 0x00000004;
    internal const int JobLimits = 9;
    internal const uint KillOnClose = 0x2000;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    internal struct StartupInfo
    {
        public int Size;
        public string? Reserved, Desktop, Title;
        public uint X, Y, Width, Height, Columns, Rows, Fill, Flags;
        public ushort Show, ReservedSize;
        public IntPtr ReservedData, Input, Output, Error;
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct ProcessInfo
    {
        public IntPtr Process, Thread;
        public uint ProcessId, ThreadId;
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct ExtendedJobLimits
    {
        public long ProcessTime, JobTime;
        public uint Flags;
        public nuint MinSet, MaxSet;
        public uint ActiveProcesses;
        public nuint Affinity;
        public uint Priority, Scheduling;
        public ulong Reads, Writes, Others, ReadBytes, WriteBytes, OtherBytes;
        public nuint ProcessMemory, JobMemory, PeakProcessMemory, PeakJobMemory;
    }

    [DllImport("advapi32.dll", SetLastError = true)]
    internal static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);

    [DllImport("advapi32.dll", SetLastError = true)]
    internal static extern bool DuplicateTokenEx(IntPtr token, uint access, IntPtr security, int level, int type, out IntPtr copy);

    [DllImport("advapi32.dll", SetLastError = true)]
    internal static extern bool SetTokenInformation(IntPtr token, int kind, ref uint value, uint size);

    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    internal static extern bool CreateProcessAsUserW(IntPtr token, string program, StringBuilder command, IntPtr processSecurity, IntPtr threadSecurity,
        bool inherit, uint flags, IntPtr environment, string folder, ref StartupInfo startup, out ProcessInfo info);

    [DllImport("kernel32.dll", SetLastError = true)]
    internal static extern IntPtr CreateJobObjectW(IntPtr security, IntPtr name);

    [DllImport("kernel32.dll", SetLastError = true)]
    internal static extern bool SetInformationJobObject(IntPtr job, int kind, ref ExtendedJobLimits limits, uint size);

    [DllImport("kernel32.dll", SetLastError = true)]
    internal static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);

    [DllImport("kernel32.dll", SetLastError = true)]
    internal static extern uint ResumeThread(IntPtr thread);

    [DllImport("kernel32.dll", SetLastError = true)]
    internal static extern bool TerminateProcess(IntPtr process, uint code);

    [DllImport("kernel32.dll", SetLastError = true)]
    internal static extern uint WaitForMultipleObjects(uint count, IntPtr[] handles, bool all, uint milliseconds);
}
