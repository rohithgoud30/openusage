// swift-tools-version: 6.2
import PackageDescription

// OpenUsage for Linux.
//
// This branch is Linux-only. The macOS menu-bar app (SwiftUI, AppKit, NSStatusItem, NSPanel, Sparkle,
// PostHog, KeyboardShortcuts) has been removed rather than conditionally compiled, so there are no
// platform `#if` branches in this manifest and no Apple-only dependencies in the graph.
//
// `Sources/OpenUsage` is the platform-neutral core — provider runtimes, auth-file parsing, API clients,
// pricing, usage-log scanning, normalized models, snapshot serialization, and caching — plus
// `Sources/OpenUsage/Platform`, which holds the Linux adapters (XDG base directories, Secret Service
// credentials, XDG autostart, process/shell-environment discovery, and stderr/file logging).
//
// The desktop shell lives outside SwiftPM in `linux/tray` and talks to this package over the CLI's
// stable JSON output. See `docs/linux-port.md` for prerequisites, build commands, and limitations.

let package = Package(
    name: "OpenUsage",
    products: [
        .executable(name: "openusage", targets: ["OpenUsageCLI"]),
        .library(name: "OpenUsage", targets: ["OpenUsage"])
    ],
    dependencies: [
        // CryptoKit does not exist on Linux. swift-crypto is Apple's API-compatible implementation,
        // so the provider sources keep calling `SHA256.hash(data:)` unchanged.
        .package(url: "https://github.com/apple/swift-crypto.git", from: "3.8.0")
    ],
    targets: [
        .target(
            name: "OpenUsage",
            dependencies: [
                .product(name: "Crypto", package: "swift-crypto")
            ],
            path: "Sources/OpenUsage",
            resources: [
                .copy("Resources/ProviderIcons"),
                .copy("Resources/pricing_supplement.json"),
                .copy("Resources/pricing_litellm_snapshot.json"),
                .copy("Resources/pricing_models_dev_snapshot.json")
            ],
            swiftSettings: [
                .swiftLanguageMode(.v6)
            ]
        ),
        .executableTarget(
            name: "OpenUsageCLI",
            dependencies: ["OpenUsage"],
            path: "Sources/OpenUsageCLI",
            swiftSettings: [
                .swiftLanguageMode(.v6)
            ]
        ),
        .testTarget(
            name: "OpenUsageTests",
            dependencies: ["OpenUsage"],
            path: "Tests/OpenUsageTests",
            swiftSettings: [
                .swiftLanguageMode(.v6)
            ]
        ),
        .testTarget(
            name: "OpenUsageCLITests",
            dependencies: ["OpenUsageCLI"],
            path: "Tests/OpenUsageCLITests",
            swiftSettings: [
                .swiftLanguageMode(.v6)
            ]
        )
    ]
)
