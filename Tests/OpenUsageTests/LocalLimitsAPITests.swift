import XCTest
@testable import OpenUsage

final class LocalLimitsAPITests: XCTestCase {
    private let fetchedAt = OpenUsageISO8601.date(from: "2026-07-13T01:39:30.000Z")!
    private let generatedAt = OpenUsageISO8601.date(from: "2026-07-13T01:40:00.000Z")!

    private func json(_ data: Data?) throws -> [String: Any] {
        try XCTUnwrap(JSONSerialization.jsonObject(with: XCTUnwrap(data)) as? [String: Any])
    }

    func testLimitsEnvelopeCarriesRawScalarsAndFreshnessWithoutUIPresentation() throws {
        let provider = Provider(id: "codex", displayName: "Codex", icon: .providerMark("codex"))
        let session = WidgetDescriptor.percent(id: "codex.session", provider: provider, title: "Session")
            .exportingLimit("session", unit: "percent")
        let credits = WidgetDescriptor.combined(
            id: "codex.credits", provider: provider, title: "Extra Usage", metricLabel: "Credits"
        )
        .exportingLimit("credits", kind: .balance, unit: "credits", source: .value(kind: .count, label: "credits"))
        .exportingLimit("creditValue", kind: .balance, unit: "usd", source: .value(kind: .dollars))
        let snapshot = ProviderSnapshot(
            providerID: "codex",
            displayName: "Codex",
            plan: "Pro 20x",
            lines: [
                .progress(
                    label: "Session", used: 42, limit: 100, format: .percent,
                    resetsAt: OpenUsageISO8601.date(from: "2026-07-13T06:00:00.000Z"),
                    periodDurationMs: 18_000_000,
                    colorHex: "#ff0000"
                ),
                .values(label: "Credits", values: [
                    MetricValue(number: 32.84, kind: .dollars),
                    MetricValue(number: 821, kind: .count, label: "credits")
                ]),
                .chart(label: "Usage Trend", points: [], note: "UI only")
            ],
            refreshedAt: fetchedAt
        )
        let state = LocalUsageAPI.State(
            enabledOrderedIDs: ["codex"],
            knownIDs: ["codex"],
            snapshots: ["codex": snapshot],
            limitDescriptors: ["codex": [session, credits]],
            generatedAt: generatedAt
        )

        let response = LocalUsageAPI.respond(method: "GET", path: "/v1/limits", state: state)
        let root = try json(response.body)
        let providerJSON = try XCTUnwrap((root["providers"] as? [String: Any])?["codex"] as? [String: Any])
        let resources = try XCTUnwrap(providerJSON["resources"] as? [String: Any])
        let sessionJSON = try XCTUnwrap(resources["session"] as? [String: Any])
        let creditsJSON = try XCTUnwrap(resources["credits"] as? [String: Any])

        XCTAssertEqual(response.status, 200)
        XCTAssertEqual(root["schema"] as? String, "openusage.limits.v1")
        XCTAssertEqual(root["generatedAt"] as? String, "2026-07-13T01:40:00.000Z")
        XCTAssertEqual(providerJSON["plan"] as? String, "Pro 20x")
        XCTAssertEqual(providerJSON["fetchedAt"] as? String, "2026-07-13T01:39:30.000Z")
        XCTAssertEqual(providerJSON["expiresAt"] as? String, "2026-07-13T01:44:30.000Z")
        XCTAssertEqual(providerJSON["stale"] as? Bool, false)
        XCTAssertEqual(sessionJSON["kind"] as? String, "consumption")
        XCTAssertEqual(sessionJSON["unit"] as? String, "percent")
        XCTAssertEqual(sessionJSON["used"] as? Double, 42)
        XCTAssertEqual(sessionJSON["limit"] as? Double, 100)
        XCTAssertEqual(sessionJSON["remaining"] as? Double, 58)
        XCTAssertEqual(try XCTUnwrap(sessionJSON["utilization"] as? Double), 0.42, accuracy: 0.000_001)
        XCTAssertEqual(sessionJSON["windowSeconds"] as? Double, 18_000)
        XCTAssertEqual(creditsJSON["kind"] as? String, "balance")
        XCTAssertEqual(creditsJSON["available"] as? Double, 821)
        XCTAssertNotNil(resources["creditValue"])
        XCTAssertNil(resources["Usage Trend"])
        XCTAssertNil(sessionJSON["color"])
        XCTAssertNil(sessionJSON["subtitle"])
        XCTAssertNil(sessionJSON["label"])

        var expiredState = state
        expiredState.generatedAt = fetchedAt.addingTimeInterval(RefreshSetting.interval)
        let expiredRoot = try json(LocalUsageAPI.respond(method: "GET", path: "/v1/limits", state: expiredState).body)
        let expiredProviders = try XCTUnwrap(expiredRoot["providers"] as? [String: Any])
        let expiredProvider = try XCTUnwrap(expiredProviders["codex"] as? [String: Any])
        XCTAssertEqual(expiredProvider["stale"] as? Bool, true)
    }

    func testUsageAndLimitsProjectTheSameRenderedSnapshot() throws {
        let provider = Provider(id: "codex", displayName: "Codex", icon: .providerMark("codex"))
        let session = WidgetDescriptor.percent(id: "codex.session", provider: provider, title: "Session")
            .exportingLimit("session", unit: "percent")
        let snapshot = ProviderSnapshot(
            providerID: "codex",
            displayName: "Codex",
            lines: [.progress(label: "Session", used: 73, limit: 100, format: .percent)],
            refreshedAt: fetchedAt
        )
        let state = LocalUsageAPI.State(
            enabledOrderedIDs: ["codex"],
            knownIDs: ["codex"],
            snapshots: ["codex": snapshot],
            limitDescriptors: ["codex": [session]],
            generatedAt: generatedAt
        )

        let usage = try XCTUnwrap(
            JSONSerialization.jsonObject(
                with: XCTUnwrap(LocalUsageAPI.respond(method: "GET", path: "/v1/usage", state: state).body)
            ) as? [[String: Any]]
        )
        let usageLine = try XCTUnwrap((usage.first?["lines"] as? [[String: Any]])?.first)
        let limitsRoot = try json(LocalUsageAPI.respond(method: "GET", path: "/v1/limits", state: state).body)
        let limitsProvider = try XCTUnwrap((limitsRoot["providers"] as? [String: Any])?["codex"] as? [String: Any])
        let limitsSession = try XCTUnwrap((limitsProvider["resources"] as? [String: Any])?["session"] as? [String: Any])

        XCTAssertEqual(usageLine["used"] as? Double, 73)
        XCTAssertEqual(limitsSession["used"] as? Double, 73)
    }

    func testLimitsEnvelopeCarriesScopedSpendPeriodsInProviderOrder() throws {
        let codex = ProviderSnapshot(
            providerID: "codex",
            displayName: "Codex Team",
            lines: [
                .values(label: "Today", values: [
                    MetricValue(number: 4, kind: .dollars, estimated: true),
                    MetricValue(number: 200_000, kind: .count, label: "tokens")
                ]),
                .values(label: "Last 30 Days", values: [
                    MetricValue(number: 12, kind: .dollars, estimated: true),
                    MetricValue(number: 600_000, kind: .count, label: "tokens")
                ])
            ],
            refreshedAt: fetchedAt
        )
        let claude = ProviderSnapshot(
            providerID: "claude",
            displayName: "Renamed Claude",
            lines: [
                .values(label: "Today", values: [
                    MetricValue(number: 6, kind: .dollars),
                    MetricValue(number: 300_000, kind: .count, label: "tokens")
                ]),
                .values(label: "Yesterday", values: [
                    MetricValue(number: 2, kind: .dollars),
                    MetricValue(number: 100_000, kind: .count, label: "tokens")
                ])
            ],
            refreshedAt: fetchedAt
        )
        let state = LocalUsageAPI.State(
            enabledOrderedIDs: ["codex", "claude"],
            knownIDs: ["codex", "claude"],
            snapshots: ["codex": codex, "claude": claude],
            generatedAt: generatedAt
        )

        let root = try json(LocalUsageAPI.respond(method: "GET", path: "/v1/limits", state: state).body)
        let spend = try XCTUnwrap(root["spend"] as? [String: Any])
        let today = try XCTUnwrap(spend["today"] as? [String: Any])
        let yesterday = try XCTUnwrap(spend["yesterday"] as? [String: Any])
        let last30Days = try XCTUnwrap(spend["last30Days"] as? [String: Any])
        let todayProviders = try XCTUnwrap(today["providers"] as? [[String: Any]])
        let yesterdayProviders = try XCTUnwrap(yesterday["providers"] as? [[String: Any]])
        let last30Providers = try XCTUnwrap(last30Days["providers"] as? [[String: Any]])

        XCTAssertEqual(Set(spend.keys), Set(["today", "yesterday", "last30Days"]))
        XCTAssertEqual(today["totalUSD"] as? Double, 10)
        XCTAssertEqual(todayProviders.compactMap { $0["providerId"] as? String }, ["codex", "claude"])
        XCTAssertEqual(todayProviders[0]["displayName"] as? String, "Codex Team")
        XCTAssertEqual(todayProviders[0]["amountUSD"] as? Double, 4)
        XCTAssertEqual(todayProviders[0]["tokens"] as? Double, 200_000)
        XCTAssertEqual(todayProviders[0]["estimated"] as? Bool, true)
        XCTAssertEqual(todayProviders[1]["displayName"] as? String, "Renamed Claude")
        XCTAssertEqual(todayProviders[1]["estimated"] as? Bool, false)
        XCTAssertEqual(yesterday["totalUSD"] as? Double, 2)
        XCTAssertEqual(yesterdayProviders.compactMap { $0["providerId"] as? String }, ["claude"])
        XCTAssertEqual(last30Days["totalUSD"] as? Double, 12)
        XCTAssertEqual(last30Providers.compactMap { $0["providerId"] as? String }, ["codex"])
    }

    func testLimitsEnvelopeOmitsSpendWhenNoPeriodHasContributors() throws {
        let snapshot = ProviderSnapshot(
            providerID: "codex",
            displayName: "Codex",
            lines: [
                .progress(label: "Session", used: 42, limit: 100, format: .percent),
                .values(label: "Credits", values: [MetricValue(number: 12, kind: .dollars)])
            ],
            refreshedAt: fetchedAt
        )
        let state = LocalUsageAPI.State(
            enabledOrderedIDs: ["codex"],
            knownIDs: ["codex"],
            snapshots: ["codex": snapshot],
            generatedAt: generatedAt
        )

        let root = try json(LocalUsageAPI.respond(method: "GET", path: "/v1/limits", state: state).body)

        XCTAssertNil(root["spend"])
    }

    func testSingleProviderLimitsRouteScopesSpendToRequestedProvider() throws {
        func snapshot(id: String, displayName: String, dollars: Double) -> ProviderSnapshot {
            ProviderSnapshot(
                providerID: id,
                displayName: displayName,
                lines: [.values(label: "Today", values: [
                    MetricValue(number: dollars, kind: .dollars),
                    MetricValue(number: dollars * 1_000, kind: .count, label: "tokens")
                ])],
                refreshedAt: fetchedAt
            )
        }

        let state = LocalUsageAPI.State(
            enabledOrderedIDs: ["claude", "codex"],
            knownIDs: ["claude", "codex"],
            snapshots: [
                "claude": snapshot(id: "claude", displayName: "Claude", dollars: 3),
                "codex": snapshot(id: "codex", displayName: "Codex", dollars: 7)
            ],
            generatedAt: generatedAt
        )

        let root = try json(LocalUsageAPI.respond(method: "GET", path: "/v1/limits/claude", state: state).body)
        let spend = try XCTUnwrap(root["spend"] as? [String: Any])
        let today = try XCTUnwrap(spend["today"] as? [String: Any])
        let providers = try XCTUnwrap(today["providers"] as? [[String: Any]])

        XCTAssertEqual(Set(spend.keys), Set(["today"]))
        XCTAssertEqual(today["totalUSD"] as? Double, 3)
        XCTAssertEqual(providers.compactMap { $0["providerId"] as? String }, ["claude"])
    }

    func testKnownProviderRouteUsesSameEnvelopeAndReportsMissingSnapshotAsEmpty() throws {
        var state = LocalUsageAPI.State(
            enabledOrderedIDs: [],
            knownIDs: ["codex"],
            snapshots: [:],
            generatedAt: generatedAt
        )
        // Known but never fetched → the shape never changes: 200 with an empty envelope.
        let pending = LocalUsageAPI.respond(method: "GET", path: "/v1/limits/codex", state: state)
        XCTAssertEqual(pending.status, 200)
        let pendingRoot = try json(pending.body)
        XCTAssertTrue((pendingRoot["providers"] as? [String: Any])?.isEmpty == true)
        XCTAssertEqual(LocalUsageAPI.respond(method: "GET", path: "/v1/limits/nope", state: state).status, 404)

        state.errors["codex"] = "Not logged in"
        state.displayNames["codex"] = "Codex"
        let failed = LocalUsageAPI.respond(method: "GET", path: "/v1/limits/codex", state: state)
        let root = try json(failed.body)
        let errors = try XCTUnwrap(root["errors"] as? [[String: Any]])
        XCTAssertEqual(failed.status, 200)
        XCTAssertTrue((root["providers"] as? [String: Any])?.isEmpty == true)
        XCTAssertEqual(errors.first?["providerId"] as? String, "codex")
        XCTAssertEqual(errors.first?["displayName"] as? String, "Codex")
        XCTAssertEqual(errors.first?["message"] as? String, "Not logged in")

        state.knownIDs.insert("unknown")
        state.errors["unknown"] = "Unavailable"
        let unknown = LocalUsageAPI.respond(method: "GET", path: "/v1/limits/unknown", state: state)
        let unknownRoot = try json(unknown.body)
        let unknownErrors = try XCTUnwrap(unknownRoot["errors"] as? [[String: Any]])
        XCTAssertNil(unknownErrors.first?["displayName"])
    }

    func testFlexibleConsumptionExportsUncappedValueWithoutInventingLimit() throws {
        let provider = Provider(id: "claude", displayName: "Claude", icon: .providerMark("claude"))
        let extra = WidgetDescriptor.boundedDollars(
            id: "claude.extra", provider: provider, title: "Extra Usage",
            metricLabel: "Extra usage spent", limit: 100
        ).exportingLimit("extraUsage", unit: "usd", source: .progressOrValue(kind: .dollars))
        let snapshot = ProviderSnapshot(
            providerID: "claude",
            displayName: "Claude",
            lines: [.values(label: "Extra usage spent", values: [MetricValue(number: 12.5, kind: .dollars)])],
            refreshedAt: fetchedAt
        )
        let state = LocalUsageAPI.State(
            enabledOrderedIDs: ["claude"],
            knownIDs: ["claude"],
            snapshots: ["claude": snapshot],
            limitDescriptors: ["claude": [extra]],
            generatedAt: generatedAt
        )

        let root = try json(LocalUsageAPI.respond(method: "GET", path: "/v1/limits", state: state).body)
        let providers = try XCTUnwrap(root["providers"] as? [String: Any])
        let claude = try XCTUnwrap(providers["claude"] as? [String: Any])
        let resources = try XCTUnwrap(claude["resources"] as? [String: Any])
        let resource = try XCTUnwrap(resources["extraUsage"] as? [String: Any])

        XCTAssertEqual(resource["used"] as? Double, 12.5)
        XCTAssertNil(resource["limit"])
        XCTAssertNil(resource["remaining"])
        XCTAssertNil(resource["utilization"])
    }

    func testProgressResourceUnitFollowsRuntimeMetricFormat() throws {
        let provider = Provider(id: "cursor", displayName: "Cursor", icon: .providerMark("cursor"))
        let total = WidgetDescriptor.percent(
            id: "cursor.usage", provider: provider, title: "Total Usage", metricLabel: "Total usage"
        ).exportingLimit("totalUsage", unit: "percent")
        let snapshot = ProviderSnapshot(
            providerID: "cursor",
            displayName: "Cursor",
            lines: [.progress(
                label: "Total usage", used: 37, limit: 750,
                format: .count(suffix: "requests")
            )],
            refreshedAt: fetchedAt
        )
        let state = LocalUsageAPI.State(
            enabledOrderedIDs: ["cursor"],
            knownIDs: ["cursor"],
            snapshots: ["cursor": snapshot],
            limitDescriptors: ["cursor": [total]],
            generatedAt: generatedAt
        )

        let root = try json(LocalUsageAPI.respond(method: "GET", path: "/v1/limits", state: state).body)
        let providers = try XCTUnwrap(root["providers"] as? [String: Any])
        let cursor = try XCTUnwrap(providers["cursor"] as? [String: Any])
        let resources = try XCTUnwrap(cursor["resources"] as? [String: Any])
        let resource = try XCTUnwrap(resources["totalUsage"] as? [String: Any])

        XCTAssertEqual(resource["unit"] as? String, "requests")
        XCTAssertEqual(resource["used"] as? Double, 37)
        XCTAssertEqual(resource["limit"] as? Double, 750)
    }

    @MainActor
    func testEveryProviderDeclaresTheApprovedPublicResourceKeys() async {
        let defaults = UserDefaults(suiteName: "LocalLimitsAPITests.\(UUID().uuidString)")!
        let registry = WidgetRegistry.from(ProviderCatalog.make(defaults: defaults))
        let actual = registry.limitDescriptorsByProvider.mapValues { descriptors in
            Set(descriptors.flatMap(\.limitResources).map(\.key))
        }
        let expected: [String: Set<String>] = [
            "claude": ["session", "weekly", "sonnet", "fable", "extraUsage"],
            "codex": ["session", "weekly", "spark", "sparkWeekly", "credits", "creditValue", "rateLimitResets"],
            "grok": ["weekly"],
            "opencode": ["session", "weekly", "monthly"]
        ]

        XCTAssertEqual(actual, expected)
    }
}
