# Adding a Provider

Read the [architecture overview](architecture.md) first.

## Provider structure

A supported provider is a Swift module under `Sources/OpenUsage/Providers/<Name>/` conforming to
`ProviderRuntime`. It normally has:

- An **auth store** that reads credentials already on the machine.
- A **usage client** that calls the provider API, or a local scanner when usage is file-backed.
- A **mapper** that normalizes the result.

Besides `refresh()`, every provider implements `hasLocalCredentials()`: a cheap local-only probe using
the same files and Secret Service entries as the refresh path. It must not make network calls. Reuse
the auth-store loaders and the same credential-usability checks instead of creating a parallel path.

## Metric contract

`refresh()` returns a `ProviderSnapshot` containing `MetricLine` values:

- **`.progress`** — a bounded value with `used`, `limit`, a format, and optional reset/window data.
- **`.values`** — one or more raw numeric `MetricValue`s for unbounded values such as spend or
  credits. Formatting belongs at the display edge; consumers must not recover numbers from display
  strings.
- **`.badge`** — a short state such as a pay-as-you-go status.
- **`.chart`** — dated numeric points.
- **`.text`** — a provider notice preserved by the legacy response shape. Prefer typed numeric cases
  for descriptor-backed values.

Attach `LimitResourceDescriptor`s with `exportingLimit` for every scalar that should appear in
`openusage.limits.v1`. Set the snapshot plan when the provider exposes one.

On failure, return `ProviderSnapshot.error(provider:error:)` with a typed provider error where
possible. Use the message-only factory only when no typed error applies, and never silently return
empty or stale data for a real failure.

## Steps

1. Check open issues and `docs/providers/` for existing work.
2. Add the module with its auth store, client or scanner, mapper, `refresh()`, and
   `hasLocalCredentials()`.
3. Declare `WidgetDescriptor`s and stable limit-resource keys.
4. Register the runtime in `ProviderCatalog`, keeping supported providers before the explicit
   unsupported Linux stubs.
5. If the tray should give it a fixed leading position, update `provider_rank` in
   `linux/tray/src/ui/dashboard.rs`.
6. Add focused tests, including mapper and limits-serialization coverage.
7. Add a provider page documenting metrics, credential sources, endpoints or local files, and error
   states.
8. Build and exercise both surfaces:

   ```sh
   swift build
   .build/debug/openusage <provider> --force

   cd linux/tray
   cargo build
   ./target/debug/openusage-tray
   ```

## Conventions

- Validate at external boundaries; trust internal types and framework guarantees.
- Match provider terminology and units where possible.
- Keep credentials in an existing provider-owned file or the Secret Service keyring. The Linux tray
  has no API-key editor, so do not add a provider that requires pasted credentials without first
  designing an explicit Linux configuration path.
- Fail loudly in logs and return a friendly visible error.
