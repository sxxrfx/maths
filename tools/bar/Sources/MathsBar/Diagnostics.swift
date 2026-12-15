import Foundation

/// Timing log for finding slow or chatty parts: set `MATHS_BAR_LOG` to a file path.
enum Diagnostics {
    private static let handle: FileHandle? = {
        guard let path = ProcessInfo.processInfo.environment["MATHS_BAR_LOG"] else { return nil }
        FileManager.default.createFile(atPath: path, contents: nil)
        return FileHandle(forWritingAtPath: path)
    }()
    private static let start = Date()
    private static let lock = NSLock()

    static var enabled: Bool { handle != nil }

    static func log(_ message: @autoclosure () -> String) {
        guard let handle else { return }
        let line = String(format: "%8.3f %@\n", Date().timeIntervalSince(start), message())
        lock.lock()
        handle.write(Data(line.utf8))
        lock.unlock()
    }

    /// Runs `work` and logs how long it took.
    static func timed<Value>(_ label: @autoclosure () -> String, _ work: () -> Value) -> Value {
        guard enabled else { return work() }
        let began = Date()
        let value = work()
        log(String(format: "%@ %.0fms", label(), Date().timeIntervalSince(began) * 1000))
        return value
    }
}
