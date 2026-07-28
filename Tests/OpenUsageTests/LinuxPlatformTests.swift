import Foundation
import Glibc
import XCTest
@testable import OpenUsage

final class LinuxPlatformTests: XCTestCase {
    func testXDGPathsUseAbsoluteOverridesAndIgnoreRelativeValues() throws {
        let variable = "XDG_DATA_HOME"
        let original = ProcessInfo.processInfo.environment[variable]
        defer {
            if let original {
                setenv(variable, original, 1)
            } else {
                unsetenv(variable)
            }
        }

        let absolute = FileManager.default.temporaryDirectory
            .appendingPathComponent("OpenUsageTests.xdg.\(UUID().uuidString)", isDirectory: true)
        setenv(variable, absolute.path, 1)
        XCTAssertEqual(
            XDGPaths.dataHome.standardizedFileURL,
            absolute.appendingPathComponent("openusage", isDirectory: true).standardizedFileURL
        )

        setenv(variable, "relative/data", 1)
        XCTAssertEqual(
            XDGPaths.dataHome.standardizedFileURL,
            FileManager.default.homeDirectoryForCurrentUser
                .appendingPathComponent(".local/share/openusage", isDirectory: true)
                .standardizedFileURL
        )
    }

    func testDefaultsSuiteRoundTripsOnLinux() throws {
        let suite = "\(AppInfo.defaultsSuiteName).tests.\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }

        defaults.set("round-trip", forKey: "value")
        XCTAssertEqual(UserDefaults(suiteName: suite)?.string(forKey: "value"), "round-trip")
    }
}
