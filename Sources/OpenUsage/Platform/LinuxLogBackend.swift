import Foundation

/// Dependency-free live log sink for Linux supervisors and terminal sessions.
enum LinuxLogBackend {
    static func write(_ line: String) {
        FileHandle.standardError.write(Data("\(line)\n".utf8))
    }
}
