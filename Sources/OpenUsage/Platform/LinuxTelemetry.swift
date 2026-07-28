import Foundation

/// Testable transport seam retained for the daily-rollup core. Linux installs no production sink.
@MainActor
protocol TelemetrySink: AnyObject {
    func capture(_ event: String, _ properties: [String: Any])
    func setEnabled(_ enabled: Bool)
    func flush()
}
