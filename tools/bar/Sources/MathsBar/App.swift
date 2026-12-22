import AppKit
import SwiftUI

@main
enum Main {
    @MainActor
    static func main() {
        let arguments = CommandLine.arguments
        if let flag = arguments.firstIndex(of: "--snapshot"), arguments.count > flag + 1 {
            func value(_ name: String) -> String? {
                guard let option = arguments.firstIndex(of: name), arguments.count > option + 1 else { return nil }
                return arguments[option + 1]
            }
            var tab = Tab.overview
            switch value("--tab") {
            case nil, "overview": tab = .overview
            case "calendar": tab = .calendar
            case "deadlines": tab = .deadlines
            case "courses": tab = .courses
            case "resources": tab = .resources
            case let subject?: tab = .subject(subject)
            }
            Snapshot.write(
                to: arguments[flag + 1], tab: tab, light: arguments.contains("--light"),
                layout: value("--layout").flatMap(HomeLayout.init), day: value("--day"),
                settings: value("--settings").flatMap(SettingsTab.init), setup: arguments.contains("--setup"),
                size: value("--size").flatMap(TextSize.init), course: value("--course"),
                view: value("--view").flatMap(ResourceView.init), theme: value("--theme").flatMap(AppTheme.init),
                accessibility: value("--ax"))
            return
        }
        if arguments.contains("--reminders") {
            Snapshot.printReminders()
            return
        }
        if arguments.contains("--window") {
            WindowMode.run()
            return
        }
        if anotherInstanceIsRunning() { return }
        LoginItem.enableOnFirstLaunch()
        MathsBarApp.main()
    }

    /// Login can start the app twice (launch agent plus window restore); keep the first.
    private static func anotherInstanceIsRunning() -> Bool {
        guard let bundle = Bundle.main.bundleIdentifier else { return false }
        let mine = ProcessInfo.processInfo.processIdentifier
        return NSRunningApplication.runningApplications(withBundleIdentifier: bundle)
            .contains { $0.processIdentifier != mine }
    }
}

struct MathsBarApp: App {
    @StateObject private var store = Store()

    var body: some Scene {
        MenuBarExtra {
            PanelView(store: store, prefs: .shared)
        } label: {
            Image(nsImage: store.menuIcon)
        }
        .menuBarExtraStyle(.window)
    }
}

/// Shows the panel in an ordinary window instead of the menu bar: `MathsBar --window`.
enum WindowMode {
    private final class Delegate: NSObject, NSWindowDelegate {
        func windowWillClose(_ notification: Notification) { NSApplication.shared.terminate(nil) }
    }

    @MainActor
    static func run() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let store = Store()
        let delegate = Delegate()
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: PanelSize.width, height: PanelSize.height),
            styleMask: [.titled, .closable], backing: .buffered, defer: false)
        window.title = "MathsBar"
        window.contentView = NSHostingView(rootView: PanelView(store: store, prefs: .shared))
        window.delegate = delegate
        window.center()
        window.orderFront(nil)
        DropTest.schedule(in: window, store: store)
        withExtendedLifetime((store, delegate)) { app.run() }
    }
}

/// Renders one page of the panel to a PNG without opening the menu:
/// `MathsBar --snapshot out.png [--tab calendar|deadlines|courses|resources|<subject id>] [--course <id>] [--view courses|checklist|compare|shelf|departments] [--layout <name>] [--day YYYY-MM-DD]
/// [--settings <tab>] [--setup] [--size small|medium|large] [--theme glass|ink] [--light] [--ax <file>]`. The options change nothing saved.
/// `--ax` also writes the page's controls as VoiceOver meets them, one per line.
enum Snapshot {
    @MainActor
    static func write(
        to path: String, tab: Tab, light: Bool, layout: HomeLayout?, day: String?, settings: SettingsTab?,
        setup: Bool, size textSize: TextSize?, course: String?, view: ResourceView? = nil, theme: AppTheme? = nil,
        accessibility accessibilityPath: String? = nil
    ) {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let store = Store(live: false)
        store.tab = tab
        store.homeDay = day
        store.resourceCourse = course
        store.loadNow()
        if let error = store.error, store.dashboard == nil { fail(error) }
        let prefs = Preferences.shared
        prefs.persists = false
        if let layout { prefs.layout = layout }
        if let textSize { prefs.textSize = textSize }
        if let view { prefs.resourceView = view }
        if let theme { prefs.theme = theme }
        if setup { store.planSetupNow() }
        if settings == .setup { store.probeSetupNow() }

        let root: AnyView
        let size: NSSize
        if let settings {
            root = AnyView(SettingsView(store: store, prefs: prefs, tab: settings))
            size = NSSize(width: SettingsSize.width, height: SettingsSize.height)
        } else {
            root = AnyView(PanelView(store: store, prefs: prefs))
            size = NSSize(width: PanelSize.width, height: PanelSize.height)
        }
        let window = NSWindow(
            contentRect: NSRect(origin: .zero, size: size), styleMask: [.borderless],
            backing: .buffered, defer: false)
        window.appearance = NSAppearance(named: light ? .aqua : .darkAqua)
        let host = NSHostingView(rootView: root.background(Color(nsColor: .windowBackgroundColor)))
        host.frame = NSRect(origin: .zero, size: size)
        window.contentView = host
        window.layoutIfNeeded()
        // Wait for covers and thumbnails, but not forever.
        let deadline = Date().addingTimeInterval(12)
        repeat {
            RunLoop.main.run(until: Date().addingTimeInterval(0.5))
        } while ImageLoader.shared.isLoading && Date() < deadline
        RunLoop.main.run(until: Date().addingTimeInterval(0.3))

        guard let bitmap = host.bitmapImageRepForCachingDisplay(in: host.bounds) else {
            fail("could not render the panel")
        }
        host.cacheDisplay(in: host.bounds, to: bitmap)
        guard let png = bitmap.representation(using: .png, properties: [:]) else {
            fail("could not encode the image")
        }
        do {
            try png.write(to: URL(fileURLWithPath: path))
            if let ax = accessibilityPath {
                // SwiftUI makes its accessibility elements only once an assistive client asks, and
                // clients see only a launched app's windows on a screen; so the app finishes
                // launching (a snapshot never runs its loop) and the window waits on screen, fully
                // transparent and ignoring the mouse, for one (System Events, from ax-audit.sh) to ask.
                NSApplication.shared.finishLaunching()
                window.alphaValue = 0
                window.ignoresMouseEvents = true
                window.setFrameOrigin(NSScreen.main?.visibleFrame.origin ?? .zero)
                window.orderFrontRegardless()
                print("waiting for an accessibility client, pid \(ProcessInfo.processInfo.processIdentifier)")
                fflush(stdout)
                let until = Date().addingTimeInterval(30)
                while (host.accessibilityChildren() ?? []).isEmpty && Date() < until {
                    RunLoop.main.run(until: Date().addingTimeInterval(0.25))
                }
                RunLoop.main.run(until: Date().addingTimeInterval(1))
                try accessibilityTree(of: host).joined(separator: "\n").write(toFile: ax, atomically: true, encoding: .utf8)
            }
        } catch {
            fail(error.localizedDescription)
        }
    }

    /// Every control in the rendered page as VoiceOver would meet it: role, spoken label, and help.
    /// A control with nothing to say is marked `UNLABELLED`. SwiftUI's elements answer only the
    /// attribute form of the accessibility API, so that is what is asked.
    @MainActor
    private static func accessibilityTree(of root: NSView) -> [String] {
        let controls: Set<String> = [
            "AXButton", "AXCheckBox", "AXRadioButton", "AXPopUpButton", "AXMenuButton", "AXTextField",
            "AXSlider", "AXLink", "AXComboBox", "AXDisclosureTriangle", "AXToggle", "AXSwitch",
        ]
        // Asked by selector: SwiftUI's elements implement the methods without declaring the protocol.
        func ask(_ element: NSObject, _ name: String) -> Any? {
            let selector = NSSelectorFromString(name)
            guard element.responds(to: selector) else { return nil }
            return element.perform(selector)?.takeUnretainedValue()
        }
        func text(_ element: NSObject, _ name: String) -> String {
            switch ask(element, name) {
            case let value as String: value
            case let value as NSAttributedString: value.string
            default: ""
            }
        }
        var lines: [String] = []
        var seen = Set<ObjectIdentifier>()
        func walk(_ element: NSObject, depth: Int) {
            guard depth < 80, seen.insert(ObjectIdentifier(element)).inserted else { return }
            let role = text(element, "accessibilityRole")
            if controls.contains(role) {
                let label = [text(element, "accessibilityLabel"), text(element, "accessibilityTitle")].first { !$0.isEmpty } ?? ""
                var line = "\(label.isEmpty ? "UNLABELLED " : "")\(role)\t\(label)\t\(text(element, "accessibilityHelp"))"
                if label.isEmpty {
                    // What there is to go on when finding it in the code.
                    let inside = (ask(element, "accessibilityChildren") as? [Any] ?? []).compactMap { $0 as? NSObject }
                        .map { "\(text($0, "accessibilityRole")):\(text($0, "accessibilityLabel"))" }
                    line += "\tvalue=\(text(element, "accessibilityValue")) identifier=\(text(element, "accessibilityIdentifier")) inside=\(inside)"
                }
                lines.append(line)
            }
            for child in ask(element, "accessibilityChildren") as? [Any] ?? [] {
                if let child = child as? NSObject { walk(child, depth: depth + 1) }
            }
        }
        walk(root, depth: 0)
        return lines
    }

    /// Prints the notifications the app would schedule from the store as it is now, one per line.
    static func printReminders() {
        let store = Store(live: false)
        store.loadNow()
        if let error = store.error, store.dashboard == nil { fail(error) }
        let prefs = Preferences.shared
        let time = String(format: "%02d:%02d", prefs.notifyTime / 60, prefs.notifyTime % 60)
        print(prefs.notify
            ? "Notifications are on, sent at \(time)."
            : "Notifications are off. With them on, these would be sent at \(time).")
        let planned = Reminders.plan(
            dashboard: store.dashboard, month: store.thisMonth, ahead: store.monthAhead, prefs: prefs)
        for reminder in planned { print("\(reminder.day)  \(reminder.title): \(reminder.body)") }
        if planned.isEmpty { print("Nothing to remind about in the next two weeks.") }
    }

    private static func fail(_ message: String) -> Never {
        FileHandle.standardError.write(Data("\(message)\n".utf8))
        exit(1)
    }
}
