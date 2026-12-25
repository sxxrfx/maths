import AppKit
import SwiftUI
import UniformTypeIdentifiers

enum SettingsTab: String, CaseIterable, Identifiable {
    case layout, schedule, tests, reminders, setup, general

    var id: String { rawValue }

    var title: String {
        switch self {
        case .layout: "Layout"
        case .schedule: "Schedule"
        case .tests: "Tests"
        case .reminders: "Reminders"
        case .setup: "Set up"
        case .general: "General"
        }
    }

    var symbol: String {
        switch self {
        case .layout: "rectangle.3.group.fill"
        case .schedule: "calendar"
        case .tests: "doc.text.fill"
        case .reminders: "bell.fill"
        case .setup: "squares.below.rectangle"
        case .general: "gearshape.fill"
        }
    }
}

enum SettingsSize {
    static let width: CGFloat = 940
    static let height: CGFloat = 640
}

/// The settings window: one window, made when first asked for and dropped when closed.
@MainActor
enum SettingsWindow {
    private final class Delegate: NSObject, NSWindowDelegate {
        var store: Store?

        func windowWillClose(_ notification: Notification) {
            store?.setSettingsOpen(false)
            // Drop the window after it has finished closing, so its views stop updating.
            DispatchQueue.main.async { SettingsWindow.window = nil }
        }
    }

    private static var window: NSWindow?
    private static let delegate = Delegate()

    /// - Parameter tab: the pane to open on; nil keeps the one showing.
    static func show(store: Store, tab: SettingsTab? = nil) {
        if let tab, let window {
            window.contentView = NSHostingView(rootView: SettingsView(store: store, prefs: .shared, tab: tab))
        }
        if window == nil {
            let made = NSWindow(
                contentRect: NSRect(x: 0, y: 0, width: SettingsSize.width, height: SettingsSize.height),
                styleMask: [.titled, .closable, .miniaturizable], backing: .buffered, defer: false)
            made.title = "MathsBar Settings"
            made.isReleasedWhenClosed = false
            made.contentView = NSHostingView(
                rootView: SettingsView(store: store, prefs: .shared, tab: tab ?? .layout))
            made.center()
            delegate.store = store
            made.delegate = delegate
            window = made
        }
        store.setSettingsOpen(true)
        NSApplication.shared.activate(ignoringOtherApps: true)
        window?.makeKeyAndOrderFront(nil)
    }
}

struct SettingsView: View {
    @ObservedObject var store: Store
    @ObservedObject var prefs: Preferences
    @Local var tab = SettingsTab.layout

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: Space.xs) {
                ForEach(SettingsTab.allCases) { item in
                    tabButton(item)
                }
            }
            .padding(.vertical, Space.s)
            Divider()
            ScrollView {
                pane
                    .padding(Space.xl)
                    .frame(maxWidth: .infinity, alignment: .topLeading)
            }
            if let error = store.error {
                HStack(alignment: .firstTextBaseline, spacing: Space.s) {
                    Text(error).font(.app(12)).foregroundStyle(Color.red.lifted).lineLimit(2).textSelection(.enabled)
                    Spacer()
                    Button("Dismiss") { store.error = nil }.controlSize(.small)
                }
                .padding(.horizontal, Space.l)
                .padding(.vertical, Space.s)
                .background(Color.red.opacity(0.08))
            }
        }
        .id(prefs.theme)
        .themed(prefs.theme)
        .frame(width: SettingsSize.width, height: SettingsSize.height)
        .background(prefs.theme == .ink ? Ink.background : .clear)
        .background(KeyboardFocusWatcher())
    }

    private func tabButton(_ item: SettingsTab) -> some View {
        let selected = tab == item
        return Button {
            tab = item
        } label: {
            VStack(spacing: 3) {
                Image(systemName: item.symbol).font(.system(size: 19)).frame(height: 24)
                Text(item.title).font(.app(11.5, .medium))
            }
            .foregroundStyle(selected ? Theme.accent : Color.secondary)
            .frame(width: 86, height: 52)
            .background(RoundedRectangle(cornerRadius: Radius.control, style: .continuous).fill(Color.primary.opacity(selected ? 0.09 : 0)))
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focusRing(.rounded(Radius.control))
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    @ViewBuilder private var pane: some View {
        switch tab {
        case .layout: LayoutPane(store: store, prefs: prefs)
        case .schedule: SchedulePane(store: store, prefs: prefs)
        case .tests: TestsPane(store: store)
        case .reminders: RemindersPane(prefs: prefs)
        case .setup: SetupPane(store: store, prefs: prefs)
        case .general: GeneralPane(store: store, prefs: prefs)
        }
    }
}

// MARK: Shared controls

/// A titled group of settings rows.
private struct SettingsCard<Content: View>: View {
    let title: String
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: Space.m) {
            Text(title).font(.app(14, .semibold))
            content
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .card(padding: Space.l)
    }
}

private struct SettingsRow<Control: View>: View {
    let label: String
    var detail: String?
    @ViewBuilder let control: Control

    var body: some View {
        HStack(alignment: .center, spacing: Space.m) {
            VStack(alignment: .leading, spacing: 1) {
                Text(label).font(.app(13))
                if let detail {
                    Text(detail).font(.app(11.5)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                }
            }
            Spacer(minLength: Space.s)
            control
        }
    }
}

private struct SwitchRow: View {
    let label: String
    var detail: String?
    @Binding var isOn: Bool

    var body: some View {
        SettingsRow(label: label, detail: detail) {
            Toggle(label, isOn: $isOn).toggleStyle(.switch).labelsHidden()
        }
    }
}

/// Minus, a value, plus. The value keeps its width, so the buttons stay put.
private struct StepControl: View {
    let text: String
    let label: String
    @Binding var value: Int
    let range: ClosedRange<Int>
    var step = 1

    var body: some View {
        HStack(spacing: Space.xs) {
            button("minus", "Less", enabled: value - step >= range.lowerBound) { value -= step }
            Text(text).font(.app(13, .medium)).monospacedDigit().frame(width: 76)
            button("plus", "More", enabled: value + step <= range.upperBound) { value += step }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(label)
    }

    private func button(_ symbol: String, _ name: String, enabled: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 12, weight: .semibold))
                .frame(width: 26, height: 26)
                .background(Circle().fill(Color.primary.opacity(0.09)))
        }
        .buttonStyle(PressStyle())
        .focusRing(.circle)
        .disabled(!enabled)
        .accessibilityLabel("\(name): \(label)")
    }
}

// MARK: Layout

/// The ten home layouts, each shown as the real layout drawn small.
private struct LayoutPane: View {
    let store: Store
    @ObservedObject var prefs: Preferences

    private let columns = Array(repeating: GridItem(.flexible(), spacing: Space.m, alignment: .top), count: 5)

    var body: some View {
        VStack(alignment: .leading, spacing: Space.l) {
            LazyVGrid(columns: columns, spacing: Space.m) {
                ForEach(HomeLayout.allCases) { layout in
                    option(layout)
                }
            }
            HStack(alignment: .firstTextBaseline, spacing: Space.xs) {
                Text("\(prefs.layout.title).").font(.app(13, .semibold))
                Text(prefs.layout.blurb).font(.app(13)).foregroundStyle(.secondary)
            }
            SettingsCard(title: "Trackpad") {
                SwitchRow(
                    label: "Swipe between layouts",
                    detail: "Two fingers sideways on the home screen.",
                    isOn: $prefs.swipeLayouts)
            }
        }
    }

    private func option(_ layout: HomeLayout) -> some View {
        let selected = prefs.layout == layout
        let shape = RoundedRectangle(cornerRadius: Radius.card, style: .continuous)
        return Button {
            prefs.layout = layout
        } label: {
            VStack(alignment: .leading, spacing: Space.s) {
                PanelThumbnail(store: store, layout: layout)
                HStack(spacing: Space.xs) {
                    Text(layout.title).font(.app(12.5, .medium)).lineLimit(1)
                    Spacer(minLength: 0)
                    Image(systemName: "checkmark.circle.fill")
                        .foregroundStyle(Theme.accent)
                        .opacity(selected ? 1 : 0)
                }
                .padding(.horizontal, 2)
            }
            .padding(Space.s)
            .background(shape.fill(selected ? Theme.accent.opacity(0.16) : Color.primary.opacity(0.05)))
            .overlay(shape.strokeBorder(selected ? Theme.accent : Color.primary.opacity(0.09), lineWidth: selected ? 2 : 1))
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focusRing(.rounded(Radius.card))
        .help(layout.blurb)
        .accessibilityLabel("\(layout.title) layout")
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// The whole panel in one layout, scaled down. It is the live view, so it cannot drift from the layout.
struct PanelThumbnail: View {
    let store: Store
    let layout: HomeLayout

    var body: some View {
        GeometryReader { proxy in
            let scale = proxy.size.width / PanelSize.width
            PanelView(store: store, prefs: .shared, layout: layout)
                .scaleEffect(scale, anchor: .topLeading)
                .frame(width: proxy.size.width, height: PanelSize.height * scale, alignment: .topLeading)
        }
        .aspectRatio(PanelSize.width / PanelSize.height, contentMode: .fit)
        .background(Color(nsColor: .windowBackgroundColor))
        .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(Color.primary.opacity(0.12)))
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

// MARK: Schedule

private struct SchedulePane: View {
    @ObservedObject var store: Store
    @ObservedObject var prefs: Preferences
    /// Rows shown beyond the last block in use, so a new block can be filled in.
    @Local private var extraRows = 0

    private static let days = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]
    private static let maxBlocks = 5

    private var rows: Int {
        min(max(3, store.weekPlan.map(\.block).max() ?? 0) + extraRows, Self.maxBlocks)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Space.l) {
            SettingsCard(title: "Weekly plan") {
                SettingsRow(label: "Days a week", detail: daysDetail) {
                    Picker("Days a week", selection: Binding(
                        get: { studyDays },
                        set: { store.perform(["schedule", "days", String($0)]) }
                    )) {
                        ForEach(3...7, id: \.self) { Text("\($0)").tag($0) }
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                    .fixedSize()
                    .help("3: Mon, Wed, Fri. 4: Mon to Thu. 5: Mon to Fri. 6: Mon to Sat. 7: every day.")
                }
                SettingsRow(label: "Ease in", detail: rampDetail) {
                    Toggle("Ease in", isOn: Binding(
                        get: { store.dashboard?.ramp != nil },
                        set: { store.setRamp($0) }
                    ))
                    .toggleStyle(.switch)
                    .labelsHidden()
                    .help("One block a day this week, two the next, and so on until every block is back")
                }
                Grid(alignment: .leading, horizontalSpacing: Space.s, verticalSpacing: Space.s) {
                    GridRow {
                        Text("")
                        ForEach(Self.days, id: \.self) { day in
                            Text(day.capitalized).font(.app(12, .medium)).foregroundStyle(.secondary)
                        }
                    }
                    ForEach(1...rows, id: \.self) { block in
                        GridRow {
                            Text("Block \(block)").font(.app(12.5)).foregroundStyle(.secondary).gridColumnAlignment(.leading)
                            ForEach(Self.days, id: \.self) { day in
                                SlotMenu(day: day, block: block, slot: slot(day, block), subjects: subjects, store: store)
                            }
                        }
                    }
                }
                HStack {
                    Text(summary).font(.app(12)).foregroundStyle(.secondary)
                    Spacer()
                    Button("Add a block") { extraRows += 1 }
                        .disabled(rows >= Self.maxBlocks)
                }
            }
            SettingsCard(title: "Blocks") {
                SettingsRow(label: "Block length", detail: "Logged when a block is completed.") {
                    StepControl(
                        text: "\(prefs.blockMinutes) min", label: "Block length", value: $prefs.blockMinutes,
                        range: Preferences.blockRange, step: 15)
                }
                SettingsRow(label: "First block starts at", detail: "Sets the time beside each block.") {
                    StepControl(
                        text: String(format: "%d:%02d", prefs.dayStart / 60, prefs.dayStart % 60),
                        label: "First block starts at", value: $prefs.dayStart, range: 0...(23 * 60), step: 30)
                }
            }
            SettingsCard(title: "Missed days") {
                SettingsRow(
                    label: "Offer to make up",
                    detail: "How long an unfinished day stays on the home screen."
                ) {
                    RuleStep(
                        rule: "missed-days", label: "Offer to make up", value: store.dashboard?.rules.missedDays, range: 0...30, store: store
                    ) { $0 == 0 ? "Never" : "\($0) day\($0 == 1 ? "" : "s")" }
                }
            }
        }
    }

    private var subjects: [SubjectInfo] { store.subjectInfo.filter { $0.status == "active" } }

    /// The weekdays with at least one block, in week order.
    private var studyWeekdays: [String] {
        let used = Set(store.weekPlan.map(\.day))
        return Self.days.filter(used.contains)
    }

    private var studyDays: Int { studyWeekdays.count }

    /// Where easing in stands, or what turning it on does.
    private var rampDetail: String {
        guard let ramp = store.dashboard?.ramp else {
            return "Start with 1 block a day this week and add one each week until every block is back. The courses keep their order, so none loses its turn."
        }
        let full = "All \(ramp.weeks) blocks from \(Days.long(ramp.fullFrom))."
        if ramp.week < 1 { return "Starts \(Days.long(ramp.from)) with 1 block a day. " + full }
        let blocks = ramp.week == 1 ? "1 block" : "\(ramp.week) blocks"
        return "Week \(ramp.week) of \(ramp.weeks): \(blocks) a day, taking the courses in their usual order. " + full
    }

    private var daysDetail: String {
        let names = studyWeekdays.map(\.capitalized).joined(separator: ", ")
        return (names.isEmpty ? "No study days yet." : "\(names).")
            + " A shorter week keeps the days it drops and brings them back when it grows."
    }

    private func slot(_ day: String, _ block: Int) -> ScheduleSlot? {
        store.weekPlan.first { $0.day == day && $0.block == block }
    }

    private var summary: String {
        let blocks = store.weekPlan.count
        let days = Set(store.weekPlan.map(\.day)).count
        return "\(blocks) block\(blocks == 1 ? "" : "s") on \(days) day\(days == 1 ? "" : "s"), \(hours(blocks * prefs.blockMinutes)) in a full week"
    }
}

/// One cell of the weekly plan: shows what is in the block and changes it.
private struct SlotMenu: View {
    let day: String
    let block: Int
    let slot: ScheduleSlot?
    let subjects: [SubjectInfo]
    let store: Store

    var body: some View {
        let index = subjects.firstIndex { $0.id == slot?.subjectId }
        let tint = slot == nil ? Color.secondary : slot?.kind == "review" ? Color.gray : Tint.color(index)
        Menu {
            Section("Study") {
                ForEach(subjects) { subject in
                    Button(subject.name) { set(subject.id, kind: "study") }
                }
            }
            Section("Tutor session") {
                ForEach(subjects) { subject in
                    Button(subject.name) { set(subject.id, kind: "tutor") }
                }
            }
            Divider()
            Button("Review") { set("review", kind: "review") }
            Button("Empty") { store.perform(["schedule", "clear", day, String(block)]) }
                .disabled(slot == nil)
        } label: {
            HStack(spacing: 3) {
                if slot?.kind == "tutor" { Image(systemName: "bubble.left.and.bubble.right.fill") }
                Text(title).lineLimit(1).minimumScaleFactor(0.75)
                Spacer(minLength: 0)
            }
            .font(.app(11.5, .medium))
            .foregroundStyle(tint)
            .padding(.horizontal, 6)
            .frame(maxWidth: .infinity, minHeight: 28)
            .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(tint.opacity(slot == nil ? 0.08 : 0.16)))
            .contentShape(Rectangle())
        }
        .menuStyle(.button)
        .buttonStyle(PressStyle())
        .focusRing(.rounded(7))
        .menuIndicator(.hidden)
        .help("\(day.capitalized), block \(block): \(title)\(slot?.kind == "tutor" ? ", tutor session" : "")")
        .accessibilityLabel("\(day.capitalized), block \(block), \(title)\(slot?.kind == "tutor" ? ", tutor session" : "")")
    }

    private var title: String {
        guard let slot else { return "Empty" }
        guard let id = slot.subjectId else { return "Review" }
        return subjects.first { $0.id == id }?.name ?? id
    }

    private func set(_ target: String, kind: String) {
        store.perform(["schedule", "set", day, String(block), target, "--kind", kind])
    }
}

// MARK: Reminders

private struct RemindersPane: View {
    @ObservedObject var prefs: Preferences
    /// What macOS has waiting, read when the pane opens or a choice changes.
    @Local private var pending = ""
    @Local private var denied = false

    var body: some View {
        VStack(alignment: .leading, spacing: Space.l) {
            HStack(alignment: .top, spacing: Space.l) {
                SettingsCard(title: "Remind me about") {
                    SwitchRow(label: "Tests", detail: "Dated and undated tests.", isOn: $prefs.remindTests)
                    SwitchRow(label: "Homework", detail: "Exercises with a due date.", isOn: $prefs.remindHomework)
                }
                SettingsCard(title: "When") {
                    SettingsRow(label: "Days ahead", detail: "How early a deadline shows.") {
                        StepControl(
                            text: prefs.remindAhead == 0 ? "On the day" : "\(prefs.remindAhead) day\(prefs.remindAhead == 1 ? "" : "s")",
                            label: "Days ahead", value: $prefs.remindAhead, range: Preferences.aheadRange)
                    }
                }
            }
            SettingsCard(title: "macOS notifications") {
                SettingsRow(
                    label: "Send notifications",
                    detail: Reminders.available
                        ? "A banner for each reminder above."
                        : "Notifications need the installed app in ~/Applications."
                ) {
                    Toggle("Send notifications", isOn: Binding(get: { prefs.notify }, set: setNotify))
                        .toggleStyle(.switch)
                        .labelsHidden()
                        .disabled(!Reminders.available)
                }
                SwitchRow(
                    label: "Study days", detail: "A banner with the day's open blocks.",
                    isOn: $prefs.notifyStudy)
                    .disabled(!prefs.notify)
                SettingsRow(label: "Time of day") {
                    StepControl(
                        text: Preferences.clockText(prefs.notifyTime), label: "Notification time",
                        value: $prefs.notifyTime, range: Preferences.timeRange, step: 15)
                }
                .disabled(!prefs.notify)
                if denied {
                    HStack(spacing: Space.s) {
                        Text("Notifications are turned off for MathsBar in System Settings.")
                            .font(.app(12))
                            .foregroundStyle(Color.orange.lifted)
                        Button("Open System Settings") {
                            openLink("x-apple.systempreferences:com.apple.Notifications-Settings.extension")
                        }
                    }
                } else if prefs.notify, !pending.isEmpty {
                    Text(pending).font(.app(12)).foregroundStyle(.secondary)
                }
            }
        }
        .onAppear(perform: readPending)
        .onChange(of: [prefs.notifyTime, prefs.remindAhead, prefs.notify ? 1 : 0, prefs.notifyStudy ? 1 : 0]) { readPending() }
    }

    private func setNotify(_ on: Bool) {
        guard on else {
            prefs.notify = false
            denied = false
            return
        }
        Reminders.shared.requestPermission { granted in
            prefs.notify = granted
            denied = !granted
            readPending()
        }
    }

    private func readPending() {
        // Scheduling is quick but not instant; read after it has settled.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
            Reminders.shared.pending { count, next in
                let formatter = DateFormatter()
                formatter.locale = Locale(identifier: "en_GB")
                formatter.dateFormat = "EEE d MMM 'at' H:mm"
                pending = count == 0
                    ? "Nothing is waiting in the next two weeks."
                    : "\(count) notification\(count == 1 ? "" : "s") waiting\(next.map { ", the next on \(formatter.string(from: $0))" } ?? "")."
            }
        }
    }
}

// MARK: Tests

/// A stepper bound to one of the store's rules.
private struct RuleStep: View {
    let rule: String
    /// The setting's name, for VoiceOver.
    let label: String
    let value: Int?
    let range: ClosedRange<Int>
    let store: Store
    let text: (Int) -> String

    var body: some View {
        StepControl(
            text: value.map(text) ?? "", label: label,
            value: Binding(get: { value ?? range.lowerBound }, set: { store.setRule(rule, $0) }), range: range)
            .disabled(value == nil)
    }
}

private struct TestsPane: View {
    @ObservedObject var store: Store

    var body: some View {
        let rules = store.dashboard?.rules
        let auto = rules?.autoTests ?? false
        VStack(alignment: .leading, spacing: Space.l) {
            SettingsCard(title: "Chapter tests") {
                SettingsRow(
                    label: "Schedule tests for me",
                    detail: "A test after each finished chapter."
                ) {
                    Toggle("Schedule tests for me", isOn: Binding(
                        get: { auto }, set: { store.setRule("auto-tests", $0 ? 1 : 0) }))
                        .toggleStyle(.switch)
                        .labelsHidden()
                        .disabled(rules == nil)
                }
                SettingsRow(
                    label: "Gap before a chapter test",
                    detail: "Days from finishing a chapter to its test."
                ) {
                    RuleStep(rule: "test-gap", label: "Gap before a chapter test", value: rules?.testGap, range: 0...30, store: store) {
                        $0 == 0 ? "Same day" : "\($0) day\($0 == 1 ? "" : "s")"
                    }
                }
                .disabled(!auto)
                SettingsRow(
                    label: "Review test",
                    detail: "A test on the book so far."
                ) {
                    RuleStep(rule: "review-every", label: "Review test", value: rules?.reviewEvery, range: 0...12, store: store) {
                        $0 == 0 ? "None" : $0 == 1 ? "Each chapter" : "Every \($0)"
                    }
                }
                .disabled(!auto)
            }
            SettingsCard(title: "Taking a test") {
                SettingsRow(
                    label: "Test window",
                    detail: "Days a test stays open after its date."
                ) {
                    RuleStep(rule: "test-window", label: "Test window", value: rules?.testWindow, range: 0...30, store: store) {
                        $0 == 0 ? "On the day" : "\($0) day\($0 == 1 ? "" : "s")"
                    }
                }
                HStack(spacing: Space.s) {
                    Text(summary).font(.app(12)).foregroundStyle(.secondary)
                    Spacer()
                    Button("Schedule now") { store.perform(["test", "sync"]) }
                        .disabled(!auto)
                        .help("Adds the tests the rules call for, for chapters already finished")
                }
            }
        }
    }

    private var summary: String {
        let tests = store.dashboard?.tests ?? []
        let byRule = tests.filter(\.auto).count
        let undated = tests.filter { $0.dueOn == nil }.count
        return "\(tests.count) upcoming test\(tests.count == 1 ? "" : "s"), \(byRule) scheduled by these rules, \(undated) with no date."
    }
}

// MARK: Set up

private struct SetupPane: View {
    @ObservedObject var store: Store
    @ObservedObject var prefs: Preferences

    var body: some View {
        VStack(alignment: .leading, spacing: Space.l) {
            HStack(alignment: .top, spacing: Space.l) {
                SettingsCard(title: "What opens") {
                    SwitchRow(label: "Tutor thread in T3 Code", isOn: $prefs.setupThread)
                    SwitchRow(label: "Book at the section's page", isOn: $prefs.setupBooks)
                    SettingsRow(label: "Videos for each subject") {
                        StepControl(
                            text: prefs.setupVideos == 0 ? "None" : "\(prefs.setupVideos)", label: "Videos for each subject",
                            value: $prefs.setupVideos, range: Preferences.videoRange)
                    }
                    SwitchRow(
                        label: "Copy an opening message", detail: "Paste it into the thread to start the session.",
                        isOn: $prefs.setupPrompt)
                }
                SettingsCard(title: "Windows") {
                    Picker("Arrange", selection: $prefs.setupLayout) {
                        ForEach(SetupLayout.allCases) { Text($0.title).tag($0) }
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                    DeskPicture(
                        layout: prefs.setupLayout, tutor: prefs.setupThread, video: prefs.setupVideos > 0,
                        book: prefs.setupBooks)
                    Text(layoutText)
                        .font(.app(11.5))
                        .foregroundStyle(desktopsShort ? Color.orange.lifted : Color.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                    if store.setupProbe?.browser ?? "Ardia" == "Ardia" {
                        SettingsRow(label: "Ardia profile", detail: "Videos and books open in it, in windows set up keeps for them.") {
                            Picker("Ardia profile", selection: $prefs.setupProfile) {
                                Text(firstProfile).tag("first")
                                ForEach(profiles, id: \.self) { Text($0).tag($0) }
                            }
                            .labelsHidden()
                            .fixedSize()
                        }
                    }
                    SwitchRow(label: "Hide other apps", isOn: $prefs.setupHide)
                }
            }
            SettingsCard(title: "Books and threads") {
                if store.subjectInfo.isEmpty {
                    Text("Reading the subjects").font(.app(12)).foregroundStyle(.secondary)
                }
                ForEach(Array(store.subjectInfo.enumerated()), id: \.element.id) { index, subject in
                    BookSettingsRow(subject: subject, tint: Tint.color(index), store: store)
                }
            }
        }
    }
}

extension SetupPane {
    /// Fewer desktops than the desktops layout fills.
    private var desktopsShort: Bool {
        guard prefs.setupLayout == .desktops, let count = store.setupProbe?.desktops else { return false }
        return count < 3
    }

    private var layoutText: String {
        switch prefs.setupLayout {
        case .desktops:
            if desktopsShort, let count = store.setupProbe?.desktops {
                return "There \(count == 1 ? "is" : "are") only \(count) desktop\(count == 1 ? "" : "s"), so the last windows share one. Add desktops in Mission Control."
            }
            return "Each fills its own desktop: the tutor on 1, the video on 2, the book on 3. Set up switches with the Switch to Desktop shortcuts in Keyboard Shortcuts, Mission Control, and ends on Desktop 1."
        case .left: return "The tutor takes the left half; the video and book share the right half."
        case .right: return "The tutor takes the right half; the video and book share the left half."
        case .none: return "Windows open where macOS puts them."
        }
    }

    /// Ardia's profiles, with the chosen one kept even when Ardia is closed.
    private var profiles: [String] {
        var names = store.setupProbe?.profiles ?? []
        if prefs.setupProfile != "first", !names.contains(prefs.setupProfile) { names.append(prefs.setupProfile) }
        return names
    }

    private var firstProfile: String {
        guard let first = store.setupProbe?.profiles?.first else { return "First profile" }
        return "First profile (\(first))"
    }
}

private struct BookSettingsRow: View {
    let subject: SubjectInfo
    let tint: Color
    let store: Store

    var body: some View {
        HStack(spacing: Space.m) {
            Circle().fill(tint).frame(width: 10, height: 10)
            VStack(alignment: .leading, spacing: 1) {
                Text(subject.book.isEmpty ? subject.name : subject.book).font(.app(13)).lineLimit(1)
                Text(fileText)
                    .font(.app(11.5))
                    .foregroundStyle(subject.bookFile == nil ? Color.orange.lifted : Color.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
            Spacer(minLength: Space.s)
            Label(subject.thread == nil ? "No thread" : "Thread linked", systemImage: subject.thread == nil ? "exclamationmark.circle" : "checkmark.circle.fill")
                .font(.app(11.5))
                .foregroundStyle(subject.thread == nil ? Color.orange.lifted : Color.green.lifted)
            Button("Paste thread link") { pasteThread() }
                .help("Copy the thread's link in T3 Code, then click here")
            Button(subject.bookFile == nil ? "Choose file" : "Change file") { chooseFile() }
        }
    }

    private var fileText: String {
        guard let file = subject.bookFile else { return "No book file yet" }
        let name = file.hasPrefix("http") ? file : (file as NSString).lastPathComponent
        // Only a PDF or a web link opens at a page; other files open in their own app.
        let pdf = file.hasPrefix("http") || file.lowercased().hasSuffix(".pdf")
        guard pdf else { return "\(name), opens in its own app where you left off" }
        return "\(name), \(subject.unitsWithPage) of \(subject.units) sections have a page"
    }

    private func chooseFile() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.pdf, .epub]
        panel.allowsMultipleSelection = false
        panel.message = "Choose the file for \(subject.book.isEmpty ? subject.name : subject.book)"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        store.perform(["subject", "book", subject.id, url.path])
    }

    private func pasteThread() {
        let text = NSPasteboard.general.string(forType: .string)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        guard !text.isEmpty else {
            store.error = "The clipboard is empty. Copy the thread's link in T3 Code first."
            return
        }
        store.perform(["subject", "thread", subject.id, text])
    }
}

// MARK: General

private struct GeneralPane: View {
    let store: Store
    @ObservedObject var prefs: Preferences
    @Local private var launchAtLogin = LoginItem.isEnabled

    var body: some View {
        VStack(alignment: .leading, spacing: Space.l) {
            HStack(alignment: .top, spacing: Space.l) {
                SettingsCard(title: "Display") {
                    Text("Text size").font(.app(13))
                    Picker("Text size", selection: $prefs.textSize) {
                        ForEach(TextSize.allCases) { Text($0.title).tag($0) }
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                    Text("Theme").font(.app(13)).padding(.top, Space.xs)
                    Picker("Theme", selection: $prefs.theme) {
                        ForEach(AppTheme.allCases) { Text($0.title).tag($0) }
                    }
                    .pickerStyle(.segmented)
                    .labelsHidden()
                    Text(prefs.theme.blurb).font(.app(11.5)).foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                }
                SettingsCard(title: "Start") {
                    SettingsRow(label: "Open at login") {
                        Toggle("Open at login", isOn: Binding(
                            get: { launchAtLogin },
                            set: { enabled in
                                do {
                                    try LoginItem.setEnabled(enabled)
                                } catch {
                                    store.error = (error as? CLI.Failure)?.message ?? error.localizedDescription
                                }
                                launchAtLogin = LoginItem.isEnabled
                            }
                        ))
                        .toggleStyle(.switch)
                        .labelsHidden()
                    }
                }
            }
            SettingsCard(title: "Data") {
                HStack(spacing: Space.s) {
                    Button("Refresh") { store.refresh() }
                    Button("Open maths folder") { NSWorkspace.shared.open(CLI.home) }
                    Button("Open progress.md") { NSWorkspace.shared.open(CLI.home.appendingPathComponent("progress.md")) }
                    Spacer()
                    Button("Quit MathsBar") { NSApplication.shared.terminate(nil) }
                }
            }
        }
        .onAppear { launchAtLogin = LoginItem.isEnabled }
    }
}
