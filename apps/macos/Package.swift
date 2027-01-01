// swift-tools-version: 6.0
import PackageDescription

// scripts/build-macos.sh puts the library of the core there, for both processor types.
let coreFolder = Context.packageDirectory + "/../../build/macos/core"

// What the core needs from the system.
let coreParts: [LinkerSetting] = [
    .linkedFramework("AppKit"),
    .linkedFramework("CoreFoundation"),
    .linkedFramework("IOKit"),
    .linkedFramework("Security"),
    .linkedFramework("SystemConfiguration"),
    .linkedLibrary("iconv"),
]

let package = Package(
    name: "SelfRemoteMac",
    platforms: [.macOS(.v14)],
    targets: [
        .systemLibrary(name: "CSelfRemoteCore", path: "Sources/CSelfRemoteCore"),
        // Rules without system access, so that they can be tested anywhere.
        .target(name: "HelpLogic", path: "Sources/HelpLogic"),
        // Packing of picture and sound, without the core.
        .target(name: "HelpMedia", dependencies: ["HelpLogic"], path: "Sources/HelpMedia"),
        // Colours and small parts of both programs.
        .target(name: "SelfLook", dependencies: ["HelpLogic"], path: "Sources/Shared"),
        .target(name: "AdminLogic", dependencies: ["HelpLogic"], path: "Sources/AdminLogic"),
        .target(name: "AdminMedia", dependencies: ["AdminLogic", "HelpLogic"], path: "Sources/AdminMedia"),
        .executableTarget(
            name: "SelfRemoteHilfe",
            dependencies: ["CSelfRemoteCore", "HelpLogic", "HelpMedia", "SelfLook"],
            path: "Sources/Hilfe",
            linkerSettings: [
                .unsafeFlags(["-L\(coreFolder)", "-lselfremote_core"]),
                .linkedFramework("ScreenCaptureKit"),
                .linkedFramework("CoreGraphics"),
            ] + coreParts
        ),
        .executableTarget(
            name: "SelfRemoteAdmin",
            dependencies: ["CSelfRemoteCore", "HelpLogic", "AdminLogic", "AdminMedia", "SelfLook"],
            path: "Sources/Admin",
            // Another library: this core can control others and lets nobody in.
            linkerSettings: [
                .unsafeFlags(["-L\(coreFolder)", "-lselfremote_admin_core"]),
                .linkedFramework("AVFoundation"),
                .linkedFramework("CoreMedia"),
                .linkedFramework("VideoToolbox"),
            ] + coreParts
        ),
        .testTarget(name: "HelpLogicTests", dependencies: ["HelpLogic"], path: "Tests/HelpLogicTests"),
        .testTarget(name: "HelpMediaTests", dependencies: ["HelpMedia"], path: "Tests/HelpMediaTests"),
        .testTarget(name: "AdminLogicTests", dependencies: ["AdminLogic", "HelpLogic"], path: "Tests/AdminLogicTests"),
        .testTarget(name: "AdminMediaTests", dependencies: ["AdminMedia", "AdminLogic", "HelpMedia"], path: "Tests/AdminMediaTests"),
    ],
    swiftLanguageModes: [.v5]
)
