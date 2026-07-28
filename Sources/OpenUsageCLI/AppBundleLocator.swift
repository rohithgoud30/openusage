import Foundation
import OpenUsage

struct AppBundleLocator: Sendable {
    let bundleIdentifier: String
    let version: String?

    static func locate(
        executableURL: URL = Bundle.main.executableURL ?? URL(fileURLWithPath: CommandLine.arguments[0]),
        environment: [String: String] = ProcessInfo.processInfo.environment
    ) -> AppBundleLocator {
        _ = executableURL
        if let suite = environment["OPENUSAGE_DEFAULTS_SUITE"], !suite.isEmpty {
            return AppBundleLocator(bundleIdentifier: suite, version: AppInfo.version)
        }

        return AppBundleLocator(
            bundleIdentifier: AppInfo.defaultsSuiteName,
            version: AppInfo.version
        )
    }
}
