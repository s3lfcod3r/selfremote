import AppKit
import ApplicationServices

/// The two permissions of macOS. This only asks and shows the way, the person decides in the settings.
enum Permissions {
    static var canSeeScreen: Bool { CGPreflightScreenCaptureAccess() }
    static var canControl: Bool { AXIsProcessTrusted() }

    /// The request puts the program on the list, so that there is a switch to be found.
    static func askForScreen() {
        guard !CGRequestScreenCaptureAccess() else { return }
        openSettings("Privacy_ScreenCapture")
    }

    static func askForControl() {
        // The value of kAXTrustedCheckOptionPrompt. The dialog of the system has its own button to the settings.
        _ = AXIsProcessTrustedWithOptions(["AXTrustedCheckOptionPrompt": true] as CFDictionary)
        openSettings("Privacy_Accessibility")
    }

    private static func openSettings(_ page: String) {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?\(page)") {
            NSWorkspace.shared.open(url)
        }
    }
}
