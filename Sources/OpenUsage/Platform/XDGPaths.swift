import Foundation

/// OpenUsage directories resolved from the XDG Base Directory environment.
enum XDGPaths {
    static var dataHome: URL {
        appDirectory(variable: "XDG_DATA_HOME", fallbackComponents: [".local", "share"])
    }

    static var configHome: URL {
        appDirectory(variable: "XDG_CONFIG_HOME", fallbackComponents: [".config"])
    }

    static var cacheHome: URL {
        appDirectory(variable: "XDG_CACHE_HOME", fallbackComponents: [".cache"])
    }

    static var stateHome: URL {
        appDirectory(variable: "XDG_STATE_HOME", fallbackComponents: [".local", "state"])
    }

    @discardableResult
    static func ensureDirectory(_ url: URL) throws -> URL {
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }

    private static func appDirectory(variable: String, fallbackComponents: [String]) -> URL {
        let base: URL
        if let value = ProcessInfo.processInfo.environment[variable]?
            .trimmingCharacters(in: .whitespacesAndNewlines),
           !value.isEmpty,
           (value as NSString).isAbsolutePath {
            base = URL(fileURLWithPath: value, isDirectory: true)
        } else {
            base = fallbackComponents.reduce(FileManager.default.homeDirectoryForCurrentUser) {
                $0.appendingPathComponent($1, isDirectory: true)
            }
        }
        return base.appendingPathComponent("openusage", isDirectory: true)
    }
}
