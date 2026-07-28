import Foundation

enum UnsupportedProviderError: Error, LocalizedError, Equatable, Sendable {
    case unavailable(provider: String, credentialSource: String)

    var errorDescription: String? {
        switch self {
        case .unavailable(let provider, let credentialSource):
            "\(provider) is unsupported on Linux because its credential source has no Linux equivalent: \(credentialSource)."
        }
    }
}

@MainActor
class UnsupportedProviderRuntime: ProviderRuntime {
    let provider: Provider
    let credentialSource: String
    var widgetDescriptors: [WidgetDescriptor] { [] }

    init(provider: Provider, credentialSource: String) {
        self.provider = provider
        self.credentialSource = credentialSource
    }

    func hasLocalCredentials() async -> Bool {
        false
    }

    func refresh() async -> ProviderSnapshot {
        ProviderSnapshot.error(
            provider: provider,
            error: UnsupportedProviderError.unavailable(
                provider: provider.displayName,
                credentialSource: credentialSource
            )
        )
    }
}

@MainActor
final class UnsupportedAntigravityProvider: UnsupportedProviderRuntime {
    init() {
        super.init(
            provider: Provider(id: "antigravity", displayName: "Antigravity", icon: .providerMark("antigravity")),
            credentialSource: "the Antigravity login item in the macOS Keychain"
        )
    }
}

@MainActor
final class UnsupportedCopilotProvider: UnsupportedProviderRuntime {
    init() {
        super.init(
            provider: Provider(
                id: "copilot",
                displayName: "Copilot",
                icon: .providerMark("copilot"),
                links: [
                    .init(label: "Status", url: "https://www.githubstatus.com/"),
                    .init(label: "Dashboard", url: "https://github.com/settings/billing")
                ]
            ),
            credentialSource: "the GitHub CLI login item in the macOS Keychain"
        )
    }
}

@MainActor
final class UnsupportedCursorProvider: UnsupportedProviderRuntime {
    init() {
        super.init(
            provider: Provider(
                id: "cursor",
                displayName: "Cursor",
                icon: .providerMark("cursor"),
                links: [
                    .init(label: "Status", url: "https://status.cursor.com/"),
                    .init(label: "Dashboard", url: "https://www.cursor.com/dashboard")
                ]
            ),
            credentialSource: "Cursor's macOS state.vscdb path and macOS Keychain items"
        )
    }
}

@MainActor
final class UnsupportedDevinProvider: UnsupportedProviderRuntime {
    init() {
        super.init(
            provider: Provider(
                id: "devin",
                displayName: "Devin",
                icon: .providerMark("devin"),
                links: [.init(label: "Dashboard", url: "https://app.devin.ai/settings/plans")]
            ),
            credentialSource: "Devin's Electron state.vscdb at its macOS Application Support path"
        )
    }
}

@MainActor
final class UnsupportedOpenRouterProvider: UnsupportedProviderRuntime {
    init() {
        super.init(
            provider: Provider(
                id: "openrouter",
                displayName: "OpenRouter",
                icon: .providerMark("openrouter"),
                links: [
                    .init(label: "Activity", url: "https://openrouter.ai/activity"),
                    .init(label: "Credits", url: "https://openrouter.ai/settings/credits")
                ]
            ),
            credentialSource: "the API-key settings managed by the deleted macOS app"
        )
    }
}

@MainActor
final class UnsupportedPiProvider: UnsupportedProviderRuntime {
    init() {
        super.init(
            provider: Provider(id: "pi", displayName: "Pi", icon: .providerMark("pi")),
            credentialSource: "Pi's usage and credential files at macOS-only paths"
        )
    }
}

@MainActor
final class UnsupportedZAIProvider: UnsupportedProviderRuntime {
    init() {
        super.init(
            provider: Provider(
                id: "zai",
                displayName: "Z.ai",
                icon: .providerMark("zai"),
                links: [
                    .init(label: "Dashboard", url: "https://z.ai/manage-apikey/coding-plan/personal/my-plan"),
                    .init(label: "API Keys", url: "https://z.ai/manage-apikey/apikey-list")
                ]
            ),
            credentialSource: "the API-key settings managed by the deleted macOS app"
        )
    }
}
