import Darwin
import Foundation
import HelpLogic

/// What the person may show about this computer. Nothing about users, no serial number.
enum ComputerFacts {
    private static let mostDisks = 32

    /// Takes a moment with slow disks, so not on the main thread.
    static func gather() -> AssistFacts {
        let system = ProcessInfo.processInfo.operatingSystemVersion
        return AssistFacts(
            system: "macOS \(system.majorVersion).\(system.minorVersion).\(system.patchVersion)",
            computer: Host.current().localizedName ?? "Mac", processor: processor,
            memoryBytes: ProcessInfo.processInfo.physicalMemory, memoryFreeBytes: freeMemory, disks: disks,
            // Counts while the Mac sleeps, too.
            runningS: clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW) / 1_000_000_000)
    }

    private static var processor: String {
        let name = "machdep.cpu.brand_string"
        var length = 0
        guard sysctlbyname(name, nil, &length, nil, 0) == 0, length > 0 else { return "" }
        var text = [CChar](repeating: 0, count: length + 1)
        guard sysctlbyname(name, &text, &length, nil, 0) == 0 else { return "" }
        return String(cString: text)
    }

    /// Unused memory and what macOS gives back at once.
    private static var freeMemory: UInt64 {
        var numbers = vm_statistics64_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<vm_statistics64_data_t>.stride / MemoryLayout<integer_t>.stride)
        let status = withUnsafeMutablePointer(to: &numbers) { pointer in
            pointer.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                host_statistics64(mach_host_self(), HOST_VM_INFO64, $0, &count)
            }
        }
        guard status == KERN_SUCCESS else { return 0 }
        return (UInt64(numbers.free_count) + UInt64(numbers.inactive_count)) * UInt64(getpagesize())
    }

    private static var disks: [AssistDisk] {
        let keys: Set<URLResourceKey> = [.volumeNameKey, .volumeIsLocalKey, .volumeIsBrowsableKey, .volumeTotalCapacityKey,
                                         .volumeAvailableCapacityKey, .volumeAvailableCapacityForImportantUsageKey]
        let places = FileManager.default.mountedVolumeURLs(includingResourceValuesForKeys: Array(keys), options: .skipHiddenVolumes) ?? []
        let found = places.compactMap { place -> AssistDisk? in
            guard let values = try? place.resourceValues(forKeys: keys), values.volumeIsLocal == true, values.volumeIsBrowsable == true,
                  let total = values.volumeTotalCapacity, total > 0 else { return nil }
            // The number the Finder shows. Some disks do not know it.
            let useful = values.volumeAvailableCapacityForImportantUsage ?? 0
            let free = useful > 0 ? useful : Int64(values.volumeAvailableCapacity ?? 0)
            return AssistDisk(name: values.volumeName ?? place.lastPathComponent, totalBytes: UInt64(total), freeBytes: UInt64(max(0, free)))
        }
        return Array(found.prefix(mostDisks))
    }
}
