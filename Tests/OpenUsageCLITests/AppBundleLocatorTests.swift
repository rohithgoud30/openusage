import XCTest
@testable import OpenUsageCLI

final class AppBundleLocatorTests: XCTestCase {
    func testEnvironmentCanSelectDefaultsSuiteForDevelopment() {
        let located = AppBundleLocator.locate(
            executableURL: URL(fileURLWithPath: "/tmp/openusage"),
            environment: ["OPENUSAGE_DEFAULTS_SUITE": "com.example.dev"]
        )

        XCTAssertEqual(located.bundleIdentifier, "com.example.dev")

        let fallback = AppBundleLocator.locate(
            executableURL: URL(fileURLWithPath: "/tmp/openusage"),
            environment: [:]
        )
        XCTAssertEqual(fallback.bundleIdentifier, "openusage")
    }
}
