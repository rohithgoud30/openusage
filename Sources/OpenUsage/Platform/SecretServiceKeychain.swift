import Foundation

/// Generic-password storage backed by the freedesktop Secret Service command-line client.
struct SecretServiceKeychainAccessor: KeychainAccessing {
    let processRunner: ProcessRunning

    init(processRunner: ProcessRunning = SystemProcessRunner()) {
        self.processRunner = processRunner
    }

    func readGenericPassword(service: String) throws -> String? {
        try readPassword(attributes: ["service", service], service: service)
    }

    func readGenericPasswordForCurrentUser(service: String) throws -> String? {
        try readPassword(
            attributes: ["service", service, "account", currentUserAccount()],
            service: service
        )
    }

    func readGenericPassword(service: String, account: String) throws -> String? {
        try readPassword(
            attributes: ["service", service, "account", account],
            service: service
        )
    }

    func writeGenericPassword(service: String, value: String) throws {
        try writePassword(
            attributes: ["service", service],
            label: "OpenUsage \(service)",
            value: value
        )
    }

    func writeGenericPasswordForCurrentUser(service: String, value: String) throws {
        try writePassword(
            attributes: ["service", service, "account", currentUserAccount()],
            label: "OpenUsage \(service)",
            value: value
        )
    }

    private func readPassword(attributes: [String], service: String) throws -> String? {
        let result = try runSecretTool(arguments: ["lookup"] + attributes)
        guard result.succeeded else {
            if result.exitCode == 1,
               result.stdout.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
               result.stderr.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                return nil
            }
            AppLog.warn(.keychain, "Secret Service read failed for service '\(service)' (exit \(result.exitCode))")
            throw KeychainError.readFailed(result.stderr)
        }
        let value = result.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        return value.isEmpty ? nil : value
    }

    private func writePassword(attributes: [String], label: String, value: String) throws {
        let result = try runSecretTool(
            arguments: ["store", "--label=\(label)"] + attributes,
            standardInput: Data("\(value)\n".utf8)
        )
        guard result.succeeded else {
            throw KeychainError.writeFailed(result.stderr)
        }
    }

    private func runSecretTool(arguments: [String], standardInput: Data? = nil) throws -> ProcessResult {
        do {
            let result = try processRunner.run(
                executable: "secret-tool",
                arguments: arguments,
                environment: [:],
                timeout: 5,
                standardInput: standardInput
            )
            if result.exitCode == 126 || result.exitCode == 127 {
                AppLog.error(.keychain, KeychainError.secretToolUnavailable.localizedDescription)
                throw KeychainError.secretToolUnavailable
            }
            return result
        } catch let error as KeychainError {
            throw error
        } catch {
            AppLog.error(.keychain, KeychainError.secretToolUnavailable.localizedDescription)
            throw KeychainError.secretToolUnavailable
        }
    }

    private func currentUserAccount() -> String {
        ProcessInfo.processInfo.environment["USER"]?
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .nilIfEmpty
            ?? NSUserName()
    }
}
