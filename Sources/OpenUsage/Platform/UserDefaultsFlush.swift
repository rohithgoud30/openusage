import Foundation

extension UserDefaults {
    /// Persists pending writes to disk.
    ///
    /// macOS flushes preferences through `cfprefsd` when the process exits; swift-corelibs-foundation
    /// has no such daemon, so a short-lived process (the CLI) loses every write that was not
    /// explicitly synchronized. Call this after any write that must outlive the process.
    func flushToDisk() {
        // `synchronize()` is formally deprecated on Apple platforms (Foundation's own docs say it's
        // unnecessary there because cfprefsd handles flushing). This call is compiled only on Linux,
        // where corelibs-foundation has no such daemon and synchronize() is the only supported way to
        // force a write to disk — so calling it here is required, not cargo cult.
        #if os(Linux)
        _ = synchronize()
        #endif
    }
}
