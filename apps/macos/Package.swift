// swift-tools-version: 6.0
import PackageDescription

// scripts/build-macos.sh puts the library of the core there, for both processor types.
let coreFolder = Context.packageDirectory + "/../../build/macos/core"

let package = Package(
    name: "SelfRemoteHilfe",
    platforms: [.macOS(.v14)],
    targets: [
        .systemLibrary(name: "CSelfRemoteCore", path: "Sources/CSelfRemoteCore"),
        // Rules without system access, so that they can be tested anywhere.
        .target(name: "HelpLogic", path: "Sources/HelpLogic"),
        // Packing of picture and sound, without the core.
        .target(name: "HelpMedia", dependencies: ["HelpLogic"], path: "Sources/HelpMedia"),
        .executableTarget(
            name: "SelfRemoteHilfe",
            dependencies: ["CSelfRemoteCore", "HelpLogic", "HelpMedia"],
            path: "Sources/Hilfe",
            linkerSettings: [
                .unsafeFlags(["-L\(coreFolder)", "-lselfremote_core"]),
                .linkedFramework("AppKit"),
                .linkedFramework("ScreenCaptureKit"),
                .linkedFramework("CoreGraphics"),
                .linkedFramework("CoreFoundation"),
                .linkedFramework("IOKit"),
                .linkedFramework("Security"),
                .linkedFramework("SystemConfiguration"),
                .linkedLibrary("iconv"),
            ]
        ),
        .testTarget(name: "HelpLogicTests", dependencies: ["HelpLogic"], path: "Tests/HelpLogicTests"),
        .testTarget(name: "HelpMediaTests", dependencies: ["HelpMedia"], path: "Tests/HelpMediaTests"),
    ],
    swiftLanguageModes: [.v5]
)
