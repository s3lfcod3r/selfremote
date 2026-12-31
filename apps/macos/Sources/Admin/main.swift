import AppKit
import Darwin

// Whatever this program writes is for this user only.
umask(0o077)
// A held key repeats, like on the other computer, instead of offering accents. Nothing is saved for this.
UserDefaults.standard.register(defaults: ["ApplePressAndHoldEnabled": false])

MainActor.assumeIsolated {
    let app = NSApplication.shared
    app.delegate = AppDelegate.shared
    app.setActivationPolicy(.regular)
    app.run()
}
