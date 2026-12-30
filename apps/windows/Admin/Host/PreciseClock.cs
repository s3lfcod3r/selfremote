using System;
using System.Runtime.InteropServices;

namespace SelfRemote.Host;

/// <summary>
/// Pauses of a few milliseconds that really are that short, for as long as the screen is sent.
/// Without it Windows rounds them up to 16 ms, which halves 60 pictures per second.
/// </summary>
internal sealed class PreciseClock : IDisposable
{
    private const uint PeriodMs = 1;
    private const int ProcessPowerThrottling = 4;
    private const uint ExecutionSpeed = 0x1;
    private const uint IgnoreTimerResolution = 0x4;

    private readonly bool _isSet = timeBeginPeriod(PeriodMs) == 0;

    public PreciseClock()
    {
        // Windows 11 takes the precision away again when the window is hidden. Older versions refuse this, which is fine.
        var state = new PowerThrottling { Version = 1, ControlMask = ExecutionSpeed | IgnoreTimerResolution, StateMask = 0 };
        SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, ref state, (uint)Marshal.SizeOf<PowerThrottling>());
    }

    public void Dispose()
    {
        if (_isSet) timeEndPeriod(PeriodMs);
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct PowerThrottling
    {
        public uint Version;
        public uint ControlMask;
        public uint StateMask;
    }

    [DllImport("winmm.dll")]
    private static extern uint timeBeginPeriod(uint period);

    [DllImport("winmm.dll")]
    private static extern uint timeEndPeriod(uint period);

    [DllImport("kernel32.dll")]
    private static extern IntPtr GetCurrentProcess();

    [DllImport("kernel32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetProcessInformation(IntPtr process, int kind, ref PowerThrottling state, uint size);
}
