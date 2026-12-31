import Foundation
import IOKit.pwr_mgt

/// Keeps the screen on while somebody helps.
final class KeepAwake {
    private var assertion: IOPMAssertionID?

    func set(_ isOn: Bool) {
        if isOn, assertion == nil {
            var id = IOPMAssertionID(0)
            let status = IOPMAssertionCreateWithName(
                "PreventUserIdleDisplaySleep" as CFString, IOPMAssertionLevel(kIOPMAssertionLevelOn), Texts.awakeReason as CFString, &id)
            if status == kIOReturnSuccess { assertion = id }
        } else if !isOn, let id = assertion {
            IOPMAssertionRelease(id)
            assertion = nil
        }
    }

    deinit { set(false) }
}
