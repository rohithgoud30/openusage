import Foundation
import Observation

enum XDGAutostart {
    static var desktopFileURL: URL {
        XDGPaths.configHome
            .deletingLastPathComponent()
            .appendingPathComponent("autostart", isDirectory: true)
            .appendingPathComponent("openusage.desktop")
    }

    static func isEnabled() -> Bool {
        let url = desktopFileURL
        guard FileManager.default.fileExists(atPath: url.path) else { return false }
        do {
            let contents = try String(contentsOf: url, encoding: .utf8)
            return !contents.split(whereSeparator: \.isNewline).contains { line in
                let parts = line.split(separator: "=", maxSplits: 1)
                guard parts.count == 2,
                      parts[0].trimmingCharacters(in: .whitespaces) == "X-GNOME-Autostart-enabled"
                else {
                    return false
                }
                return parts[1].trimmingCharacters(in: .whitespaces).lowercased() == "false"
            }
        } catch {
            AppLog.error(.config, "failed to read XDG autostart file: \(error.localizedDescription)")
            return false
        }
    }

    static func setEnabled(_ enabled: Bool) throws {
        let url = desktopFileURL
        if !enabled {
            guard FileManager.default.fileExists(atPath: url.path) else { return }
            try FileManager.default.removeItem(at: url)
            return
        }

        try XDGPaths.ensureDirectory(url.deletingLastPathComponent())
        let executable = Bundle.main.executableURL
            ?? URL(fileURLWithPath: CommandLine.arguments.first ?? "openusage-tray")
        let contents = """
        [Desktop Entry]
        Type=Application
        Name=OpenUsage
        Exec=\(desktopExec(executable.path))
        X-GNOME-Autostart-enabled=true

        """
        try Data(contents.utf8).write(to: url, options: .atomic)
    }

    private static func desktopExec(_ path: String) -> String {
        guard path.contains(where: { $0.isWhitespace || $0 == "\"" || $0 == "\\" }) else {
            return path
        }
        return "\"\(path.replacingOccurrences(of: "\\", with: "\\\\").replacingOccurrences(of: "\"", with: "\\\""))\""
    }
}

@MainActor
@Observable
final class LaunchAtLoginSetting {
    static let failureMessage = "Linux couldn't update Launch at Login. Check the XDG autostart directory."

    private(set) var isEnabled: Bool
    private(set) var errorMessage: String?

    @ObservationIgnored private let currentStatus: () -> Bool
    @ObservationIgnored private let setEnabled: (Bool) throws -> Void

    init(
        currentStatus: @escaping () -> Bool = XDGAutostart.isEnabled,
        setEnabled: @escaping (Bool) throws -> Void = XDGAutostart.setEnabled
    ) {
        self.currentStatus = currentStatus
        self.setEnabled = setEnabled
        self.isEnabled = currentStatus()
    }

    func update(to enabled: Bool) {
        let previous = isEnabled
        isEnabled = enabled
        errorMessage = nil
        do {
            try setEnabled(enabled)
            isEnabled = currentStatus()
        } catch {
            isEnabled = previous
            errorMessage = Self.failureMessage
            AppLog.error(.config, "failed to update XDG autostart: \(error.localizedDescription)")
        }
    }
}
