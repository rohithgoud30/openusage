import XCTest
@testable import OpenUsage

final class KeychainAccessorTests: XCTestCase {
    /// Returns a fixed `ProcessResult` for any invocation — lets us drive the accessor's exit-code
    /// handling without a real Secret Service session.
    private struct StubRunner: ProcessRunning {
        let result: ProcessResult
        func run(executable: String, arguments: [String], environment: [String: String], timeout: TimeInterval) throws -> ProcessResult {
            result
        }
    }

    func testItemNotFoundExitReturnsNil() throws {
        // Exit 1 with empty stdout and stderr is secret-tool's legitimate "no credential stored" case.
        let accessor = SecretServiceKeychainAccessor(processRunner: StubRunner(
            result: ProcessResult(exitCode: 1, stdout: "", stderr: "")
        ))
        XCTAssertNil(try accessor.readGenericPassword(service: "Test"))
    }

    func testFailedLookupWithNonEmptyStderrThrowsReadFailed() {
        // An exit-1 lookup diagnostic is a real Secret Service failure and must not collapse into the
        // same nil as a genuinely absent credential.
        let stderr = "org.freedesktop.DBus.Error.UnknownObject: no such object path"
        let accessor = SecretServiceKeychainAccessor(processRunner: StubRunner(
            result: ProcessResult(exitCode: 1, stdout: "", stderr: stderr)
        ))
        XCTAssertThrowsError(try accessor.readGenericPassword(service: "Test")) { error in
            guard case KeychainError.readFailed(let message) = error else {
                return XCTFail("expected KeychainError.readFailed, got \(error)")
            }
            XCTAssertEqual(message, stderr)
        }
    }

    func testNonItemNotFoundFailureThrowsReadFailed() {
        // Another non-zero exit (locked service / access denied) must throw, not
        // collapse into the same nil as "no credential" — otherwise it gets mislabeled "not signed in".
        let accessor = SecretServiceKeychainAccessor(processRunner: StubRunner(
            result: ProcessResult(exitCode: 2, stdout: "", stderr: "Secret Service unavailable.")
        ))
        XCTAssertThrowsError(try accessor.readGenericPassword(service: "Test")) { error in
            guard case KeychainError.readFailed = error else {
                return XCTFail("expected KeychainError.readFailed, got \(error)")
            }
        }
    }

    func testFoundValueIsReturnedTrimmed() throws {
        let accessor = SecretServiceKeychainAccessor(processRunner: StubRunner(
            result: ProcessResult(exitCode: 0, stdout: "secret-token\n", stderr: "")
        ))
        XCTAssertEqual(try accessor.readGenericPassword(service: "Test"), "secret-token")
    }

    func testMissingSecretToolThrowsDependencyError() {
        let accessor = SecretServiceKeychainAccessor(processRunner: StubRunner(
            result: ProcessResult(exitCode: 127, stdout: "", stderr: "secret-tool: command not found")
        ))
        XCTAssertThrowsError(try accessor.readGenericPassword(service: "Test")) { error in
            guard case KeychainError.secretToolUnavailable = error else {
                return XCTFail("expected KeychainError.secretToolUnavailable, got \(error)")
            }
            XCTAssertTrue(error.localizedDescription.contains("secret-tool"))
            XCTAssertTrue(error.localizedDescription.contains("libsecret"))
        }
    }

    func testWriteUsesStoreAndSendsSecretOnStandardInput() throws {
        let runner = RecordingRunner()
        let accessor = SecretServiceKeychainAccessor(processRunner: runner)

        try accessor.writeGenericPassword(service: "Test", value: "secret-token")

        XCTAssertEqual(runner.executable, "secret-tool")
        XCTAssertEqual(runner.arguments, ["store", "--label=OpenUsage Test", "service", "Test"])
        XCTAssertEqual(runner.standardInput, Data("secret-token\n".utf8))
    }

    private final class RecordingRunner: ProcessRunning, @unchecked Sendable {
        var executable: String?
        var arguments: [String] = []
        var standardInput: Data?

        func run(
            executable: String,
            arguments: [String],
            environment: [String: String],
            timeout: TimeInterval
        ) throws -> ProcessResult {
            try run(
                executable: executable,
                arguments: arguments,
                environment: environment,
                timeout: timeout,
                standardInput: nil
            )
        }

        func run(
            executable: String,
            arguments: [String],
            environment: [String: String],
            timeout: TimeInterval,
            standardInput: Data?
        ) throws -> ProcessResult {
            self.executable = executable
            self.arguments = arguments
            self.standardInput = standardInput
            return ProcessResult(exitCode: 0, stdout: "", stderr: "")
        }
    }
}
