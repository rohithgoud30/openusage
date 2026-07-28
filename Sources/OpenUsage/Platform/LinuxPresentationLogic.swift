import Foundation
import Observation

/// Pure fill geometry retained for the Linux tray renderer.
enum MenuBarBarGeometry {
    struct Fill: Equatable {
        let fillW: CGFloat
        let remainderW: CGFloat
        let dividerX: CGFloat?
    }

    static func visualFraction(_ fraction: Double) -> Double {
        guard fraction.isFinite else { return 0 }
        let clamped = min(1, max(0, fraction))
        if clamped > 0.7, clamped < 1 {
            let remainder = 1 - clamped
            let quantized = min(1, (remainder / 0.15).rounded(.up) * 0.15)
            return max(0, 1 - quantized)
        }
        return clamped
    }

    static func fill(trackW: CGFloat, fraction: Double) -> Fill {
        guard fraction.isFinite, fraction > 0 else {
            return Fill(fillW: 0, remainderW: 0, dividerX: nil)
        }
        let visual = visualFraction(fraction)
        if visual >= 1 { return Fill(fillW: trackW, remainderW: 0, dividerX: nil) }
        let minVisible = max(4, (trackW * 0.2).rounded())
        let maxFillW = max(1, trackW - minVisible)
        let fillW = max(1, min(maxFillW, (trackW * CGFloat(visual)).rounded()))
        let trueRemainder = trackW - fillW
        let remainderW = min(trackW - 1, max(trueRemainder, minVisible))
        return Fill(fillW: fillW, remainderW: remainderW, dividerX: trackW - remainderW)
    }
}

enum ModelUsageDetail {
    static func shares(for models: [ModelUsageEntry]) -> [Double] {
        let allPriced = models.allSatisfy { $0.costUSD != nil }
        if allPriced {
            let costTotal = models.reduce(0.0) { $0 + ($1.costUSD ?? 0) }
            if costTotal > 0 {
                return models.map { min(max(($0.costUSD ?? 0) / costTotal, 0), 1) }
            }
        }
        let tokenTotal = models.reduce(0) { $0 + $1.totalTokens }
        guard tokenTotal > 0 else { return models.map { _ in 0 } }
        return models.map { min(max(Double($0.totalTokens) / Double(tokenTotal), 0), 1) }
    }

    static func wholePercents(_ shares: [Double]) -> [Int] {
        guard shares.contains(where: { $0 > 0 }) else { return shares.map { _ in 0 } }
        let raw = shares.map { $0 * 100 }
        var percents = raw.map { Int($0.rounded(.down)) }
        var leftover = 100 - percents.reduce(0, +)
        guard leftover > 0 else { return percents }
        let byRemainder = raw.indices.sorted {
            let lhs = raw[$0] - raw[$0].rounded(.down)
            let rhs = raw[$1] - raw[$1].rounded(.down)
            return lhs == rhs ? $0 < $1 : lhs > rhs
        }
        for index in byRemainder where leftover > 0 {
            percents[index] += 1
            leftover -= 1
        }
        return percents
    }
}

@MainActor
@Observable
final class HoverPopoverState {
    var isPresented = false
    private(set) var overInline = false
    @ObservationIgnored private var overDetail = false
    @ObservationIgnored private var pinned = false
    var isPinned: Bool { pinned }
    @ObservationIgnored private var showTask: Task<Void, Never>?
    @ObservationIgnored private var hideTask: Task<Void, Never>?

    private let revealDelay: Duration
    private let hideGrace: Duration

    init(revealDelay: Duration = .milliseconds(400), hideGrace: Duration = .milliseconds(180)) {
        self.revealDelay = revealDelay
        self.hideGrace = hideGrace
    }

    func inlineHover(_ active: Bool) {
        if overInline != active { overInline = active }
        active ? scheduleShow() : scheduleHide()
    }

    func detailHover(_ inside: Bool) {
        overDetail = inside
        if inside {
            hideTask?.cancel()
            hideTask = nil
        } else {
            scheduleHide()
        }
    }

    func setPinned(_ active: Bool) {
        guard pinned != active else { return }
        pinned = active
        if active {
            hideTask?.cancel()
            hideTask = nil
        } else {
            scheduleHide()
        }
    }

    func dismiss() {
        showTask?.cancel()
        hideTask?.cancel()
        showTask = nil
        hideTask = nil
        overInline = false
        overDetail = false
        pinned = false
        isPresented = false
    }

    private func scheduleShow() {
        hideTask?.cancel()
        hideTask = nil
        guard !isPresented, showTask == nil else { return }
        let delay = revealDelay
        showTask = Task { [weak self] in
            try? await Task.sleep(for: delay)
            guard let self, !Task.isCancelled else { return }
            if overInline { isPresented = true }
            showTask = nil
        }
    }

    private func scheduleHide() {
        guard !pinned else { return }
        showTask?.cancel()
        showTask = nil
        hideTask?.cancel()
        let delay = hideGrace
        hideTask = Task { [weak self] in
            try? await Task.sleep(for: delay)
            guard let self, !Task.isCancelled else { return }
            if !overInline, !overDetail, !pinned { isPresented = false }
            hideTask = nil
        }
    }
}

enum RateLimitResetsDetail {
    enum Content: Equatable {
        case timeline([Entry])
        case unknownExpiries(count: Int)
        case empty
    }

    struct Entry: Identifiable, Equatable {
        let id: Int
        let number: Int
        let date: Date
        let severity: WidgetData.MeterSeverity
        let time: String
        let countdown: String?

        var accessibilityLabel: String {
            "Reset \(number), \(time)" + (countdown.map { ", expires in \($0)" } ?? "")
        }
    }

    static func content(count: Int, expiries: [Date], now: Date = Date()) -> Content {
        let entries = entries(from: expiries, now: now)
        if !entries.isEmpty { return .timeline(entries) }
        if count > 0 { return .unknownExpiries(count: count) }
        return .empty
    }

    static func entries(from expiries: [Date], now: Date = Date()) -> [Entry] {
        expiries.sorted().enumerated().map { index, date in
            let relative = Formatters.whenLabel(at: date, mode: .relative, now: now)
            let absolute = Formatters.whenLabel(at: date, mode: .absolute, now: now)
            let imminent = relative == nil || relative == Formatters.imminent
            return Entry(
                id: index,
                number: index + 1,
                date: date,
                severity: WidgetData.expirySeverity(secondsRemaining: date.timeIntervalSince(now)),
                time: (imminent || absolute == nil) ? "Expiring soon" : absolute!,
                countdown: imminent ? nil : relative
            )
        }
    }
}
