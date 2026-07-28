import Foundation
import Glibc
import XCTest
@testable import OpenUsage

final class LinuxPlatformTests: XCTestCase {
    private static let flushHelperEnvironmentKey = "OPENUSAGE_DEFAULTS_FLUSH_TEST_HELPER"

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

    func testFlushToDiskPersistsDefaultsSuitePlist() throws {
        if ProcessInfo.processInfo.environment[Self.flushHelperEnvironmentKey] == "1" {
            try assertFlushPersistsDefaultsSuitePlist()
            return
        }

        let configDirectory = FileManager.default.temporaryDirectory
            .appendingPathComponent("OpenUsageTests.defaults.\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: configDirectory, withIntermediateDirectories: true)
        defer {
            do {
                try FileManager.default.removeItem(at: configDirectory)
            } catch {
                XCTFail("Failed to remove temporary defaults directory: \(error)")
            }
        }

        let process = Process()
        process.executableURL = URL(fileURLWithPath: CommandLine.arguments[0]).standardizedFileURL
        process.arguments = ["OpenUsageTests.LinuxPlatformTests/testFlushToDiskPersistsDefaultsSuitePlist"]
        var environment = ProcessInfo.processInfo.environment
        environment["XDG_CONFIG_HOME"] = configDirectory.path
        environment[Self.flushHelperEnvironmentKey] = "1"
        process.environment = environment
        let outputPipe = Pipe()
        process.standardOutput = outputPipe
        process.standardError = outputPipe
        try process.run()
        process.waitUntilExit()

        let output = String(
            decoding: outputPipe.fileHandleForReading.readDataToEndOfFile(),
            as: UTF8.self
        )
        XCTAssertEqual(
            process.terminationStatus,
            0,
            "Defaults flush helper failed:\n\(output)"
        )
    }

    private func assertFlushPersistsDefaultsSuitePlist() throws {
        let configPath = try XCTUnwrap(ProcessInfo.processInfo.environment["XDG_CONFIG_HOME"])
        let configDirectory = URL(fileURLWithPath: configPath, isDirectory: true)
        let suite = "\(AppInfo.defaultsSuiteName).flush-tests.\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        let plistURL = configDirectory.appendingPathComponent("\(suite).plist")
        defer {
            defaults.removePersistentDomain(forName: suite)
            defaults.flushToDisk()
        }

        defaults.set("persisted", forKey: "value")
        defaults.flushToDisk()

        let data = try Data(contentsOf: plistURL)
        let plist = try XCTUnwrap(
            PropertyListSerialization.propertyList(from: data, format: nil) as? [String: Any]
        )
        XCTAssertEqual(plist["value"] as? String, "persisted")
    }
}
