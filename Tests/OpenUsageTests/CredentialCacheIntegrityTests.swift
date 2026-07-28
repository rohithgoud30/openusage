import XCTest
@testable import OpenUsage

final class CredentialSystemClientIntegrityTests: XCTestCase {
    func testReadTextIfPresentReturnsNilOnlyForMissingFile() async throws {
        let missing = FileManager.default.temporaryDirectory
            .appendingPathComponent("OpenUsageTests.missing.\(UUID().uuidString)")
        XCTAssertNil(try LocalTextFileAccessor().readTextIfPresent(missing.path))

        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("OpenUsageTests.directory.\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        XCTAssertThrowsError(try LocalTextFileAccessor().readTextIfPresent(directory.path))
    }

    func testSQLiteQueryDoesNotLaunchForMissingDatabase() async throws {
        let runner = CredentialCountingProcessRunner()
        let path = FileManager.default.temporaryDirectory
            .appendingPathComponent("OpenUsageTests.missing.\(UUID().uuidString).sqlite")

        XCTAssertNil(
            try SQLiteCLIAccessor(processRunner: runner)
                .queryValue(path: path.path, sql: "SELECT value FROM ItemTable LIMIT 1")
        )
        XCTAssertEqual(runner.callCount, 0)
        XCTAssertFalse(FileManager.default.fileExists(atPath: path.path))
    }

    func testSQLiteQueryOpensExistingDatabaseReadOnly() async throws {
        let database = FileManager.default.temporaryDirectory
            .appendingPathComponent("OpenUsageTests.existing.\(UUID().uuidString).sqlite")
        try Data().write(to: database)
        defer { try? FileManager.default.removeItem(at: database) }
        let runner = CredentialCountingProcessRunner()

        XCTAssertNil(
            try SQLiteCLIAccessor(processRunner: runner)
                .queryValue(path: database.path, sql: "SELECT value FROM ItemTable LIMIT 1")
        )
        XCTAssertEqual(runner.callCount, 1)
        XCTAssertTrue(runner.lastArguments.contains("-readonly"))
    }
}

@MainActor
final class UnsupportedProviderTests: XCTestCase {
    func testUnsupportedProvidersStayVisibleInCatalogOrder() async {
        XCTAssertEqual(
            ProviderCatalog.make().map(\.provider.id),
            [
                "claude", "codex", "grok", "opencode",
                "antigravity", "copilot", "cursor", "devin", "openrouter", "pi", "zai"
            ]
        )
    }

    func testUnsupportedProvidersHaveNoCredentialProbeAndFailLoudly() async {
        let providers: [any ProviderRuntime] = [
            UnsupportedAntigravityProvider(),
            UnsupportedCopilotProvider(),
            UnsupportedCursorProvider(),
            UnsupportedDevinProvider(),
            UnsupportedOpenRouterProvider(),
            UnsupportedPiProvider(),
            UnsupportedZAIProvider()
        ]

        for provider in providers {
            let hasCredentials = await provider.hasLocalCredentials()
            XCTAssertFalse(hasCredentials, provider.provider.id)
            let snapshot = await provider.refresh()
            XCTAssertEqual(snapshot.errorCategory, .notAvailable, provider.provider.id)
            guard case .badge(_, let message, _, _)? = snapshot.lines.first else {
                return XCTFail("expected error badge for \(provider.provider.id)")
            }
            XCTAssertTrue(message.contains("unsupported on Linux"), message)
            XCTAssertTrue(message.contains("credential source"), message)
        }
    }
}

private final class CredentialCountingProcessRunner: ProcessRunning, @unchecked Sendable {
    private(set) var callCount = 0
    private(set) var lastArguments: [String] = []

    func run(
        executable: String,
        arguments: [String],
        environment: [String: String],
        timeout: TimeInterval
    ) throws -> ProcessResult {
        callCount += 1
        lastArguments = arguments
        return ProcessResult(exitCode: 0, stdout: "", stderr: "")
    }
}
