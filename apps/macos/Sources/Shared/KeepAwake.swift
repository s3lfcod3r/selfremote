import Foundation
import IOKit.pwr_mgt

/// Keeps the screen on while somebody helps.
public final class KeepAwake {
    private let reason: String
    private var assertion: IOPMAssertionID?

    public init(reason: String) { self.reason = reason }

    public func set(_ isOn: Bool) {
        if isOn, assertion == nil {
            var id = IOPMAssertionID(0)
            let status = IOPMAssertionCreateWithName(
                "PreventUserIdleDisplaySleep" as CFString, IOPMAssertionLevel(kIOPMAssertionLevelOn), reason as CFString, &id)
            if status == kIOReturnSuccess { assertion = id }
        } else if !isOn, let id = assertion {
            IOPMAssertionRelease(id)
            assertion = nil
        }
    }

    deinit { set(false) }
}
