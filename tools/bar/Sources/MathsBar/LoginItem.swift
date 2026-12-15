import Foundation

/// Starts the app at login through a per-user launch agent.
enum LoginItem {
    private static let label = "local.maths.bar"
    private static let configuredKey = "loginItemConfigured"

    static var plist: URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/LaunchAgents/\(label).plist")
    }

    static var isEnabled: Bool {
        FileManager.default.fileExists(atPath: plist.path)
    }

    static func setEnabled(_ enabled: Bool) throws {
        guard enabled else {
            if isEnabled { try FileManager.default.removeItem(at: plist) }
            return
        }
        guard Bundle.main.bundleURL.pathExtension == "app", let executable = Bundle.main.executableURL else {
            throw CLI.Failure(message: "Launch at login needs the installed MathsBar.app")
        }
        let agent: [String: Any] = [
            "Label": label,
            "ProgramArguments": [executable.path],
            "RunAtLoad": true,
            "ProcessType": "Interactive",
            "LimitLoadToSessionType": "Aqua",
            "AssociatedBundleIdentifiers": [label],
        ]
        let data = try PropertyListSerialization.data(fromPropertyList: agent, format: .xml, options: 0)
        try FileManager.default.createDirectory(
            at: plist.deletingLastPathComponent(), withIntermediateDirectories: true)
        try data.write(to: plist, options: .atomic)
    }

    /// Turns launch at login on the first time the installed app runs; later the toggle decides.
    static func enableOnFirstLaunch() {
        let defaults = UserDefaults.standard
        guard !defaults.bool(forKey: configuredKey), Bundle.main.bundleURL.pathExtension == "app" else { return }
        if (try? setEnabled(true)) != nil {
            defaults.set(true, forKey: configuredKey)
        }
    }
}
