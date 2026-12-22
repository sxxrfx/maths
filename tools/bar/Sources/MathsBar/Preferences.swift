import Foundation
import SwiftUI

/// The ways the Resources page can lay out the same books.
enum ResourceView: String, CaseIterable, Identifiable {
    case courses, checklist, compare, shelf, departments

    var id: String { rawValue }

    var title: String {
        switch self {
        case .courses: "By course"
        case .checklist: "Checklist"
        case .compare: "Compare"
        case .shelf: "Shelf"
        case .departments: "By department"
        }
    }

    var symbol: String {
        switch self {
        case .courses: "list.bullet.rectangle"
        case .checklist: "checklist"
        case .compare: "tablecells"
        case .shelf: "square.grid.3x2"
        case .departments: "building.columns"
        }
    }

    var blurb: String {
        switch self {
        case .courses: "Each course with the books you chose, and the other choices inside"
        case .checklist: "What is ready and what to get, for now and for what comes next"
        case .compare: "One course's books side by side: level, and which departments assign each"
        case .shelf: "Every book as a cover, filtered by whether you have it"
        case .departments: "What each of the ten departments assigns for a course"
        }
    }
}

/// The home screen arrangements offered in Settings.
enum HomeLayout: String, CaseIterable, Identifiable {
    case timeline, planner, feed, gallery, nowNext, weekBoard, dayList, focus, month, dashboard

    var id: String { rawValue }

    var title: String {
        switch self {
        case .timeline: "Timeline"
        case .planner: "Planner"
        case .feed: "Feed"
        case .gallery: "Gallery"
        case .nowNext: "Now and next"
        case .weekBoard: "Week board"
        case .dayList: "Day list"
        case .focus: "Focus"
        case .month: "Month"
        case .dashboard: "Dashboard"
        }
    }

    var blurb: String {
        switch self {
        case .timeline: "The day's blocks on a time rail, reminders and the week beside them."
        case .planner: "Week strip on top, the picked day below, reminders and the week beside it."
        case .feed: "One list of reminders, blocks and what you completed, with filters."
        case .gallery: "Thumbnail cards for today's blocks, then videos and books."
        case .nowNext: "Three columns for the current block, what follows and what is completed."
        case .weekBoard: "Seven day columns you can tick off directly, the picked day below."
        case .dayList: "Two weeks as a list on the left, the picked day on the right."
        case .focus: "One block at a time, large, with the rest of the day beside it."
        case .month: "The month grid as the home screen, with the picked day beside it."
        case .dashboard: "Week strip and widgets for the day, reminders, tests, the week and videos."
        }
    }

    /// False for layouts that always show today and have no day picker.
    var picksDay: Bool {
        switch self {
        case .feed, .gallery, .nowNext: false
        default: true
        }
    }
}

enum TextSize: String, CaseIterable, Identifiable {
    case small, medium, large

    var id: String { rawValue }
    var title: String { rawValue.capitalized }

    var scale: CGFloat {
        switch self {
        case .small: 1
        case .medium: 1.08
        case .large: 1.18
        }
    }
}

/// The panel's look: its colours, surfaces and typeface.
enum AppTheme: String, CaseIterable, Identifiable {
    /// Translucent cards over a backdrop glowing with the subject colours, in the system font.
    case glass
    /// Flat black or white, warm greys, a taupe accent and hairline rules, in DM Sans.
    case ink

    var id: String { rawValue }
    var title: String { rawValue.capitalized }

    var blurb: String {
        switch self {
        case .glass: "Translucent cards over a soft glow of the subject colours."
        case .ink: "Flat black, warm greys, a taupe accent and hairline rules, set in DM Sans."
        }
    }
}

/// Where `maths setup` puts the windows.
enum SetupLayout: String, CaseIterable, Identifiable {
    /// The tutor on Desktop 1, the videos on 2 and the book on 3, each filling the screen.
    case desktops
    /// The tutor on that half of one desktop, the browser and books on the other half.
    case left, right
    /// Every window stays where it opens.
    case none

    var id: String { rawValue }

    var title: String {
        switch self {
        case .desktops: "Desktops"
        case .left: "Tutor left"
        case .right: "Tutor right"
        case .none: "Leave"
        }
    }

    /// The Set up button's symbol, a picture of where the windows go.
    var symbol: String {
        switch self {
        case .desktops: "squares.below.rectangle"
        case .left, .right: "rectangle.split.2x1"
        case .none: "macwindow.on.rectangle"
        }
    }

    /// What the Set up button does, for its help text.
    var help: String {
        switch self {
        case .desktops: "tutor on Desktop 1, video on Desktop 2, book on Desktop 3, each filling the screen"
        case .left: "tutor on the left half, video and book on the right"
        case .right: "tutor on the right half, video and book on the left"
        case .none: "open the tutor thread, the book and the next video"
        }
    }
}

/// Choices that belong to this app rather than the shared store, kept in user defaults.
final class Preferences: ObservableObject {
    static let shared = Preferences()

    static let blockRange = 30...180
    static let videoRange = 0...3
    static let aheadRange = 0...14
    static let timeRange = 0...(23 * 60 + 45)
    /// Minutes between one block and the next, used for the times on the Timeline layout.
    static let breakMinutes = 15

    private let defaults = UserDefaults.standard
    /// False while drawing snapshots, which try choices out without keeping them.
    var persists = true

    /// True while `reload` copies values in from user defaults.
    private var loading = false

    private func save(_ value: Any, _ key: String) {
        if persists, !loading { defaults.set(value, forKey: key) }
    }

    @Published var layout: HomeLayout { didSet { save(layout.rawValue, "layout") } }
    @Published var resourceView: ResourceView { didSet { save(resourceView.rawValue, "resourceView") } }
    @Published var textSize: TextSize { didSet { save(textSize.rawValue, "textSize") } }
    @Published var theme: AppTheme { didSet { save(theme.rawValue, "theme") } }
    /// Minutes logged when a block is marked complete.
    @Published var blockMinutes: Int { didSet { save(blockMinutes, "blockMinutes") } }
    /// Minutes after midnight the first block starts.
    @Published var dayStart: Int { didSet { save(dayStart, "dayStart") } }

    @Published var remindTests: Bool { didSet { save(remindTests, "remindTests"); Reminders.shared.refresh() } }
    @Published var remindHomework: Bool { didSet { save(remindHomework, "remindHomework"); Reminders.shared.refresh() } }
    /// A deadline becomes a reminder this many days before it is due.
    @Published var remindAhead: Int { didSet { save(remindAhead, "remindAhead"); Reminders.shared.refresh() } }

    /// Two-finger sideways swipes on the home screen change the layout.
    @Published var swipeLayouts: Bool { didSet { save(swipeLayouts, "swipeLayouts") } }

    /// macOS notifications, at `notifyTime` minutes after midnight.
    @Published var notify: Bool { didSet { save(notify, "notify"); Reminders.shared.refresh() } }
    @Published var notifyStudy: Bool { didSet { save(notifyStudy, "notifyStudy"); Reminders.shared.refresh() } }
    @Published var notifyTime: Int { didSet { save(notifyTime, "notifyTime"); Reminders.shared.refresh() } }

    @Published var setupThread: Bool { didSet { save(setupThread, "setupThread") } }
    @Published var setupBooks: Bool { didSet { save(setupBooks, "setupBooks") } }
    @Published var setupVideos: Int { didSet { save(setupVideos, "setupVideos") } }
    @Published var setupPrompt: Bool { didSet { save(setupPrompt, "setupPrompt") } }
    @Published var setupLayout: SetupLayout { didSet { save(setupLayout.rawValue, "setupLayout") } }
    /// The Ardia profile the videos and book open in: a profile's name, or `first`.
    @Published var setupProfile: String { didSet { save(setupProfile, "setupProfile") } }
    @Published var setupHide: Bool { didSet { save(setupHide, "setupHide") } }

    /// The choices as user defaults hold them, with the fallbacks and limits applied.
    private struct Saved {
        let layout: HomeLayout
        let resourceView: ResourceView
        let textSize: TextSize
        let theme: AppTheme
        let blockMinutes: Int
        let dayStart: Int
        let remindTests: Bool
        let remindHomework: Bool
        let remindAhead: Int
        let swipeLayouts: Bool
        let notify: Bool
        let notifyStudy: Bool
        let notifyTime: Int
        let setupThread: Bool
        let setupBooks: Bool
        let setupVideos: Int
        let setupPrompt: Bool
        let setupLayout: SetupLayout
        let setupProfile: String
        let setupHide: Bool

        init(_ defaults: UserDefaults) {
            func flag(_ key: String, _ fallback: Bool) -> Bool {
                defaults.object(forKey: key) == nil ? fallback : defaults.bool(forKey: key)
            }
            func number(_ key: String, _ fallback: Int, in range: ClosedRange<Int>) -> Int {
                guard defaults.object(forKey: key) != nil else { return fallback }
                return min(max(defaults.integer(forKey: key), range.lowerBound), range.upperBound)
            }
            layout = defaults.string(forKey: "layout").flatMap(HomeLayout.init) ?? .planner
            resourceView = defaults.string(forKey: "resourceView").flatMap(ResourceView.init) ?? .courses
            textSize = defaults.string(forKey: "textSize").flatMap(TextSize.init) ?? .medium
            theme = defaults.string(forKey: "theme").flatMap(AppTheme.init) ?? .glass
            blockMinutes = number("blockMinutes", 75, in: Preferences.blockRange)
            dayStart = number("dayStart", 9 * 60, in: 0...(23 * 60))
            remindTests = flag("remindTests", true)
            remindHomework = flag("remindHomework", true)
            remindAhead = number("remindAhead", 3, in: Preferences.aheadRange)
            swipeLayouts = flag("swipeLayouts", true)
            notify = flag("notify", false)
            notifyStudy = flag("notifyStudy", true)
            notifyTime = number("notifyTime", 8 * 60 + 30, in: Preferences.timeRange)
            setupThread = flag("setupThread", true)
            setupBooks = flag("setupBooks", true)
            setupVideos = number("setupVideos", 1, in: Preferences.videoRange)
            setupPrompt = flag("setupPrompt", true)
            setupLayout = defaults.string(forKey: "setupLayout").flatMap(SetupLayout.init) ?? .desktops
            setupProfile = defaults.string(forKey: "setupProfile").flatMap { $0.isEmpty ? nil : $0 } ?? "first"
            setupHide = flag("setupHide", true)
        }
    }

    private init() {
        let saved = Saved(UserDefaults.standard)
        layout = saved.layout
        resourceView = saved.resourceView
        textSize = saved.textSize
        theme = saved.theme
        blockMinutes = saved.blockMinutes
        dayStart = saved.dayStart
        remindTests = saved.remindTests
        remindHomework = saved.remindHomework
        remindAhead = saved.remindAhead
        swipeLayouts = saved.swipeLayouts
        notify = saved.notify
        notifyStudy = saved.notifyStudy
        notifyTime = saved.notifyTime
        setupThread = saved.setupThread
        setupBooks = saved.setupBooks
        setupVideos = saved.setupVideos
        setupPrompt = saved.setupPrompt
        setupLayout = saved.setupLayout
        setupProfile = saved.setupProfile
        setupHide = saved.setupHide
    }

    /// Takes up choices another process changed, such as `maths app set layout planner`.
    func reload() {
        guard persists else { return }
        let saved = Saved(defaults)
        // The values came from user defaults, so there is nothing to write back.
        loading = true
        defer { loading = false }
        if layout != saved.layout { layout = saved.layout }
        if resourceView != saved.resourceView { resourceView = saved.resourceView }
        if textSize != saved.textSize { textSize = saved.textSize }
        if theme != saved.theme { theme = saved.theme }
        if blockMinutes != saved.blockMinutes { blockMinutes = saved.blockMinutes }
        if dayStart != saved.dayStart { dayStart = saved.dayStart }
        if remindTests != saved.remindTests { remindTests = saved.remindTests }
        if remindHomework != saved.remindHomework { remindHomework = saved.remindHomework }
        if remindAhead != saved.remindAhead { remindAhead = saved.remindAhead }
        if swipeLayouts != saved.swipeLayouts { swipeLayouts = saved.swipeLayouts }
        if notify != saved.notify { notify = saved.notify }
        if notifyStudy != saved.notifyStudy { notifyStudy = saved.notifyStudy }
        if notifyTime != saved.notifyTime { notifyTime = saved.notifyTime }
        if setupThread != saved.setupThread { setupThread = saved.setupThread }
        if setupBooks != saved.setupBooks { setupBooks = saved.setupBooks }
        if setupVideos != saved.setupVideos { setupVideos = saved.setupVideos }
        if setupPrompt != saved.setupPrompt { setupPrompt = saved.setupPrompt }
        if setupLayout != saved.setupLayout { setupLayout = saved.setupLayout }
        if setupProfile != saved.setupProfile { setupProfile = saved.setupProfile }
        if setupHide != saved.setupHide { setupHide = saved.setupHide }
    }

    /// The options `maths setup` takes for these choices.
    var setupFlags: [String] {
        var flags = ["--videos", String(setupVideos)]
        flags += ["--layout", setupLayout.rawValue, "--profile", setupProfile]
        if !setupHide { flags.append("--keep-others") }
        if setupPrompt { flags.append("--copy-prompt") }
        if !setupThread { flags.append("--no-thread") }
        if !setupBooks { flags.append("--no-books") }
        return flags
    }

    static func clockText(_ minutes: Int) -> String {
        String(format: "%d:%02d", (minutes / 60) % 24, minutes % 60)
    }

    /// `9:00` for the first block, later ones a block and a break further on.
    func clock(block: Int) -> String {
        let minutes = dayStart + (block - 1) * (blockMinutes + Self.breakMinutes)
        return String(format: "%d:%02d", (minutes / 60) % 24, minutes % 60)
    }
}
