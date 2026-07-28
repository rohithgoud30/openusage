import Foundation
import Glibc

struct ProcessResult: Sendable, Equatable {
    var exitCode: Int32
    var stdout: String
    var stderr: String

    var succeeded: Bool { exitCode == 0 }
}

protocol ProcessRunning: Sendable {
    func run(
        executable: String,
        arguments: [String],
        environment: [String: String],
        timeout: TimeInterval
    ) throws -> ProcessResult

    func run(
        executable: String,
        arguments: [String],
        environment: [String: String],
        timeout: TimeInterval,
        standardInput: Data?
    ) throws -> ProcessResult
}

extension ProcessRunning {
    func run(
        executable: String,
        arguments: [String],
        environment: [String: String],
        timeout: TimeInterval,
        standardInput: Data?
    ) throws -> ProcessResult {
        try run(
            executable: executable,
            arguments: arguments,
            environment: environment,
            timeout: timeout
        )
    }
}

struct SystemProcessRunner: ProcessRunning {
    func run(
        executable: String,
        arguments: [String],
        environment: [String: String],
        timeout: TimeInterval
    ) throws -> ProcessResult {
        try run(
            executable: executable,
            arguments: arguments,
            environment: environment,
            timeout: timeout,
            standardInput: nil
        )
    }

    func run(
        executable: String,
        arguments: [String],
        environment: [String: String],
        timeout: TimeInterval,
        standardInput: Data?
    ) throws -> ProcessResult {
        precondition(timeout >= 0)
        AppLog.debug(.subprocess, "launch \((executable as NSString).lastPathComponent) (\(arguments.count) args)")

        var stdoutPipe = try makePipe()
        var stderrPipe = try makePipe()
        let stdinPipe = standardInput == nil ? nil : try makePipe()

        let pid = fork()
        guard pid >= 0 else {
            closePipe(&stdoutPipe)
            closePipe(&stderrPipe)
            if var stdinPipe { closePipe(&stdinPipe) }
            throw currentPOSIXError()
        }

        if pid == 0 {
            childExec(
                executable: executable,
                arguments: arguments,
                environment: environment,
                stdoutPipe: stdoutPipe,
                stderrPipe: stderrPipe,
                stdinPipe: stdinPipe
            )
        }

        // The child also calls setpgid before exec; the parent repeats it to close the race where a
        // timeout lands before the child reaches that call.
        _ = setpgid(pid, pid)
        Glibc.close(stdoutPipe[1])
        Glibc.close(stderrPipe[1])

        // Start draining before feeding stdin. A child is allowed to produce output before it reads
        // input; draining here prevents the two pipe buffers from waiting on each other.
        let output = SubprocessOutput()
        let drained = DispatchGroup()
        drain(stdoutPipe[0], into: output, isStdout: true, group: drained)
        drain(stderrPipe[0], into: output, isStdout: false, group: drained)

        if let inputWrite = stdinPipe?[1] {
            Glibc.close(stdinPipe![0])
            do {
                if let standardInput { try writeAll(standardInput, to: inputWrite) }
            } catch {
                Glibc.close(inputWrite)
                terminateProcessGroup(pid)
                waitForExit(pid)
                drained.wait()
                throw error
            }
            Glibc.close(inputWrite)
        }

        let deadline = ProcessInfo.processInfo.systemUptime + timeout
        var status: Int32 = 0
        var timedOut = false
        while true {
            let result = waitpid(pid, &status, WNOHANG)
            if result == pid { break }
            if result < 0 {
                if errno == EINTR { continue }
                terminateProcessGroup(pid)
                drained.wait()
                throw currentPOSIXError()
            }
            if ProcessInfo.processInfo.systemUptime >= deadline {
                timedOut = true
                terminateProcessGroup(pid)
                waitForExit(pid, status: &status)
                break
            }
            usleep(10_000)
        }

        drained.wait()
        if timedOut {
            throw ProcessRunnerError.timedOut(executable: executable, timeout: timeout)
        }
        let exitCode = decodedExitCode(status)
        AppLog.debug(.subprocess, "exit \(exitCode)")
        return ProcessResult(
            exitCode: exitCode,
            stdout: output.stdoutString,
            stderr: output.stderrString
        )
    }

    private func childExec(
        executable: String,
        arguments: [String],
        environment: [String: String],
        stdoutPipe: [Int32],
        stderrPipe: [Int32],
        stdinPipe: [Int32]?
    ) -> Never {
        _ = setpgid(0, 0)
        _ = dup2(stdoutPipe[1], STDOUT_FILENO)
        _ = dup2(stderrPipe[1], STDERR_FILENO)
        if let stdinPipe {
            _ = dup2(stdinPipe[0], STDIN_FILENO)
            Glibc.close(stdinPipe[0])
            Glibc.close(stdinPipe[1])
        }
        Glibc.close(stdoutPipe[0])
        Glibc.close(stdoutPipe[1])
        Glibc.close(stderrPipe[0])
        Glibc.close(stderrPipe[1])

        for (key, value) in environment {
            setenv(key, value, 1)
        }

        let values = [executable] + arguments
        let pointers: [UnsafeMutablePointer<CChar>?] = values.map { strdup($0) } + [nil]
        _ = pointers.withUnsafeBufferPointer { buffer in
            if executable.hasPrefix("/") {
                executable.withCString {
                    execv($0, UnsafeMutablePointer(mutating: buffer.baseAddress!))
                }
            } else {
                executable.withCString {
                    execvp($0, UnsafeMutablePointer(mutating: buffer.baseAddress!))
                }
            }
        }
        _exit(127)
    }

    private func drain(
        _ descriptor: Int32,
        into output: SubprocessOutput,
        isStdout: Bool,
        group: DispatchGroup
    ) {
        let handle = FileHandle(fileDescriptor: descriptor, closeOnDealloc: true)
        let box = FileHandleBox(handle)
        group.enter()
        DispatchQueue.global(qos: .utility).async {
            let data = box.handle.readDataToEndOfFile()
            if isStdout { output.setStdout(data) } else { output.setStderr(data) }
            group.leave()
        }
    }

    private func terminateProcessGroup(_ pid: Int32) {
        _ = kill(-pid, SIGTERM)
        usleep(100_000)
        _ = kill(-pid, SIGKILL)
    }

    private func waitForExit(_ pid: Int32) {
        var status: Int32 = 0
        waitForExit(pid, status: &status)
    }

    private func waitForExit(_ pid: Int32, status: inout Int32) {
        while waitpid(pid, &status, 0) < 0, errno == EINTR {}
    }

    private func makePipe() throws -> [Int32] {
        var descriptors = [Int32](repeating: -1, count: 2)
        guard pipe(&descriptors) == 0 else { throw currentPOSIXError() }
        return descriptors
    }

    private func closePipe(_ descriptors: inout [Int32]) {
        for descriptor in descriptors where descriptor >= 0 {
            Glibc.close(descriptor)
        }
        descriptors = [-1, -1]
    }

    private func writeAll(_ data: Data, to descriptor: Int32) throws {
        try data.withUnsafeBytes { buffer in
            guard let baseAddress = buffer.baseAddress else { return }
            var offset = 0
            while offset < buffer.count {
                let result = Glibc.write(
                    descriptor,
                    baseAddress.advanced(by: offset),
                    buffer.count - offset
                )
                if result < 0 {
                    if errno == EINTR { continue }
                    throw currentPOSIXError()
                }
                guard result > 0 else { throw POSIXError(.EIO) }
                offset += result
            }
        }
    }

    private func decodedExitCode(_ status: Int32) -> Int32 {
        let signal = status & 0x7f
        if signal == 0 { return (status >> 8) & 0xff }
        return 128 + signal
    }

    private func currentPOSIXError() -> POSIXError {
        POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO)
    }
}

enum ProcessRunnerError: Error, LocalizedError, Equatable {
    case timedOut(executable: String, timeout: TimeInterval)

    var errorDescription: String? {
        switch self {
        case .timedOut(let executable, let timeout):
            return "\(executable) timed out after \(Int(timeout))s."
        }
    }
}

private final class FileHandleBox: @unchecked Sendable {
    let handle: FileHandle
    init(_ handle: FileHandle) { self.handle = handle }
}

private final class SubprocessOutput: @unchecked Sendable {
    private let lock = NSLock()
    private var stdout = Data()
    private var stderr = Data()

    func setStdout(_ data: Data) { lock.lock(); stdout = data; lock.unlock() }
    func setStderr(_ data: Data) { lock.lock(); stderr = data; lock.unlock() }

    var stdoutString: String {
        lock.lock()
        defer { lock.unlock() }
        return String(data: stdout, encoding: .utf8) ?? ""
    }

    var stderrString: String {
        lock.lock()
        defer { lock.unlock() }
        return String(data: stderr, encoding: .utf8) ?? ""
    }
}
