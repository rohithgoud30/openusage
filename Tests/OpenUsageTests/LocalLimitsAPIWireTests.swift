import XCTest
@testable import OpenUsage

final class LocalLimitsAPIWireTests: XCTestCase {
    private let fetchedAt = OpenUsageISO8601.date(from: "2026-07-13T01:39:30.000Z")!
    private let generatedAt = OpenUsageISO8601.date(from: "2026-07-13T01:40:00.000Z")!

    private func json(_ data: Data?) throws -> [String: Any] {
        try XCTUnwrap(JSONSerialization.jsonObject(with: XCTUnwrap(data)) as? [String: Any])
    }

    func testJSONStringLiteralEscapingRoundTripsControlCharacters() throws {
        let original = "path\\file \"quoted\"\nnext\tvalue"
        let escaped = LocalLimitsAPI.escapeJSONStringLiteral(original)
        let data = Data(#"{"message":"\#(escaped)"}"#.utf8)
        let decoded = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: String])

        XCTAssertEqual(decoded["message"], original)
    }

    func testKnownResourcesPreserveDescriptorOrderAndIncludeAbsentMetrics() throws {
        let provider = Provider(id: "codex", displayName: "Codex", icon: .providerMark("codex"))
        let session = WidgetDescriptor.percent(
            id: "codex.session", provider: provider, title: "Session"
        ).exportingLimit("session", unit: "percent")
        let weekly = WidgetDescriptor.percent(
            id: "codex.weekly", provider: provider, title: "Weekly"
        ).exportingLimit("weekly", unit: "percent")
        let credits = WidgetDescriptor.combined(
            id: "codex.credits", provider: provider, title: "Extra Usage", metricLabel: "Credits"
        )
        .exportingLimit(
            "credits", kind: .balance, unit: "credits",
            source: .value(kind: .count, label: "credits")
        )
        .exportingLimit(
            "creditValue", kind: .balance, unit: "usd",
            source: .value(kind: .dollars)
        )
        let snapshot = ProviderSnapshot(
            providerID: "codex",
            displayName: "Codex",
            lines: [.progress(label: "Weekly", used: 12, limit: 100, format: .percent)],
            refreshedAt: fetchedAt
        )
        let state = LocalUsageAPI.State(
            enabledOrderedIDs: ["codex"],
            knownIDs: ["codex"],
            snapshots: ["codex": snapshot],
            limitDescriptors: ["codex": [session, weekly, credits]],
            generatedAt: generatedAt
        )

        let root = try json(LocalUsageAPI.respond(method: "GET", path: "/v1/limits", state: state).body)
        let providers = try XCTUnwrap(root["providers"] as? [String: Any])
        let codex = try XCTUnwrap(providers["codex"] as? [String: Any])
        let known = try XCTUnwrap(codex["knownResources"] as? [[String: Any]])
        let resources = try XCTUnwrap(codex["resources"] as? [String: Any])

        XCTAssertEqual(known.compactMap { $0["key"] as? String }, [
            "session", "weekly", "credits", "creditValue"
        ])
        XCTAssertEqual(known.compactMap { $0["title"] as? String }, [
            "Session", "Weekly", "Extra Usage", "Extra Usage"
        ])
        XCTAssertEqual(known.compactMap { $0["kind"] as? String }, [
            "consumption", "consumption", "balance", "balance"
        ])
        XCTAssertTrue(known.allSatisfy { Set($0.keys) == Set(["key", "title", "kind"]) })
        XCTAssertEqual(Set(resources.keys), ["weekly"])
        XCTAssertNil(resources["session"], "a known resource without a metric remains absent")
        XCTAssertEqual((codex["links"] as? [[String: Any]])?.count, 0)
    }

    func testProviderAndErrorEntriesAlwaysCarryTheirLinksArrays() throws {
        let snapshot = ProviderSnapshot(
            providerID: "codex",
            displayName: "Codex",
            lines: [],
            refreshedAt: fetchedAt
        )
        let state = LocalUsageAPI.State(
            enabledOrderedIDs: ["codex", "opencode", "pi"],
            knownIDs: ["codex", "opencode", "pi"],
            snapshots: ["codex": snapshot],
            errors: ["opencode": "Not detected", "pi": "Unsupported"],
            displayNames: ["opencode": "OpenCode", "pi": "Pi"],
            links: [
                "codex": [
                    ProviderLink(label: "Status", url: "https://status.openai.com/"),
                    ProviderLink(label: "Dashboard", url: "https://chatgpt.com/codex/settings/usage")
                ],
                "opencode": [
                    ProviderLink(label: "Dashboard", url: "https://opencode.ai/")
                ]
            ],
            generatedAt: generatedAt
        )

        let root = try json(LocalUsageAPI.respond(method: "GET", path: "/v1/limits", state: state).body)
        let providers = try XCTUnwrap(root["providers"] as? [String: Any])
        let codex = try XCTUnwrap(providers["codex"] as? [String: Any])
        let providerLinks = try XCTUnwrap(codex["links"] as? [[String: Any]])
        let errors = try XCTUnwrap(root["errors"] as? [[String: Any]])
        let opencode = try XCTUnwrap(errors.first { $0["providerId"] as? String == "opencode" })
        let pi = try XCTUnwrap(errors.first { $0["providerId"] as? String == "pi" })

        XCTAssertEqual(providerLinks.compactMap { $0["label"] as? String }, ["Status", "Dashboard"])
        XCTAssertEqual(providerLinks.compactMap { $0["url"] as? String }, [
            "https://status.openai.com/",
            "https://chatgpt.com/codex/settings/usage"
        ])
        XCTAssertEqual((opencode["links"] as? [[String: Any]])?.first?["label"] as? String, "Dashboard")
        XCTAssertEqual((pi["links"] as? [[String: Any]])?.count, 0)
    }

    func testTrendCarriesOnlyDatedPointsAndIsOmittedWithoutDatedChartData() throws {
        let snapshots = [
            "codex": ProviderSnapshot(
                providerID: "codex",
                displayName: "Codex",
                lines: [.chart(label: "Usage Trend", points: [
                    MetricChartPoint(value: 0, label: "Jun 28", valueLabel: "0 tokens", date: "2026-06-28"),
                    MetricChartPoint(value: 42, label: "Jun 29", valueLabel: "42 tokens"),
                    MetricChartPoint(
                        value: 89_301_579,
                        label: "Jun 30",
                        valueLabel: "89.3M tokens",
                        date: "2026-06-30"
                    )
                ])],
                refreshedAt: fetchedAt
            ),
            "claude": ProviderSnapshot(
                providerID: "claude",
                displayName: "Claude",
                lines: [.chart(label: "Usage Trend", points: [
                    MetricChartPoint(value: 12, label: "Jun 30", valueLabel: "12 tokens")
                ])],
                refreshedAt: fetchedAt
            ),
            "grok": ProviderSnapshot(
                providerID: "grok",
                displayName: "Grok",
                lines: [],
                refreshedAt: fetchedAt
            ),
            "opencode": ProviderSnapshot(
                providerID: "opencode",
                displayName: "OpenCode",
                lines: [.chart(label: "Usage Trend", points: [])],
                refreshedAt: fetchedAt
            )
        ]
        let state = LocalUsageAPI.State(
            enabledOrderedIDs: ["codex", "claude", "grok", "opencode"],
            knownIDs: ["codex", "claude", "grok", "opencode"],
            snapshots: snapshots,
            generatedAt: generatedAt
        )

        let root = try json(LocalUsageAPI.respond(method: "GET", path: "/v1/limits", state: state).body)
        let providers = try XCTUnwrap(root["providers"] as? [String: Any])
        let codex = try XCTUnwrap(providers["codex"] as? [String: Any])
        let trend = try XCTUnwrap(codex["trend"] as? [[String: Any]])

        XCTAssertEqual(trend.compactMap { $0["date"] as? String }, ["2026-06-28", "2026-06-30"])
        XCTAssertEqual(trend.compactMap { $0["value"] as? Double }, [0, 89_301_579])
        XCTAssertTrue(trend.allSatisfy { Set($0.keys) == Set(["date", "value"]) })
        XCTAssertNil((providers["claude"] as? [String: Any])?["trend"])
        XCTAssertNil((providers["grok"] as? [String: Any])?["trend"])
        XCTAssertNil((providers["opencode"] as? [String: Any])?["trend"])
    }
}
