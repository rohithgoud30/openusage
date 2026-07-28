import Foundation
import Observation

/// A provider's copied vector mark, keyed by provider id.
struct IconSource: Hashable, Sendable {
    let providerID: String

    static func providerMark(_ providerID: String) -> IconSource {
        IconSource(providerID: providerID)
    }
}

struct ProviderMark: Hashable, Sendable {
    let path: String
}

/// Loads provider SVG path data without depending on a UI rendering framework.
@MainActor
enum ProviderMarks {
    private static var cache: [String: ProviderMark] = [:]
    private static var missing: Set<String> = []

    static func mark(for id: String) -> ProviderMark? {
        if let cached = cache[id] { return cached }
        if missing.contains(id) { return nil }
        guard let url = Bundle.openUsageResources.url(
            forResource: id,
            withExtension: "svg",
            subdirectory: "ProviderIcons"
        ),
        let text = try? String(contentsOf: url, encoding: .utf8),
        let path = extractPathData(text) else {
            missing.insert(id)
            return nil
        }
        let mark = ProviderMark(path: path)
        cache[id] = mark
        return mark
    }

    private static func extractPathData(_ svg: String) -> String? {
        var values: [String] = []
        var searchStart = svg.startIndex
        while let start = svg[searchStart...].range(of: "d=\"") {
            let rest = svg[start.upperBound...]
            guard let end = rest.firstIndex(of: "\"") else { break }
            values.append(String(rest[..<end]))
            searchStart = end
        }
        return values.isEmpty ? nil : values.joined(separator: " ")
    }
}

enum PopoverScreen: Hashable, Sendable {
    case dashboard
    case customize
    case settings

    var slideRank: Int {
        switch self {
        case .dashboard: 0
        case .customize: 1
        case .settings: 2
        }
    }
}

@MainActor
@Observable
final class PopoverNavigationStore {
    var screen = PopoverScreen.dashboard {
        didSet {
            guard screen != oldValue else { return }
            screenSlideFrom = oldValue
            screenSlideID += 1
            if screen != .customize { customizeProviderID = nil }
        }
    }
    private(set) var screenSlideFrom = PopoverScreen.dashboard
    private(set) var screenSlideID = 0
    var isEditing: Bool {
        get { screen == .customize }
        set { screen = newValue ? .customize : .dashboard }
    }
    var customizeProviderID: String?
}

@MainActor
@Observable
final class TransientNotice<Value> {
    private(set) var value: Value
    private(set) var trigger = 0

    private let clearedValue: Value
    private let timeout: Duration
    @ObservationIgnored private var clearTask: Task<Void, Never>?

    init(clearedValue: Value, timeout: Duration) {
        self.value = clearedValue
        self.clearedValue = clearedValue
        self.timeout = timeout
    }

    func present(_ newValue: Value) {
        value = newValue
        trigger += 1
        clearTask?.cancel()
        let timeout = self.timeout
        clearTask = Task { [weak self] in
            try? await Task.sleep(for: timeout)
            guard let self, !Task.isCancelled else { return }
            value = clearedValue
        }
    }

    func clear() {
        value = clearedValue
        clearTask?.cancel()
        clearTask = nil
    }
}

/// Linux has no desktop-neutral API for detecting compositor screen capture.
enum ScreenCaptureProbe {
    static func isScreenCaptured() -> Bool {
        false
    }

    @MainActor
    static func installChangeNotifications(_ handler: @escaping @Sendable () -> Void) {
        _ = handler
        AppLog.warn(.menubar, "screen-capture detection is unavailable on Linux")
    }
}
