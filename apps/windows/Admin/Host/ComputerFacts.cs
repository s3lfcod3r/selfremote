using System.IO;
using System.Net.NetworkInformation;
using System.Runtime.InteropServices;
using Microsoft.Win32;
using SelfRemote.Shared;

namespace SelfRemote.Host;

/// <summary>What the other side may learn about this computer: no account names, no serial numbers.</summary>
internal static class ComputerFacts
{
    private const string WindowsKey = @"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    private const string ProcessorKey = @"HKEY_LOCAL_MACHINE\HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    private const int FirstWindows11 = 22000;
    private const int MostAddresses = 4;

    public static AssistFacts Collect()
    {
        var memory = new MemoryStatus { Length = (uint)Marshal.SizeOf<MemoryStatus>() };
        GlobalMemoryStatusEx(ref memory);
        return new AssistFacts
        {
            System = SystemName(),
            Computer = Environment.MachineName,
            Processor = (Registry.GetValue(ProcessorKey, "ProcessorNameString", "") as string ?? "").Trim(),
            MemoryBytes = memory.Total,
            MemoryFreeBytes = memory.Free,
            Disks = Disks(),
            RunningSeconds = (ulong)(Environment.TickCount64 / 1000)
        };
    }

    private static string SystemName()
    {
        var version = Environment.OSVersion.Version;
        // The registry still says Windows 10 on Windows 11.
        string name = Registry.GetValue(WindowsKey, "ProductName", "") as string ?? "Windows";
        if (version.Build >= FirstWindows11) name = name.Replace("Windows 10", "Windows 11");
        string release = Registry.GetValue(WindowsKey, "DisplayVersion", "") as string ?? "";
        return $"{name} {release} ({version.Build})".Replace("  ", " ");
    }

    private static List<AssistDisk> Disks()
    {
        var disks = new List<AssistDisk>();
        foreach (var drive in DriveInfo.GetDrives())
        {
            try
            {
                if (drive.DriveType != DriveType.Fixed || !drive.IsReady) continue;
                disks.Add(new AssistDisk { Name = drive.Name.TrimEnd('\\'), TotalBytes = (ulong)drive.TotalSize, FreeBytes = (ulong)drive.AvailableFreeSpace });
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                // Locked by encryption: nothing to say about it.
            }
        }
        return disks;
    }

    /// <summary>Addresses of the real network cards, so that this computer can be woken up later.</summary>
    public static List<string> WakeAddresses() => NetworkInterface.GetAllNetworkInterfaces()
        .Where(card => card.OperationalStatus == OperationalStatus.Up
            && card.NetworkInterfaceType is NetworkInterfaceType.Ethernet or NetworkInterfaceType.GigabitEthernet or NetworkInterfaceType.Wireless80211
            && card.GetPhysicalAddress().GetAddressBytes().Length == 6
            && card.GetIPProperties().GatewayAddresses.Count > 0)
        .OrderBy(card => card.NetworkInterfaceType == NetworkInterfaceType.Wireless80211)
        .Select(card => string.Join(':', card.GetPhysicalAddress().GetAddressBytes().Select(b => b.ToString("x2"))))
        .Distinct().Take(MostAddresses).ToList();

    [StructLayout(LayoutKind.Sequential)]
    private struct MemoryStatus
    {
        public uint Length, Load;
        public ulong Total, Free, PageTotal, PageFree, VirtualTotal, VirtualFree, Extended;
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GlobalMemoryStatusEx(ref MemoryStatus status);
}
