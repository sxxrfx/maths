import AppKit

/// Runs the `maths` CLI, the only path to the shared store.
enum CLI {
    struct Failure: Error {
        var message: String
    }

    static var executable: URL {
        if let path = ProcessInfo.processInfo.environment["MATHS_CLI"] {
            return URL(fileURLWithPath: path)
        }
        return FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent(".cargo/bin/maths")
    }

    /// The folder the CLI keeps the store and `progress.md` in.
    static var home: URL {
        if let path = ProcessInfo.processInfo.environment["MATHS_HOME"] {
            return URL(fileURLWithPath: path)
        }
        return FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("maths")
    }

    static func run(_ arguments: [String]) -> Result<Data, Failure> {
        Diagnostics.timed("cli \(arguments.joined(separator: " "))") { launch(arguments) }
    }

    private static func launch(_ arguments: [String]) -> Result<Data, Failure> {
        let process = Process()
        process.executableURL = executable
        process.arguments = arguments
        let out = Pipe()
        let err = Pipe()
        process.standardOutput = out
        process.standardError = err
        // `waitUntilExit` polls a run loop and was seen to add 60ms; the handler fires at once.
        let exited = DispatchSemaphore(value: 0)
        process.terminationHandler = { _ in exited.signal() }
        do {
            try process.run()
        } catch {
            return .failure(Failure(message: "Can't run \(executable.path): \(error.localizedDescription)"))
        }
        let data = out.fileHandleForReading.readDataToEndOfFile()
        let errorData = err.fileHandleForReading.readDataToEndOfFile()
        exited.wait()
        guard process.terminationStatus == 0 else {
            let text = String(data: errorData, encoding: .utf8)?
                .trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            return .failure(Failure(message: text.isEmpty ? "maths exited with \(process.terminationStatus)" : text))
        }
        return .success(data)
    }

    static func decode<Value: Decodable>(_ type: Value.Type, from data: Data) -> Result<Value, Failure> {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        do {
            return .success(try decoder.decode(type, from: data))
        } catch {
            return .failure(Failure(message: "Unexpected output from maths: \(error)"))
        }
    }
}

enum Tab: Hashable {
    case overview
    case calendar
    case deadlines
    case courses
    case resources
    case subject(String)
}

final class Store: ObservableObject {
    /// Safety-net re-read intervals. Changes normally arrive through the file watcher.
    private static let openInterval: TimeInterval = 60
    private static let closedInterval: TimeInterval = 600

    @Published private(set) var dashboard: Dashboard? {
        didSet { Reminders.shared.refresh() }
    }
    @Published private(set) var calendar: MonthCalendar?
    @Published var error: String?
    @Published var tab: Tab = .overview {
        didSet {
            if tab == .calendar, oldValue != .calendar { refreshCalendar() }
        }
    }
    @Published var selectedDay: String?
    /// The current month, for the home layouts. `calendar` is the month the calendar page shows.
    @Published private(set) var thisMonth: MonthCalendar? {
        didSet { Reminders.shared.refresh() }
    }
    /// Next month, loaded only while the two weeks of reminders reach into it.
    @Published private(set) var monthAhead: MonthCalendar? {
        didSet { Reminders.shared.refresh() }
    }
    /// The day picked on the home layouts; nil follows today.
    @Published var homeDay: String?
    /// The set-up sheet, while it is showing.
    @Published var setup: SetupSheet?
    /// Loaded while the settings window is open.
    @Published private(set) var weekPlan: [ScheduleSlot] = []
    @Published private(set) var subjectInfo: [SubjectInfo] = []
    /// What set up finds on this Mac: the browser, its profiles and the desktops. Read when settings open.
    @Published private(set) var setupProbe: SetupPlan?
    @Published private(set) var courses: [Course] = []
    @Published private(set) var library: Library?
    /// False for a snapshot, which must change nothing.
    let live: Bool
    /// The course the resources page opens on, set by whatever sent the user there.
    var resourceCourse: String?

    /// `YYYY-MM` shown on the calendar page; nil follows the current month.
    private var month: String?
    private var panelOpen = false
    private var settingsOpen = false
    private var timer: Timer?
    private var watcher: FileWatcher?
    private let queue = DispatchQueue(label: "maths.cli")

    // Touched only on `queue`.
    private var lastDashboard: Data?
    private var lastCalendar: Data?
    private var lastMonth: Data?
    private var loadedMonth: MonthCalendar?
    private var lastMonthAhead: Data?
    private var lastPlan: Data?
    private var lastCourses: Data?
    private var lastLibrary: Data?
    private var loadFailed = false
    private var loadedAt = Date.distantPast
    /// `progress.md` as this app's own last write left it, to tell its echo from outside changes.
    private var ownWrite: Date?

    /// - Parameter live: false loads once and never re-reads, for snapshots.
    init(live: Bool = true) {
        self.live = live
        guard live else { return }
        Reminders.shared.start(store: self)
        refresh()
        schedule()
        // The CLI rewrites progress.md after every change, from any thread or terminal.
        watcher = FileWatcher(url: Self.exportFile) { [weak self] in
            // `maths app` writes this app's settings, then rewrites the file like any change.
            Preferences.shared.reload()
            self?.showRequestedPage()
            self?.refresh(.fileChanged)
        }
        showRequestedPage()
    }

    /// A page asked for with `maths app open`, left in user defaults until it is shown.
    private func showRequestedPage() {
        struct Request: Decodable {
            var page: String
            var day: String?
        }
        let defaults = UserDefaults.standard
        guard let text = defaults.string(forKey: "request") else { return }
        defaults.removeObject(forKey: "request")
        guard let request = try? JSONDecoder().decode(Request.self, from: Data(text.utf8)) else { return }
        Diagnostics.log("page requested: \(text)")
        switch request.page {
        case "home": tab = .overview
        case "calendar": tab = .calendar
        case "tests": tab = .deadlines
        case "courses": tab = .courses
        case "resources": tab = .resources
        default: tab = .subject(request.page)
        }
        if let day = request.day { selectedDay = day }
    }

    private static let exportFile = CLI.home.appendingPathComponent("progress.md")

    private static func exportStamp() -> Date? {
        (try? FileManager.default.attributesOfItem(atPath: exportFile.path))?[.modificationDate] as? Date
    }

    private enum Reason {
        case requested
        /// The panel came forward; the watcher keeps it current, so this only covers a gap.
        case panelOpened
        case fileChanged
    }

    /// The menu bar ring: an empty ring before the first load, a moon on a day with no blocks.
    var menuIcon: NSImage {
        guard let dashboard else { return MenuBarIcon.image(progress: 0) }
        return MenuBarIcon.image(progress: Self.progress(of: dashboard.blocks))
    }

    /// The share of today's work done. Each block counts the same; an open block counts what of
    /// its checklist is ticked, short of the last step, marking it complete.
    static func progress(of blocks: [Block]) -> Double? {
        guard !blocks.isEmpty else { return nil }
        let parts = blocks.map { block -> Double in
            if block.done { return 1 }
            var steps = 1.0
            var ticked = 0.0
            if let reading = block.reading {
                steps += 1
                if reading.read { ticked += 1 }
            }
            if block.unitExercises > 0 {
                steps += 1
                ticked += Double(block.unitExercises - block.unitExercisesLeft) / Double(block.unitExercises)
            }
            if block.video != nil {
                steps += 1
                if block.videoWatched { ticked += 1 }
            }
            return ticked / steps
        }
        return parts.reduce(0, +) / Double(blocks.count)
    }

    func setPanelOpen(_ open: Bool) {
        guard open != panelOpen else { return }
        Diagnostics.log("panel \(open ? "opened" : "closed")")
        panelOpen = open
        schedule()
        if open { refresh(.panelOpened) }
    }

    private func schedule() {
        timer?.invalidate()
        let interval = panelOpen ? Self.openInterval : Self.closedInterval
        let timer = Timer(timeInterval: interval, repeats: true) { [weak self] _ in self?.refresh() }
        timer.tolerance = interval / 5
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
    }

    func refresh() { refresh(.requested) }

    private func refresh(_ reason: Reason) {
        let month = calendarRequest
        let settings = settingsOpen
        queue.async { [weak self] in
            guard let self else { return }
            switch reason {
            case .requested: break
            case .panelOpened:
                if Date().timeIntervalSince(self.loadedAt) < 5 { return }
            case .fileChanged:
                // The app's own write was already read back by `perform`.
                if let ownWrite = self.ownWrite, Self.exportStamp() == ownWrite { return }
            }
            self.load(calendarMonth: month)
            if settings { self.loadSettings() }
        }
    }

    /// The dashboard does not depend on the month shown, so paging reads the calendar alone.
    private func refreshCalendar() {
        let month = self.month
        queue.async { [weak self] in self?.loadCalendar(month: month) }
    }

    /// What `load` should read besides the dashboard: nothing off the calendar page,
    /// else the month being shown (`.some(nil)` is the current month).
    private var calendarRequest: String?? {
        tab == .calendar ? .some(month) : .none
    }

    /// Loads on the calling thread; snapshots use it to render one frame.
    func loadNow() {
        let month = calendarRequest
        queue.sync {
            load(calendarMonth: month)
            loadSettings()
        }
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))
    }

    /// - Parameter calendarMonth: nil skips the calendar; `.some(nil)` loads the current month.
    private func load(calendarMonth: String??) {
        loadedAt = Date()
        switch CLI.run(["dashboard", "--full", "--json"]) {
        case .failure(let failure):
            loadFailed = true
            DispatchQueue.main.async { self.error = failure.message }
            return
        case .success(let data):
            // Identical bytes mean nothing changed, so no view needs to update.
            if data != lastDashboard {
                switch CLI.decode(Dashboard.self, from: data) {
                case .success(let dashboard):
                    lastDashboard = data
                    Diagnostics.log("publish dashboard")
                    DispatchQueue.main.async {
                        self.dashboard = dashboard
                        // A subject removed from the CLI while its page is open would leave an empty page.
                        if case .subject(let id) = self.tab, !dashboard.subjects.contains(where: { $0.id == id }) {
                            self.tab = .overview
                        }
                    }
                case .failure(let failure):
                    DispatchQueue.main.async { self.error = failure.message }
                    return
                }
            }
            if loadFailed {
                loadFailed = false
                DispatchQueue.main.async { self.error = nil }
            }
        }

        loadThisMonth()
        loadPlan()
        loadCourses()
        loadLibrary()
        if let calendarMonth { loadCalendar(month: calendarMonth) }
    }

    /// The weekly plan, which the day menu needs to offer "study like a Monday".
    private func loadPlan() {
        guard case .success(let data) = CLI.run(["schedule", "show", "--json"]), data != lastPlan,
              case .success(let slots) = CLI.decode([ScheduleSlot].self, from: data)
        else { return }
        lastPlan = data
        DispatchQueue.main.async { self.weekPlan = slots }
    }

    private func loadCourses() {
        guard case .success(let data) = CLI.run(["course", "list", "--json"]), data != lastCourses,
              case .success(let courses) = CLI.decode([Course].self, from: data)
        else { return }
        lastCourses = data
        DispatchQueue.main.async { self.courses = courses }
    }

    private func loadLibrary() {
        guard case .success(let data) = CLI.run(["resource", "list", "--json"]), data != lastLibrary,
              case .success(let library) = CLI.decode(Library.self, from: data)
        else { return }
        lastLibrary = data
        DispatchQueue.main.async { self.library = library }
    }

    private func loadThisMonth() {
        if case .success(let data) = CLI.run(["calendar", "--json"]), data != lastMonth,
           case .success(let month) = CLI.decode(MonthCalendar.self, from: data) {
            lastMonth = data
            loadedMonth = month
            DispatchQueue.main.async { self.thisMonth = month }
        }
        loadMonthAhead()
    }

    /// Near the end of a month the reminders look past it, so they need next month's days too.
    private func loadMonthAhead() {
        guard let month = loadedMonth, let today = month.days.first(where: { $0.today })?.date,
              let start = Days.date(today),
              let end = Calendar.current.date(byAdding: .day, value: Reminders.daysAhead, to: start)
        else { return }
        let next = String(Days.text(end).prefix(7))
        guard next != month.month else {
            lastMonthAhead = nil
            DispatchQueue.main.async { if self.monthAhead != nil { self.monthAhead = nil } }
            return
        }
        guard case .success(let data) = CLI.run(["calendar", "--json", "--month", next]), data != lastMonthAhead,
              case .success(let ahead) = CLI.decode(MonthCalendar.self, from: data)
        else { return }
        lastMonthAhead = data
        DispatchQueue.main.async { self.monthAhead = ahead }
    }

    /// What only the settings window shows: each subject's book and thread.
    private func loadSettings() {
        if case .success(let data) = CLI.run(["subject", "list", "--json"]),
           case .success(let subjects) = CLI.decode([SubjectInfo].self, from: data) {
            DispatchQueue.main.async { if self.subjectInfo != subjects { self.subjectInfo = subjects } }
        }
    }

    func setSettingsOpen(_ open: Bool) {
        settingsOpen = open
        if open {
            refresh()
            probeSetup()
        }
    }

    /// A dry run that opens nothing, for Ardia's profiles and the desktop count.
    private func probeSetup() {
        queue.async { [weak self] in
            guard let probe = Self.readProbe() else { return }
            DispatchQueue.main.async { if self?.setupProbe != probe { self?.setupProbe = probe } }
        }
    }

    /// Probes on the calling thread; snapshots of the settings use it.
    func probeSetupNow() { setupProbe = Self.readProbe() }

    private static func readProbe() -> SetupPlan? {
        let arguments = ["setup", "--dry-run", "--json", "--layout", "none", "--no-thread", "--no-books", "--videos", "0"]
        guard case .success(let probe) = CLI.run(arguments).flatMap({ CLI.decode(SetupPlan.self, from: $0) }) else { return nil }
        return probe
    }

    private func loadCalendar(month: String?) {
        var arguments = ["calendar", "--json"]
        if let month { arguments += ["--month", month] }
        guard case .success(let data) = CLI.run(arguments), data != lastCalendar,
              case .success(let calendar) = CLI.decode(MonthCalendar.self, from: data)
        else { return }
        lastCalendar = data
        Diagnostics.log("publish calendar")
        DispatchQueue.main.async { self.calendar = calendar }
    }

    /// Runs a writing command, then re-reads so every page reflects it.
    func perform(_ arguments: [String]) { perform(all: [arguments]) }

    /// Runs several writing commands in order, stopping at the first that fails, then re-reads once.
    func perform(all commands: [[String]]) {
        let month = calendarRequest
        let settings = settingsOpen
        queue.async { [weak self] in
            guard let self else { return }
            for arguments in commands {
                if case .failure(let failure) = CLI.run(arguments) {
                    DispatchQueue.main.async { self.error = failure.message }
                    break
                }
            }
            // Stamped before the read, so a change landing in between is still picked up.
            self.ownWrite = Self.exportStamp()
            self.load(calendarMonth: month)
            if settings { self.loadSettings() }
        }
    }

    /// Runs one writing command whose arguments are worked out on the store's queue, then re-reads.
    /// - Parameter done: gets what the command printed.
    func perform(building build: @escaping () throws -> [String], done: ((String) -> Void)? = nil) {
        let month = calendarRequest
        let settings = settingsOpen
        queue.async { [weak self] in
            guard let self else { return }
            do {
                switch CLI.run(try build()) {
                case .failure(let failure):
                    DispatchQueue.main.async { self.error = failure.message }
                case .success(let data):
                    let text = String(decoding: data, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
                    if let done { DispatchQueue.main.async { done(text) } }
                }
            } catch {
                DispatchQueue.main.async { self.error = error.localizedDescription }
            }
            self.ownWrite = Self.exportStamp()
            self.load(calendarMonth: month)
            if settings { self.loadSettings() }
        }
    }

    // MARK: Resources

    /// Copies a file the user picked into the inbox, where the app may always read and write.
    /// A file already in the resources folder is used where it is.
    private static func staged(_ file: URL, in library: Library) throws -> String {
        if file.path.hasPrefix(library.folder + "/") { return file.path }
        let inbox = URL(fileURLWithPath: library.inbox)
        try FileManager.default.createDirectory(at: inbox, withIntermediateDirectories: true)
        var target = inbox.appendingPathComponent(file.lastPathComponent)
        if FileManager.default.fileExists(atPath: target.path) {
            // The same file dropped again: use the copy that is already waiting.
            if FileManager.default.contentsEqual(atPath: file.path, andPath: target.path) { return target.path }
            target = inbox.appendingPathComponent("\(UUID().uuidString.prefix(8)) \(file.lastPathComponent)")
        }
        try FileManager.default.copyItem(at: file, to: target)
        return target.path
    }

    /// Gives a book its file. The original stays where it is; the copy is filed under the course.
    func attach(_ file: URL, to resource: Int) {
        guard let library else { return }
        perform(building: {
            ["resource", "file", String(resource), try Self.staged(file, in: library), "--filing", "move"]
        })
    }

    /// Copies files into the inbox and lets the CLI match each to its book.
    func fileAway(_ files: [URL], done: @escaping (String) -> Void) {
        guard let library else { return }
        perform(building: {
            for file in files { _ = try Self.staged(file, in: library) }
            return ["resource", "scan", "--json"]
        }, done: done)
    }

    func showResources(course: String? = nil) {
        resourceCourse = course
        tab = .resources
    }

    // MARK: Set up

    /// What the set-up sheet shows: the plan once read, then the outcome of running it.
    struct SetupSheet: Equatable {
        /// One subject only, or nil for everything planned for the day.
        var subject: String?
        var plan: SetupPlan?
        var running = false
        var error: String?
    }

    /// Opens the sheet and reads what `maths setup` would open, changing nothing.
    func planSetup(subject: String?) {
        setup = SetupSheet(subject: subject)
        runSetup(subject: subject, dryRun: true)
    }

    /// Reads the plan on the calling thread; snapshots use it to draw the sheet.
    func planSetupNow() {
        let arguments = ["setup"] + Preferences.shared.setupFlags + ["--dry-run", "--json"]
        var sheet = SetupSheet()
        switch CLI.run(arguments).flatMap({ CLI.decode(SetupPlan.self, from: $0) }) {
        case .success(let plan): sheet.plan = plan
        case .failure(let failure): sheet.error = failure.message
        }
        setup = sheet
    }

    /// Opens the thread, books and videos and arranges the windows.
    func startSetup() {
        guard var sheet = setup, !sheet.running else { return }
        sheet.running = true
        sheet.error = nil
        setup = sheet
        runSetup(subject: sheet.subject, dryRun: false)
    }

    private func runSetup(subject: String?, dryRun: Bool) {
        let arguments = ["setup"] + (subject.map { [$0] } ?? []) + Preferences.shared.setupFlags
            + (dryRun ? ["--dry-run"] : []) + ["--json"]
        queue.async { [weak self] in
            let result = CLI.run(arguments).flatMap { CLI.decode(SetupPlan.self, from: $0) }
            DispatchQueue.main.async {
                guard let self, var sheet = self.setup, sheet.subject == subject else { return }
                sheet.running = false
                switch result {
                case .failure(let failure):
                    sheet.error = failure.message
                case .success(let plan):
                    // A run with nothing to report is done; one with a failed step stays up to say so.
                    if !dryRun, plan.steps.allSatisfy(\.ok) {
                        self.setup = nil
                        return
                    }
                    sheet.plan = plan
                }
                self.setup = sheet
            }
        }
    }

    // MARK: Navigation

    func show(day: String) {
        month = String(day.prefix(7))
        selectedDay = day
        if tab == .calendar { refreshCalendar() } else { tab = .calendar }
    }

    func shiftMonth(by months: Int) {
        guard let shown = calendar?.month else { return }
        month = Days.month(shown, shiftedBy: months)
        selectedDay = nil
        refreshCalendar()
    }

    func showCurrentMonth() {
        month = nil
        selectedDay = dashboard?.date
        refreshCalendar()
    }

    // MARK: Writes

    /// Drops the day's unfinished blocks.
    func skip(day: String) { perform(["day", "skip", day]) }

    /// Makes a free day a study day with the blocks of `like` (`mon`…`sun`), or of the next planned weekday.
    func addStudyDay(_ day: String, like: String? = nil) {
        perform(["day", "extra", day] + (like.map { ["--like", $0] } ?? []))
    }

    /// Moves a day's unfinished blocks to a free day.
    func move(day: String, to target: String) { perform(["day", "move", day, target]) }

    /// Moves a day's unfinished blocks to the next day, and every study day after it one day along.
    func push(day: String) { perform(["day", "push", day]) }

    /// A block that cannot be done: its course moves to the next block and every later course one along.
    func pushBlock(day: String, block: Int) { perform(["block", "push", day, String(block)]) }

    /// Gives a pushed-back block its course again, moving later courses back.
    func undoPush(day: String, block: Int) { perform(["block", "undo", day, String(block)]) }

    /// Eases in from this week: one block a day, one more each week. Off puts every block back.
    func setRamp(_ on: Bool) { perform(["schedule", "ramp"] + (on ? [] : ["--off"])) }

    /// Puts a skipped, added or moved day back on the weekly plan.
    func restore(day: String) { perform(["day", "clear", day]) }

    func setRule(_ rule: String, _ value: Int) { perform(["rules", "set", rule, String(value)]) }

    /// Marks a planned block complete by logging it, or takes that back.
    /// `then` runs after the session is logged, such as finishing the section that was read.
    func setComplete(
        _ complete: Bool, block: Int, subject: String?, tutor: Bool, day: String?, session: Int?,
        then: [[String]] = []
    ) {
        if complete {
            log(subject: subject, minutes: Preferences.shared.blockMinutes, block: block, tutor: tutor, day: day, then: then)
        } else if let session {
            perform(["unlog", String(session)])
        }
    }

    func log(
        subject: String?, minutes: Int, block: Int? = nil, tutor: Bool = false, day: String? = nil,
        then: [[String]] = []
    ) {
        var arguments = ["log", subject ?? "review", String(minutes)]
        if let block { arguments += ["--block", String(block)] }
        if tutor, subject != nil { arguments += ["--kind", "tutor"] }
        if let day { arguments += ["--day", day] }
        perform(all: [arguments] + then)
    }
}

/// Calls back shortly after a file is written, replaced or created.
final class FileWatcher {
    private let url: URL
    private let onChange: () -> Void
    private var source: DispatchSourceFileSystemObject?
    private var pending: DispatchWorkItem?

    init(url: URL, onChange: @escaping () -> Void) {
        self.url = url
        self.onChange = onChange
        watch()
    }

    deinit { source?.cancel() }

    private func watch() {
        let descriptor = open(url.path, O_EVTONLY)
        guard descriptor >= 0 else {
            // Not there yet; look again once the CLI has had time to write it.
            DispatchQueue.main.asyncAfter(deadline: .now() + 30) { [weak self] in self?.watch() }
            return
        }
        let source = DispatchSource.makeFileSystemObjectSource(
            fileDescriptor: descriptor, eventMask: [.write, .extend, .delete, .rename], queue: .main)
        source.setEventHandler { [weak self] in
            guard let self else { return }
            let replaced = !source.data.isDisjoint(with: [.delete, .rename])
            self.changed()
            if replaced {
                source.cancel()
                self.watch()
            }
        }
        source.setCancelHandler { close(descriptor) }
        source.resume()
        self.source = source
    }

    /// One write shows up as several events; wait for them to settle.
    private func changed() {
        pending?.cancel()
        let work = DispatchWorkItem { [weak self] in self?.onChange() }
        pending = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.2, execute: work)
    }
}
