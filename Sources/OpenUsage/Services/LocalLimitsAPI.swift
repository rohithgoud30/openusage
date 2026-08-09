import Foundation

/// Machine-facing limits serializer shared by the one-shot CLI and local HTTP API.
/// Provider refresh/mapping remains the single source of truth; this edge only selects scalar resources
/// explicitly declared on `WidgetDescriptor` and gives them stable public names.
enum LocalLimitsAPI {
    static let schema = "openusage.limits.v1"

    static func encode(providerIDs: [String], state: LocalUsageAPI.State) -> Data {
        var providers: [String: WireProvider] = [:]
        for providerID in providerIDs {
            guard let snapshot = state.snapshots[providerID] else { continue }
            let descriptors = state.limitDescriptors[providerID] ?? []
            providers[providerID] = WireProvider(
                snapshot: snapshot,
                descriptors: descriptors,
                links: state.links[providerID] ?? [],
                generatedAt: state.generatedAt
            )
        }
        let errors = providerIDs.compactMap { providerID in
            state.errors[providerID].map {
                WireError(
                    providerID: providerID,
                    displayName: state.displayNames[providerID],
                    message: $0,
                    links: (state.links[providerID] ?? []).map(WireLink.init)
                )
            }
        }
        return encode(WireEnvelope(
            schema: schema,
            generatedAt: OpenUsageISO8601.string(from: state.generatedAt),
            providers: providers,
            errors: errors,
            spend: spend(providerIDs: providerIDs, snapshots: state.snapshots)
        ))
    }

    private static func spend(
        providerIDs: [String],
        snapshots: [String: ProviderSnapshot]
    ) -> WireSpend? {
        let providers = providerIDs.compactMap { providerID -> Provider? in
            guard let snapshot = snapshots[providerID] else { return nil }
            return Provider(
                id: snapshot.providerID,
                displayName: snapshot.displayName,
                icon: .providerMark(snapshot.providerID)
            )
        }

        let today = TotalSpendAggregator.total(for: .today, providers: providers, snapshots: snapshots)
        let yesterday = TotalSpendAggregator.total(for: .yesterday, providers: providers, snapshots: snapshots)
        let last30 = TotalSpendAggregator.total(for: .last30, providers: providers, snapshots: snapshots)
        guard !today.isEmpty || !yesterday.isEmpty || !last30.isEmpty else { return nil }

        return WireSpend(
            today: today.isEmpty ? nil : WireSpendPeriod(total: today),
            yesterday: yesterday.isEmpty ? nil : WireSpendPeriod(total: yesterday),
            last30Days: last30.isEmpty ? nil : WireSpendPeriod(total: last30)
        )
    }

    private static func encode(_ value: some Encodable) -> Data {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        do {
            return try encoder.encode(value)
        } catch {
            // These structs are plain Codable values, so this is unreachable in practice. If it ever
            // does happen, the old fallback returned an envelope with no providers and no errors —
            // indistinguishable from a healthy machine with nothing to report, which would send the
            // reader looking for a credential problem that does not exist. Say what actually broke.
            AppLog.error(.localAPI, "limits envelope encoding failed: \(error)")
            let message = "Could not encode the limits envelope: \(error.localizedDescription)"
            let escaped = escapeJSONStringLiteral(message)
            return Data(#"{"errors":[{"message":"\#(escaped)","providerId":"openusage"}],"providers":{},"schema":"\#(schema)"}"#.utf8)
        }
    }

    static func escapeJSONStringLiteral(_ value: String) -> String {
        var escaped = ""
        escaped.reserveCapacity(value.utf8.count)
        for scalar in value.unicodeScalars {
            switch scalar.value {
            case 0x5C:
                escaped += "\\\\"
            case 0x22:
                escaped += "\\\""
            case 0x00 ... 0x1F, 0x7F ... 0x9F:
                escaped += String(format: "\\u%04X", scalar.value)
            default:
                escaped.unicodeScalars.append(scalar)
            }
        }
        return escaped
    }

    private struct WireEnvelope: Encodable {
        let schema: String
        let generatedAt: String
        let providers: [String: WireProvider]
        let errors: [WireError]
        let spend: WireSpend?
    }

    private struct WireSpend: Encodable {
        let today: WireSpendPeriod?
        let yesterday: WireSpendPeriod?
        let last30Days: WireSpendPeriod?
    }

    private struct WireSpendPeriod: Encodable {
        let totalUSD: Double
        let providers: [WireSpendProvider]

        init(total: TotalSpend) {
            totalUSD = total.totalUSD
            providers = total.slices.map(WireSpendProvider.init)
        }
    }

    private struct WireSpendProvider: Encodable {
        let providerID: String
        let displayName: String
        let amountUSD: Double
        let tokens: Double
        let estimated: Bool

        init(slice: TotalSpendSlice) {
            providerID = slice.provider.id
            displayName = slice.title
            amountUSD = slice.amountUSD
            tokens = slice.tokenCount
            estimated = slice.estimated
        }

        enum CodingKeys: String, CodingKey {
            case providerID = "providerId"
            case displayName
            case amountUSD
            case tokens
            case estimated
        }
    }

    private struct WireError: Encodable {
        let providerID: String
        let displayName: String?
        let message: String
        let links: [WireLink]

        enum CodingKeys: String, CodingKey {
            case providerID = "providerId"
            case displayName
            case message
            case links
        }
    }

    private struct WireProvider: Encodable {
        let displayName: String
        let plan: String?
        let fetchedAt: String
        let expiresAt: String
        let stale: Bool
        let resources: [String: WireResource]
        let knownResources: [WireKnownResource]
        let links: [WireLink]
        let trend: [WireTrendPoint]?

        init(
            snapshot: ProviderSnapshot,
            descriptors: [WidgetDescriptor],
            links: [ProviderLink],
            generatedAt: Date
        ) {
            displayName = snapshot.displayName
            plan = snapshot.plan
            fetchedAt = OpenUsageISO8601.string(from: snapshot.refreshedAt)
            let expiry = snapshot.refreshedAt.addingTimeInterval(RefreshSetting.interval)
            expiresAt = OpenUsageISO8601.string(from: expiry)
            stale = generatedAt >= expiry
            knownResources = descriptors.flatMap { descriptor in
                descriptor.limitResources.map { resource in
                    WireKnownResource(key: resource.key, title: descriptor.title, kind: resource.kind)
                }
            }
            self.links = links.map(WireLink.init)

            var resources: [String: WireResource] = [:]
            for descriptor in descriptors {
                guard let line = snapshot.line(label: descriptor.metricLabel) else { continue }
                for resource in descriptor.limitResources {
                    if let value = WireResource(resource: resource, line: line) {
                        resources[resource.key] = value
                    }
                }
            }
            self.resources = resources

            let chartPoints = snapshot.lines.compactMap { line -> [MetricChartPoint]? in
                guard case .chart(_, let points, _) = line else { return nil }
                return points
            }.first ?? []
            let datedPoints = chartPoints.compactMap { point in
                point.date.map { WireTrendPoint(date: $0, value: point.value) }
            }
            trend = datedPoints.isEmpty ? nil : datedPoints
        }
    }

    private struct WireKnownResource: Encodable {
        let key: String
        let title: String
        let kind: LimitResourceDescriptor.Kind
    }

    private struct WireLink: Encodable {
        let label: String
        let url: String

        init(_ link: ProviderLink) {
            label = link.label
            url = link.url
        }
    }

    private struct WireTrendPoint: Encodable {
        let date: String
        let value: Double
    }

    private struct WireResource: Encodable {
        let kind: LimitResourceDescriptor.Kind
        let unit: String
        var used: Double?
        var available: Double?
        var limit: Double?
        var remaining: Double?
        var utilization: Double?
        var resetsAt: String?
        var windowSeconds: Double?
        var expiresAt: [String]?
        var estimated: Bool?

        init?(resource: LimitResourceDescriptor, line: MetricLine) {
            kind = resource.kind
            unit = Self.progressUnit(line) ?? resource.unit

            switch (resource.source, line) {
            case (.progress, .progress(_, let rawUsed, let rawLimit, _, let reset, let periodMs, _)):
                applyProgress(
                    used: rawUsed, limit: rawLimit, reset: reset, periodMs: periodMs,
                    resource: resource
                )

            case (.progressOrValue(_, _),
                  .progress(_, let rawUsed, let rawLimit, _, let reset, let periodMs, _)):
                applyProgress(
                    used: rawUsed, limit: rawLimit, reset: reset, periodMs: periodMs,
                    resource: resource
                )

            case (.value(let expectedKind, let expectedLabel),
                  .values(_, let values, _, let expiries, _, _)),
                 (.progressOrValue(let expectedKind, let expectedLabel),
                  .values(_, let values, _, let expiries, _, _)):
                guard let metric = values.first(where: { value in
                    value.kind == expectedKind && (expectedLabel == nil || value.label == expectedLabel)
                }) else { return nil }
                if resource.kind == .balance {
                    available = metric.number
                } else {
                    used = metric.number
                }
                expiresAt = expiries.isEmpty ? nil : expiries.sorted().map(OpenUsageISO8601.string(from:))
                estimated = resource.estimated || metric.estimated ? true : nil

            default:
                return nil
            }
        }

        /// A descriptor names the stable resource and supplies a fallback unit for value rows. Progress
        /// rows carry their actual runtime unit, which can vary by plan (for example Cursor Total Usage
        /// is percent on individual plans and requests on request-based Enterprise plans).
        private static func progressUnit(_ line: MetricLine) -> String? {
            guard case .progress(_, _, _, let format, _, _, _) = line else { return nil }
            switch format {
            case .percent:
                return "percent"
            case .dollars:
                return "usd"
            case .count(let suffix):
                return suffix.trimmingCharacters(in: .whitespacesAndNewlines).nilIfEmpty
            }
        }

        private mutating func applyProgress(
            used rawUsed: Double,
            limit rawLimit: Double,
            reset: Date?,
            periodMs: Int?,
            resource: LimitResourceDescriptor
        ) {
            let boundedLimit = max(0, rawLimit)
            let boundedUsed = max(0, rawUsed)
            used = resource.kind == .consumption ? boundedUsed : nil
            available = resource.kind == .balance ? boundedUsed : nil
            limit = boundedLimit
            remaining = max(0, boundedLimit - boundedUsed)
            utilization = boundedLimit > 0 ? boundedUsed / boundedLimit : nil
            resetsAt = reset.map(OpenUsageISO8601.string(from:))
            windowSeconds = periodMs.map { Double($0) / 1_000 }
            estimated = resource.estimated ? true : nil
        }
    }
}
