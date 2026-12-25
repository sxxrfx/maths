import SwiftUI

// MARK: Model

/// One planned block of a day, with whether it has been logged and what it is for.
struct DayBlock: Identifiable, Equatable {
    var number: Int
    var kind: String
    var subjectId: String?
    var subjectName: String?
    var done: Bool
    var minutes: Int
    /// The session that completed it, which undoing removes.
    var sessionId: Int?
    /// The section the block is for: the current one today, a forecast on later days.
    var reading: UnitRef?
    /// Exercises assigned for that section, and how many are not yet attempted.
    var exercises = 0
    var exercisesLeft = 0
    var exercisesDue: String?
    var video: VideoItem?
    var videoWatched = false
    /// Sections finished on this day, shown ticked.
    var finished: [UnitRef] = []

    var id: Int { number }
    var title: String { subjectName ?? "Review" }
}

enum DayState {
    case rest, done, today, upcoming, partly, missed, skipped
    /// A study day before the first logged session.
    case notStarted

    var symbol: String {
        switch self {
        case .rest: "moon"
        case .done: "checkmark"
        case .today: "bolt"
        case .upcoming: "calendar"
        case .partly, .missed: "exclamationmark.triangle"
        case .skipped: "forward.end"
        case .notStarted: "circle.dashed"
        }
    }

    var tint: Color {
        switch self {
        case .rest, .upcoming, .skipped, .notStarted: .secondary
        case .done: Palette.ok
        case .today: Theme.accent
        case .partly: Palette.warn
        case .missed: Palette.bad
        }
    }
}

struct DayPlan {
    var date: String
    var isToday: Bool
    var isFuture: Bool
    var blocks: [DayBlock]
    var minutes: Int
    var tests: [DayTest]
    var homework: [DayHomework]
    /// Set when the day was skipped, added or moved.
    var change: DayChange?
    /// A past day before the first logged session.
    var beforeStart = false
    /// Blocks pushed back, whose courses moved to the next block.
    var pushed: [Int] = []

    var doneCount: Int { blocks.filter(\.done).count }
    var skipped: Bool { change?.kind == "skip" }
    var extra: Bool { change?.kind == "extra" }

    var state: DayState {
        // A day let go after some of it was done counts for what was done.
        if skipped, doneCount == 0 { return .skipped }
        if blocks.isEmpty { return .rest }
        if doneCount == blocks.count { return .done }
        if isFuture { return .upcoming }
        if isToday { return .today }
        if beforeStart, doneCount == 0 { return .notStarted }
        return doneCount > 0 ? .partly : .missed
    }

    private var blockWord: String { blocks.count == 1 ? "block" : "blocks" }

    var label: String {
        switch state {
        case .rest: minutes > 0 ? "\(hours(minutes)) on a rest day" : "Rest day"
        case .done: "Completed"
        case .upcoming: "\(blocks.count) \(blockWord)"
        case .today, .partly: "\(doneCount) of \(blocks.count) completed"
        case .missed: "Missed"
        case .skipped: change?.otherDay.map { "Moved to \(Days.short($0))" } ?? "Skipped"
        case .notStarted: "Before you started"
        }
    }

    /// The few words under a day in the week strip.
    var brief: String {
        switch state {
        case .rest: "Rest"
        case .done: minutes > 0 ? hours(minutes) : "Done"
        case .upcoming: ""
        case .today: "\(doneCount) of \(blocks.count)"
        case .partly: "\(blocks.count - doneCount) left"
        case .missed: "Missed"
        case .skipped: change?.otherDay == nil ? "Skipped" : "Moved"
        case .notStarted: ""
        }
    }

    /// The line under the day's name.
    var sentence: String {
        switch state {
        case .rest: minutes > 0 ? "Rest day, \(hours(minutes)) studied" : "Rest day"
        case .done: "Completed" + (minutes > 0 ? ", \(hours(minutes))" : "")
        case .upcoming: doneCount > 0 ? "\(doneCount) of \(blocks.count) completed ahead" : ""
        case .today: "\(doneCount) of \(blocks.count) completed"
        case .partly: "\(blocks.count - doneCount) of \(blocks.count) left"
        case .missed: "Missed"
        case .skipped: change?.otherDay == nil ? "Skipped" : "Moved"
        case .notStarted: "Before you started"
        }
    }

    /// `Extra day`, or where an extra day's blocks came from.
    var extraLabel: String? {
        guard extra else { return nil }
        return change?.otherDay.map { "From \(Days.short($0))" } ?? "Extra day"
    }
}

/// A button on a reminder that settles it with one command.
struct NoticeAction: Identifiable {
    var title: String
    var help: String
    var command: [String]
    var id: String { title }
}

/// A deadline close enough to act on.
struct Notice: Identifiable {
    var id: String
    var symbol: String
    var tint: Color
    var title: String
    var detail: String
    var target: Tab
    var actions: [NoticeAction] = []
}

/// Everything a home layout draws from: the dashboard, the month and the picked day.
struct Home {
    let dashboard: Dashboard
    let month: MonthCalendar?
    let picked: String
    let store: Store
    let prefs: Preferences
    let forecast: Forecast

    init(dashboard: Dashboard, month: MonthCalendar?, picked: String, store: Store, prefs: Preferences) {
        self.dashboard = dashboard
        self.month = month
        self.picked = picked
        self.store = store
        self.prefs = prefs
        forecast = Forecast(dashboard: dashboard, month: month)
    }

    var today: String { dashboard.date }
    var weekDates: [String] { dashboard.week.days.map(\.date) }

    func subject(_ id: String?) -> SubjectProgress? {
        id.flatMap { id in dashboard.subjects.first { $0.id == id } }
    }

    func tint(_ id: String?) -> Color {
        Tint.color(id.flatMap { id in dashboard.subjects.firstIndex { $0.id == id } })
    }

    func plan(_ date: String) -> DayPlan {
        let isToday = date == today
        let day = month?.days.first { $0.date == date }
        var blocks: [DayBlock]
        if isToday, !dashboard.blocks.isEmpty || day == nil {
            blocks = dashboard.blocks.map { block in
                DayBlock(
                    number: block.block, kind: block.kind, subjectId: block.subjectId,
                    subjectName: block.subjectName, done: block.done, minutes: block.minutesLogged,
                    sessionId: day?.sessions.first { $0.block == block.block }?.id,
                    reading: block.reading, exercises: block.unitExercises, exercisesLeft: block.unitExercisesLeft,
                    exercisesDue: block.unitExercisesDue, video: block.video, videoWatched: block.videoWatched)
            }
        } else {
            blocks = (day?.planned ?? []).map { planned in
                let sessions = day?.sessions.filter { $0.block == planned.block } ?? []
                return DayBlock(
                    number: planned.block, kind: planned.kind, subjectId: planned.subjectId,
                    subjectName: planned.subjectName, done: !sessions.isEmpty,
                    minutes: sessions.reduce(0) { $0 + $1.minutes }, sessionId: sessions.first?.id)
            }
        }
        if date >= today { blocks = blocks.map { forecast.fill($0, on: date) } }
        var listed: Set<String> = []
        for index in blocks.indices {
            guard let subject = blocks[index].subjectId, listed.insert(subject).inserted else { continue }
            blocks[index].finished = forecast.finished(on: date, subject: subject)
        }
        return DayPlan(
            date: date, isToday: isToday, isFuture: date > today, blocks: blocks,
            minutes: day?.minutes ?? (isToday ? dashboard.week.days.first { $0.today }?.minutes ?? 0 : 0),
            tests: day?.tests ?? [], homework: day?.homework ?? [],
            change: day?.change ?? (isToday ? dashboard.change : nil),
            beforeStart: date < today && (dashboard.startedOn.map { date < $0 } ?? true),
            pushed: (isToday ? dashboard.pushed : nil) ?? day?.pushed ?? [])
    }

    /// The weekdays of the weekly plan that have blocks, as `mon`…`sun` with their block counts.
    var planDays: [(day: String, blocks: Int)] {
        ["mon", "tue", "wed", "thu", "fri", "sat", "sun"].compactMap { day in
            let count = store.weekPlan.filter { $0.day == day }.count
            return count > 0 ? (day, count) : nil
        }
    }

    /// The first later day with blocks, as far as the loaded month reaches.
    var nextStudyDay: String? {
        month?.days.first { $0.date > today && !$0.planned.isEmpty }?.date
    }

    /// The week holding `date`, Monday first, as far as the loaded month reaches.
    func week(of date: String) -> [String] {
        guard let days = month?.days, let index = days.firstIndex(where: { $0.date == date }) else { return weekDates }
        let offset = (days.firstIndex { $0.date == weekDates.first } ?? 0) % 7
        let start = index - ((index - offset) % 7 + 7) % 7
        return days[max(start, 0)..<min(start + 7, days.count)].map(\.date)
    }

    /// The week the picked day is in: the one the strip and the board show.
    var shownWeek: [String] { week(of: picked) }

    /// The same weekday a week earlier or later, when the loaded month reaches that far.
    func weekShift(_ direction: Int) -> String? {
        let target = Days.shift(picked, by: 7 * direction)
        return month?.days.contains { $0.date == target } == true ? target : nil
    }

    /// The week being shown and the one after it.
    var twoWeeks: [String] {
        guard let first = shownWeek.first, let days = month?.days,
              let start = days.firstIndex(where: { $0.date == first })
        else { return weekDates }
        return days[start..<min(start + 14, days.count)].map(\.date)
    }

    var notices: [Notice] {
        var notices: [Notice] = []
        if prefs.remindTests {
            for test in dashboard.tests {
                guard let left = test.daysLeft, left <= prefs.remindAhead else { continue }
                let target = Days.shift(today, by: 7)
                // A test stays open for a few days after its date, and is late only after that.
                let late = test.state == "overdue"
                let detail = test.state == "open"
                    ? test.openUntil.flatMap { $0 == today ? nil : "Test open until \(Days.short($0))" }
                        ?? "Test open, today is the last day"
                    : "Test \(Days.relative(left))"
                notices.append(Notice(
                    id: "test \(test.id)", symbol: "doc.text", tint: late ? Palette.bad : Palette.warn,
                    title: test.title, detail: detail, target: .deadlines,
                    actions: late
                        ? [NoticeAction(
                            title: "Move to \(Days.short(target))", help: "Gives the test a new date a week from today",
                            command: ["test", "due", String(test.id), target])]
                        : []))
            }
        }
        if prefs.remindHomework {
            for item in dashboard.homework {
                guard let left = item.daysLeft, left <= prefs.remindAhead else { continue }
                let target = Days.shift(today, by: 2)
                let title = left < 0
                    ? "\(item.unitLabel) exercises are \(-left) day\(left == -1 ? "" : "s") late"
                    : "\(item.unitLabel) exercises are due \(Days.relative(left))"
                notices.append(Notice(
                    id: "homework \(item.id)", symbol: "pencil", tint: left < 0 ? Palette.bad : Palette.warn,
                    title: title, detail: "\(item.open) left, \(item.subjectName)", target: .subject(item.subjectId),
                    actions: left <= 0
                        ? [NoticeAction(
                            title: "Move to \(Days.short(target))", help: "Gives these exercises two more days",
                            command: ["exercise", "due", item.subjectId, item.unitLabel, target])]
                        : []))
            }
        }
        for problem in dashboard.resources ?? [] where problem.level == "missing" {
            notices.append(Notice(
                id: "resource \(problem.id)", symbol: "books.vertical", tint: Palette.bad,
                title: problem.text, detail: "", target: .resources))
        }
        let undated = dashboard.tests.filter { $0.dueOn == nil }.count
        if prefs.remindTests, undated > 0 {
            notices.append(Notice(
                id: "undated", symbol: "calendar.badge.plus", tint: Palette.info,
                title: "\(undated) test\(undated == 1 ? " has" : "s have") no date",
                detail: "", target: .deadlines))
        }
        return notices
    }

    /// Completes a block, or takes that back. A section already ticked as read is finished with it,
    /// so the next block of the subject moves on; one not read stays for that next block.
    func toggle(_ block: DayBlock, on date: String) {
        var then: [[String]] = []
        if !block.done, let unit = finishable(block, on: date), let subject = block.subjectId {
            then = [["unit", "done", subject, unit.label]]
        }
        store.setComplete(
            !block.done, block: block.number, subject: block.subjectId, tutor: block.kind == "tutor",
            day: date == today ? nil : date, session: block.sessionId, then: then)
    }

    /// The day makes up a missed one, so it holds exactly the courses that were missed.
    func catchesUp(_ date: String) -> Bool {
        let change = month?.days.first { $0.date == date }?.change ?? (date == today ? dashboard.change : nil)
        return change?.catchUp == true
    }

    func pick(_ date: String) {
        store.homeDay = date == today ? nil : date
    }
}

// MARK: Building blocks

private struct CardShape: ViewModifier {
    var padding: CGFloat
    var tint: Color?

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: Radius.card, style: .continuous)
        content
            .padding(padding)
            .background(shape.fill(tint.map { $0.opacity(0.09) } ?? Color.clear))
            .background(shape.fill(Glass.card))
            .overlay(shape.strokeBorder(tint.map { $0.opacity(0.5) } ?? Glass.line))
    }
}

extension View {
    /// The glass panel every group of content sits on; a tint marks one that needs attention.
    func card(padding: CGFloat = Space.m, tint: Color? = nil) -> some View {
        modifier(CardShape(padding: padding, tint: tint))
    }
}

/// Dims while pressed or disabled; for buttons that draw their own shape.
struct PressStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        Pressed(configuration: configuration)
    }

    private struct Pressed: View {
        let configuration: Configuration
        @Environment(\.isEnabled) private var enabled

        var body: some View {
            configuration.label
                .opacity(!enabled ? 0.4 : configuration.isPressed ? 0.65 : 1)
                .contentShape(Rectangle())
        }
    }
}

/// The shape of a pill: glass when it has no colour of its own.
private struct PillShape: ViewModifier {
    var tint: Color?
    var small = false

    func body(content: Content) -> some View {
        let scale = Preferences.shared.textSize.scale
        content
            .font(.app(small ? 12 : 13, .medium))
            .lineLimit(1)
            .foregroundStyle(tint?.lifted ?? Color.primary)
            .padding(.horizontal, small ? Space.s + 2 : Space.m)
            .frame(height: (small ? 26 : 30) * scale)
            .fixedSize()
            .background(Capsule().fill(tint.map { $0.opacity(0.2) } ?? Glass.fill))
            .overlay(CapsuleLine().stroke(tint.map { $0.opacity(0.45) } ?? Glass.line, lineWidth: 1))
            .contentShape(Capsule())
    }
}

/// A capsule in one colour, for the actions beside the complete button.
struct PillStyle: ButtonStyle {
    var tint: Color = Theme.accent
    var small = false

    func makeBody(configuration: Configuration) -> some View {
        Pill(configuration: configuration, tint: tint == .secondary ? nil : tint, small: small)
    }
}

/// A plain glass capsule, for actions that are offered but not urged.
struct GlassPillStyle: ButtonStyle {
    var small = false

    func makeBody(configuration: Configuration) -> some View {
        Pill(configuration: configuration, tint: nil, small: small)
    }
}

private struct Pill: View {
    let configuration: ButtonStyleConfiguration
    let tint: Color?
    let small: Bool
    @Environment(\.isEnabled) private var enabled

    var body: some View {
        configuration.label
            .modifier(PillShape(tint: tint, small: small))
            .opacity(!enabled ? 0.4 : configuration.isPressed ? 0.65 : 1)
    }
}

/// An icon with a heading, the title of a group.
struct SectionLabel: View {
    let symbol: String
    let title: String
    var tint: Color = Theme.accent

    var body: some View {
        HStack(spacing: Space.s) {
            Image(systemName: symbol).foregroundStyle(tint.lifted)
            Text(title)
        }
        .font(.app(14, .semibold))
    }
}

struct Chip: View {
    let symbol: String
    let text: String
    var tint: Color = .secondary

    var body: some View {
        HStack(spacing: Space.xs) {
            Image(systemName: symbol)
            Text(text).lineLimit(1)
        }
        .font(.app(11.5, .medium))
        .foregroundStyle(tint == .secondary ? tint : tint.lifted)
        .padding(.horizontal, Space.s)
        .padding(.vertical, 3)
        .background(Capsule().fill(tint.opacity(0.16)))
    }
}

struct EmptyNote: View {
    let text: String

    init(_ text: String) { self.text = text }

    var body: some View {
        Text(text)
            .font(.app(13))
            .foregroundStyle(.secondary)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// The block's number in a soft disc of its subject's colour.
struct BlockBadge: View {
    let number: Int
    let tint: Color
    var size: CGFloat = 28

    var body: some View {
        Text("\(number)")
            .font(.system(size: size * 0.5, weight: .semibold, design: .rounded))
            .foregroundStyle(tint.lifted)
            .frame(width: size, height: size)
            .background(Circle().fill(tint.opacity(0.26)))
            .accessibilityHidden(true)
    }
}

/// Marks a block complete, or takes that back. Same size in both states, so nothing moves.
struct CompleteButton: View {
    let home: Home
    let date: String
    let block: DayBlock
    /// A bare tick for rows.
    var compact = false
    /// Drawn in the accent colour: the block to do now.
    var primary = false

    var body: some View {
        let scale = home.prefs.textSize.scale
        Button {
            home.toggle(block, on: date)
        } label: {
            if compact {
                Image(systemName: block.done ? "checkmark.circle.fill" : "circle")
                    .font(.app(19))
                    .foregroundStyle(block.done ? Palette.ok : Color.secondary)
                    .frame(width: 28, height: 28)
            } else {
                let tint: Color? = block.done ? Palette.ok : primary ? Theme.accent : nil
                HStack(spacing: Space.xs + 2) {
                    Image(systemName: block.done ? "checkmark" : "circle")
                    Text(block.done ? "Completed" : "Complete")
                }
                .font(.app(13, .medium))
                .lineLimit(1)
                .foregroundStyle(block.done ? Palette.ok.lifted : Color.primary)
                .frame(width: 138 * scale, height: 32 * scale)
                .background(Capsule().fill(tint.map { $0.opacity(block.done ? 0.2 : 0.3) } ?? Glass.fill))
                .overlay(CapsuleLine().stroke(tint.map { $0.opacity(0.6) } ?? Glass.line, lineWidth: 1))
                .contentShape(Capsule())
            }
        }
        .buttonStyle(PressStyle())
        .focusRing(.capsule)
        .disabled(block.done && block.sessionId == nil)
        .help(help)
        .accessibilityLabel("\(block.title), block \(block.number), \(block.done ? "completed" : "mark complete")")
    }

    private var help: String {
        if block.done { return "Take back: removes the logged session" }
        let ahead = date > home.today ? ", done ahead of \(Days.weekday(date))" : ""
        return "Logs \(home.prefs.blockMinutes) minutes for this block\(ahead)"
    }
}

/// The subject's name, which opens the subject.
struct SubjectLink: View {
    let home: Home
    let block: DayBlock
    var size: CGFloat = 14

    var body: some View {
        if let id = block.subjectId {
            Button(block.title) { home.store.tab = .subject(id) }
                .buttonStyle(PressStyle())
                .focusRing()
                .font(.app(size, .semibold))
                .lineLimit(1)
        } else {
            Text(block.title).font(.app(size, .semibold)).lineLimit(1)
        }
    }
}

/// The block's video thumbnail, or the book's cover when no video is queued.
struct BlockMedia: View {
    let home: Home
    let block: DayBlock

    var body: some View {
        let video = block.video
        Color.clear
            .aspectRatio(16 / 9, contentMode: .fit)
            .overlay {
                if let video {
                    Button {
                        openLink(video.url)
                    } label: {
                        RemoteImage(url: video.thumbnailUrl)
                            .overlay(alignment: .bottomLeading) {
                                Image(systemName: "play.circle.fill")
                                    .font(.system(size: 22))
                                    .foregroundStyle(.white)
                                    .shadow(radius: 3)
                                    .padding(Space.s)
                            }
                    }
                    .buttonStyle(PressStyle())
                    .focusRing()
                    .help(video.title)
                    .accessibilityLabel("Play \(video.title)")
                } else {
                    ZStack {
                        home.tint(block.subjectId).opacity(0.25)
                        if let cover = home.subject(block.subjectId)?.coverUrl {
                            RemoteImage(url: cover)
                                .aspectRatio(0.7, contentMode: .fit)
                                .clipShape(RoundedRectangle(cornerRadius: 3, style: .continuous))
                                .padding(Space.s)
                        } else {
                            Image(systemName: "arrow.triangle.2.circlepath").font(.system(size: 24)).foregroundStyle(.secondary)
                        }
                    }
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: Radius.control, style: .continuous))
    }
}

/// Opens the tutor thread, the book and the video for one block's subject.
struct SetupButton: View {
    let home: Home
    let block: DayBlock

    var body: some View {
        if let id = block.subjectId {
            let scale = home.prefs.textSize.scale
            Button {
                home.store.planSetup(subject: id)
            } label: {
                Image(systemName: home.prefs.setupLayout.symbol)
                    .font(.app(13, .medium))
                    .foregroundStyle(home.tint(id).lifted)
                    .frame(width: 32 * scale, height: 32 * scale)
                    .background(Circle().fill(Glass.fill))
                    .overlay(Circle().strokeBorder(Glass.line))
            }
            .buttonStyle(PressStyle())
            .focusRing(.circle)
            .help("Set up \(block.title): \(home.prefs.setupLayout.help)")
            .accessibilityLabel("Set up \(block.title)")
        }
    }
}

/// For a block that cannot be done: its course moves to the next block, later today, the
/// next study day or the next week, and every later course moves one block along.
struct PushBlockButton: View {
    let home: Home
    let date: String
    let block: DayBlock

    var body: some View {
        let scale = home.prefs.textSize.scale
        // A day that makes up a missed one has its courses pinned; the CLI refuses to push them.
        if !home.catchesUp(date) {
            Button {
                home.store.pushBlock(day: date, block: block.number)
            } label: {
                Image(systemName: "forward")
                    .font(.app(12, .medium))
                    .foregroundStyle(.secondary)
                    .frame(width: 32 * scale, height: 32 * scale)
                    .background(Circle().fill(Glass.fill))
                    .overlay(Circle().strokeBorder(Glass.line))
            }
            .buttonStyle(PressStyle())
            .focusRing(.circle)
            .help("Can't do it now: \(block.title) moves to the next block, and every later block's course moves one along")
            .accessibilityLabel("Push \(block.title) back a block")
        }
    }
}

/// Takes back the day's last push: that block gets its course back and later courses move back one.
struct UndoPushButton: View {
    let home: Home
    let plan: DayPlan

    var body: some View {
        if let last = plan.pushed.last {
            Button("Undo push") { home.store.undoPush(day: plan.date, block: last) }
                .buttonStyle(GlassPillStyle())
                .focusRing(.capsule)
                .help("Block \(last) gets its course back, and every later block's course moves back one")
        }
    }
}

/// A full card for one block: its section, its checklist and the complete button.
struct BlockCard: View {
    let home: Home
    let date: String
    let block: DayBlock
    var media = false
    /// For narrow columns: the complete button moves under the checklist.
    var brief = false

    var body: some View {
        let tint = home.tint(block.subjectId)
        let current = date == home.today && !block.done
            && home.plan(date).blocks.first { !$0.done }?.id == block.id
        let shape = RoundedRectangle(cornerRadius: Radius.card, style: .continuous)
        VStack(alignment: .leading, spacing: Space.m) {
            if media { BlockMedia(home: home, block: block) }
            HStack(alignment: .center, spacing: Space.s + 2) {
                BlockBadge(number: block.number, tint: tint)
                    .help("Block \(block.number), \(home.prefs.clock(block: block.number))")
                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: Space.xs + 2) {
                        Circle().fill(tint).frame(width: 8, height: 8).accessibilityHidden(true)
                        SubjectLink(home: home, block: block, size: 14.5)
                        if block.kind == "tutor" { Chip(symbol: "bubble.left.and.bubble.right", text: "Tutor", tint: tint) }
                    }
                    Text(subtitle)
                        .font(.app(13))
                        .foregroundStyle(block.reading == nil || block.done ? Color.secondary : tint.lifted)
                        .lineLimit(1)
                }
                Spacer(minLength: Space.xs)
                if !brief {
                    if !block.done, date >= home.today {
                        PushBlockButton(home: home, date: date, block: block)
                        SetupButton(home: home, block: block)
                    }
                    CompleteButton(home: home, date: date, block: block, primary: current)
                }
            }
            TaskList(home: home, date: date, block: block, wraps: brief)
            if brief {
                HStack(spacing: Space.s) {
                    CompleteButton(home: home, date: date, block: block, primary: current)
                    Spacer(minLength: 0)
                    if !block.done, date >= home.today {
                        PushBlockButton(home: home, date: date, block: block)
                        SetupButton(home: home, block: block)
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card(padding: Space.m + 2)
        .overlay {
            if current {
                shape.strokeBorder(tint.opacity(0.18), lineWidth: 4)
                shape.strokeBorder(tint.opacity(0.7), lineWidth: 1.5)
            }
        }
    }

    /// The section, or what the block is when it has none.
    private var subtitle: String {
        let clock = home.prefs.clock(block: block.number)
        let logged = block.minutes > 0 ? "\(hours(block.minutes)) logged" : "Completed"
        if block.done, date > home.today { return "Done ahead, \(logged.prefix(1).lowercased() + logged.dropFirst())" }
        if block.done, !block.finished.isEmpty { return logged }
        if let unit = block.reading {
            // The checklist below names the section in full, so this line gives the time instead.
            let listed = home.tasks(block, on: date).contains { $0.kind == .read }
            return listed ? clock : "\(unit.label)  \(unit.title)"
        }
        if block.subjectId == nil { return clock }
        if block.done { return logged }
        return date < home.today ? "Not done" : clock
    }
}

/// One line for a block: badge, subject, section and a tick.
struct BlockRow: View {
    let home: Home
    let date: String
    let block: DayBlock

    var body: some View {
        HStack(spacing: Space.s) {
            BlockBadge(number: block.number, tint: home.tint(block.subjectId), size: 24)
            VStack(alignment: .leading, spacing: 1) {
                SubjectLink(home: home, block: block, size: 13)
                Text(detail).font(.app(11.5)).foregroundStyle(.secondary).lineLimit(1)
            }
            Spacer(minLength: Space.xs)
            CompleteButton(home: home, date: date, block: block, compact: true)
        }
    }

    private var detail: String {
        var parts: [String] = []
        if block.done, !block.finished.isEmpty {
            parts.append("\(block.finished.map(\.label).joined(separator: ", ")) finished")
        } else if let unit = block.reading {
            parts.append("\(unit.label) \(unit.title)")
        }
        if block.kind == "tutor" { parts.append("tutor session") }
        if block.done, block.minutes > 0 { parts.append(hours(block.minutes)) }
        return parts.isEmpty ? home.prefs.clock(block: block.number) : parts.joined(separator: ", ")
    }
}

/// A day's state as an icon and a few words in its colour.
struct StateLine: View {
    let plan: DayPlan
    var text: String?
    var size: CGFloat = 12.5

    var body: some View {
        let words = text ?? plan.sentence
        if !words.isEmpty {
            HStack(spacing: Space.xs) {
                Image(systemName: plan.state.symbol)
                Text(words).lineLimit(1)
            }
            .font(.app(size, .medium))
            .foregroundStyle(plan.state.tint == .secondary ? Color.secondary : plan.state.tint.lifted)
        }
    }
}

/// The day's full date, how far it has got, and what can be done with the whole day.
struct DayHeader: View {
    let home: Home
    let date: String
    var compact = false
    /// Puts the actions under the date, for columns too narrow to hold both side by side.
    var stacked = false
    /// False where another control already leads back to today.
    var showsBack = true
    /// Only where the page title does not already name the day, as on the calendar.
    var dated = false

    var body: some View {
        let plan = home.plan(date)
        if stacked {
            below(plan)
        } else {
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .center, spacing: Space.s) {
                    names(plan)
                    Spacer(minLength: Space.s)
                    actions(plan)
                }
                below(plan)
            }
        }
    }

    private func below(_ plan: DayPlan) -> some View {
        VStack(alignment: .leading, spacing: Space.s) {
            names(plan)
            FlowLayout(spacing: Space.s) { actions(plan) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func names(_ plan: DayPlan) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            if dated { Text(Days.long(date)).font(.app(compact ? 17 : 20, .semibold)).lineLimit(1) }
            HStack(spacing: Space.s) {
                // "Undo move" or "Undo skip" beside it already says what happened to the day.
                StateLine(plan: plan, text: plan.skipped && plan.change != nil ? "" : nil)
                if let extra = plan.extraLabel {
                    Text(extra).font(.app(12.5)).foregroundStyle(.secondary).lineLimit(1)
                }
            }
            .fixedSize()
        }
        .fixedSize()
    }

    @ViewBuilder private func actions(_ plan: DayPlan) -> some View {
        if date != home.today, showsBack, !home.shownWeek.contains(home.today) {
            Button {
                home.pick(home.today)
            } label: {
                Label("Today", systemImage: "arrow.uturn.backward")
            }
            .buttonStyle(GlassPillStyle())
            .focusRing(.capsule)
            .help("Back to today")
        }
        DayActions(home: home, plan: plan)
    }
}

/// What can be done with a whole day: skip it, move it, catch it up, study on a free day, or undo any of those.
struct DayActions: View {
    let home: Home
    let plan: DayPlan

    private static let names = [
        "mon": "Monday", "tue": "Tuesday", "wed": "Wednesday", "thu": "Thursday", "fri": "Friday",
        "sat": "Saturday", "sun": "Sunday",
    ]

    var body: some View {
        // An unfinished past day moves to the next free day; a coming day only moves later.
        let free = home.dashboard.nextFreeDay.flatMap { plan.date < home.today || $0 > plan.date ? $0 : nil }
        UndoPushButton(home: home, plan: plan)
        if plan.change != nil {
            Button(undoTitle) { home.store.restore(day: plan.date) }
                .buttonStyle(GlassPillStyle())
                .focusRing(.capsule)
                .help("Puts this day back on the weekly plan")
            if plan.skipped, let other = plan.change?.otherDay {
                Button {
                    // A layout that shows one picked day goes there; the others open the calendar on it.
                    if home.store.tab == .overview, home.prefs.layout.picksDay {
                        home.pick(other)
                    } else {
                        home.store.show(day: other)
                    }
                } label: {
                    Label("Go to \(Days.weekday(other))", systemImage: "arrow.right")
                }
                .buttonStyle(GlassPillStyle())
                .focusRing(.capsule)
                .help("The blocks moved to \(Days.long(other))")
            }
            if !plan.skipped, plan.date >= home.today, plan.blocks.contains(where: { !$0.done }) {
                pushButton
            }
        } else if plan.blocks.contains(where: { !$0.done }) {
            if plan.date < home.today {
                if let free {
                    Button("Catch up on \(Days.weekday(free))") { home.store.move(day: plan.date, to: free) }
                        .buttonStyle(GlassPillStyle())
                        .focusRing(.capsule)
                        .help("Moves the open blocks to \(Days.long(free)), the next free day")
                }
                Button("Let it go") { home.store.skip(day: plan.date) }
                    .buttonStyle(GlassPillStyle())
                    .focusRing(.capsule)
                    .help("Drops the open blocks, so the day no longer counts as missed. The sections stay next in line.")
            } else {
                Button("Skip") { home.store.skip(day: plan.date) }
                    .buttonStyle(GlassPillStyle())
                    .focusRing(.capsule)
                    .help("Drops the open blocks of this day. The sections stay next in line.")
                if let free {
                    Button("Move to \(Days.weekdayShort(free))") { home.store.move(day: plan.date, to: free) }
                        .buttonStyle(GlassPillStyle())
                        .focusRing(.capsule)
                        .help("Moves the open blocks to \(Days.long(free)), the next free day")
                }
                pushButton
            }
        } else if plan.blocks.isEmpty, plan.date >= home.today, !home.planDays.isEmpty {
            Menu {
                Section("Study on this day, with the blocks of") {
                    ForEach(home.planDays, id: \.day) { item in
                        Button("\(Self.names[item.day] ?? item.day), \(item.blocks) block\(item.blocks == 1 ? "" : "s")") {
                            home.store.addStudyDay(plan.date, like: item.day)
                        }
                    }
                }
            } label: {
                Label("Add a study day", systemImage: "plus").modifier(PillShape())
            }
            .menuStyle(.button)
            .buttonStyle(PressStyle())
            .focusRing()
            .menuIndicator(.hidden)
            .fixedSize()
            .help("Study on this free day")
        }
    }

    private var pushButton: some View {
        Button("Push back a day") { home.store.push(day: plan.date) }
            .buttonStyle(GlassPillStyle())
            .focusRing(.capsule)
            .help("Moves the open blocks to the next day and every study day after it one day along, until a free day takes up the slack")
    }

    private var undoTitle: String {
        if plan.change?.otherDay != nil { return "Undo move" }
        return plan.skipped ? "Undo skip" : "Remove extra day"
    }
}

/// A day in full: header, block cards, anything due and what to do when nothing is planned.
struct DayPanel: View {
    let home: Home
    let date: String
    var columns = 1
    var media = false
    var brief = false
    var compactHeader = false

    var body: some View {
        let plan = home.plan(date)
        VStack(alignment: .leading, spacing: Space.m) {
            DayHeader(home: home, date: date, compact: compactHeader)
            if columns > 1 {
                HStack(alignment: .top, spacing: Space.m) {
                    ForEach(plan.blocks) { block in
                        BlockCard(home: home, date: date, block: block, media: media, brief: brief)
                    }
                }
            } else {
                ForEach(plan.blocks) { block in
                    BlockCard(home: home, date: date, block: block, media: media, brief: brief)
                }
            }
            if !plan.tests.isEmpty || !plan.homework.isEmpty { due(plan) }
        }
    }

    private func due(_ plan: DayPlan) -> some View {
        VStack(alignment: .leading, spacing: Space.s) {
            SectionLabel(symbol: "flag", title: "Due this day", tint: Palette.warn)
            ForEach(plan.tests) { test in
                Button {
                    home.store.tab = .deadlines
                } label: {
                    Label(test.title, systemImage: "doc.text").font(.app(13)).lineLimit(1)
                }
                .buttonStyle(PressStyle())
                .focusRing()
            }
            ForEach(plan.homework) { item in
                Button {
                    home.store.tab = .subject(item.subjectId)
                } label: {
                    Label(item.summary, systemImage: item.finished ? "checkmark" : "pencil")
                        .font(.app(13))
                        .foregroundStyle(item.finished ? .secondary : .primary)
                        .lineLimit(1)
                }
                .buttonStyle(PressStyle())
                .focusRing()
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card()
    }
}

/// Hours against the weekly target, split by subject, with a bar for each day that also picks the day.
struct WeekCard: View {
    let home: Home
    var bars = true

    /// Three default blocks, so a full planned day fills its bar.
    private static let fullDay = 225
    private static let barHeight: CGFloat = 50

    private struct Part: Identifiable {
        var id: Int
        var tint: Color
        var minutes: Int
    }

    var body: some View {
        let week = home.dashboard.week
        let streak = home.dashboard.streakDays
        VStack(alignment: .leading, spacing: Space.m) {
            (Text(hours(week.minutes)).font(.app(17, .bold))
                + Text(" of \(hours(week.targetMinutes)) this week").font(.app(14, .medium)).foregroundColor(.secondary))
                .monospacedDigit()
                .lineLimit(1)
                .minimumScaleFactor(0.8)
            split(week)
            if bars {
                let scale = max(Self.fullDay, week.days.map(\.minutes).max() ?? 0)
                HStack(alignment: .bottom, spacing: Space.xs) {
                    ForEach(week.days) { day in
                        bar(day, scale: scale)
                    }
                }
            }
            HStack(spacing: Space.xs) {
                if streak > 0 { Text("\(streak) day\(streak == 1 ? "" : "s") in a row") }
                Spacer(minLength: Space.xs)
                Text("\(week.blocksDone) of \(week.blocksPlanned) blocks")
            }
            .font(.app(12))
            .foregroundStyle(.secondary)
            .lineLimit(1)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card(padding: Space.m + 2)
    }

    /// The week's minutes as one bar, a stretch per subject.
    private func split(_ week: Week) -> some View {
        let parts = home.dashboard.subjects.enumerated().compactMap { index, subject in
            subject.minutesWeek > 0 ? Part(id: index, tint: Tint.color(index), minutes: subject.minutesWeek) : nil
        }
        let other = week.minutes - parts.reduce(0) { $0 + $1.minutes }
        let all = other > 0 ? parts + [Part(id: -1, tint: .gray, minutes: other)] : parts
        let whole = max(week.targetMinutes, week.minutes, 1)
        return GeometryReader { proxy in
            HStack(spacing: 0) {
                ForEach(all) { part in
                    part.tint.frame(width: proxy.size.width * CGFloat(part.minutes) / CGFloat(whole))
                }
                Spacer(minLength: 0)
            }
        }
        .frame(height: 8)
        .background(Glass.fill)
        .clipShape(Capsule())
        .accessibilityLabel("\(hours(week.minutes)) of \(hours(week.targetMinutes))")
    }

    private func parts(of date: String) -> [Part] {
        let sessions = home.month?.days.first { $0.date == date }?.sessions ?? []
        var minutes: [Int: Int] = [:]
        for session in sessions {
            let index = session.subjectId.flatMap { id in home.dashboard.subjects.firstIndex { $0.id == id } } ?? -1
            minutes[index, default: 0] += session.minutes
        }
        return minutes.keys.sorted().map { Part(id: $0, tint: $0 < 0 ? .gray : Tint.color($0), minutes: minutes[$0] ?? 0) }
    }

    private func bar(_ day: WeekDay, scale: Int) -> some View {
        let picked = day.date == home.picked
        let plan = home.plan(day.date)
        let free = plan.state == .rest || plan.state == .skipped
        let shape = RoundedRectangle(cornerRadius: 6, style: .continuous)
        var parts = parts(of: day.date)
        if parts.isEmpty, day.minutes > 0 { parts = [Part(id: -1, tint: .gray, minutes: day.minutes)] }
        return Button {
            home.pick(day.date)
        } label: {
            VStack(spacing: Space.xs + 2) {
                ZStack(alignment: .bottom) {
                    if free, day.minutes == 0 {
                        Hatch().stroke(Color.primary.opacity(0.16), lineWidth: 2)
                    } else {
                        (plan.state == .missed ? Palette.bad.opacity(0.24) : Color.primary.opacity(0.09))
                    }
                    VStack(spacing: 0) {
                        ForEach(parts.reversed()) { part in
                            part.tint.frame(height: Self.barHeight * CGFloat(part.minutes) / CGFloat(scale))
                        }
                    }
                }
                .frame(width: 14, height: Self.barHeight)
                .clipShape(shape)
                Text(String(day.day.prefix(2)))
                    .strikethrough(day.change == "skip")
                    .font(.app(11.5, day.today ? .bold : .regular))
                    .foregroundStyle(picked ? Theme.accent.lifted : day.today ? Color.primary : Color.secondary)
            }
            .frame(maxWidth: .infinity)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focusRing(.rounded(6))
        .help("\(Days.short(day.date)): \(day.minutes > 0 ? hours(day.minutes) : day.planned ? "nothing logged" : "rest day")")
        .accessibilityLabel("\(Days.long(day.date)), \(plan.label), \(hours(day.minutes)) studied")
        .accessibilityAddTraits(picked ? .isSelected : [])
    }
}

/// Diagonal stripes, for a day with nothing planned.
private struct Hatch: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        var y = rect.minY - rect.width
        while y < rect.maxY {
            path.move(to: CGPoint(x: rect.minX, y: y + rect.width))
            path.addLine(to: CGPoint(x: rect.maxX, y: y))
            y += 6
        }
        return path
    }
}

/// Unfinished days and the nearest deadlines, each with the buttons that settle it.
struct NoticeStack: View {
    let home: Home
    var limit = 2

    var body: some View {
        let missed = Array(home.dashboard.missed.reversed())
        let notices = home.notices
        let shownMissed = missed.prefix(limit)
        let shownNotices = notices.prefix(max(limit - shownMissed.count, 0))
        let more = missed.count + notices.count - shownMissed.count - shownNotices.count
        if !missed.isEmpty || !notices.isEmpty {
            VStack(alignment: .leading, spacing: Space.s + 2) {
                ForEach(shownMissed) { MissedCard(home: home, day: $0) }
                ForEach(shownNotices) { NoticeCard(notice: $0, store: home.store) }
                if more > 0 {
                    Button("\(more) more reminder\(more == 1 ? "" : "s")") {
                        home.store.tab = shownNotices.count < notices.count ? .deadlines : .calendar
                    }
                    .buttonStyle(PressStyle())
                    .focusRing()
                    .font(.app(12.5, .medium))
                    .foregroundStyle(Theme.accent.lifted)
                    .padding(.leading, Space.xs)
                }
            }
        }
    }
}

/// The frame of a reminder: an icon, two lines, and its buttons underneath.
private struct ReminderCard<Actions: View>: View {
    let symbol: String
    let tint: Color
    let title: String
    let detail: String
    var open: (() -> Void)?
    /// False leaves out the row of buttons and the gap above it.
    var hasActions = true
    @ViewBuilder let actions: Actions

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s + 2) {
            Button {
                open?()
            } label: {
                HStack(spacing: Space.s + 2) {
                    IconTile(symbol: symbol, tint: tint, size: 30)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(title).font(.app(13.5, .semibold)).lineLimit(2).multilineTextAlignment(.leading)
                        if !detail.isEmpty {
                            Text(detail).font(.app(12)).foregroundStyle(.secondary).lineLimit(1)
                        }
                    }
                    Spacer(minLength: 0)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(PressStyle())
            .focusRing()
            .disabled(open == nil)
            if hasActions { FlowLayout(spacing: Space.s) { actions } }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card(padding: Space.m, tint: tint)
    }
}

/// A study day left unfinished, with the two ways to settle it.
struct MissedCard: View {
    let home: Home
    let day: MissedDay

    var body: some View {
        let open = day.planned - day.done
        let subjects = home.plan(day.date).blocks.filter { !$0.done }.map(\.title)
        ReminderCard(
            symbol: "exclamationmark.triangle", tint: day.done == 0 ? Palette.bad : Palette.warn,
            title: day.done == 0
                ? "You missed \(Days.weekday(day.date))"
                : "\(open) block\(open == 1 ? "" : "s") left from \(Days.weekday(day.date))",
            detail: subjects.isEmpty ? Days.short(day.date) : subjects.joined(separator: ", "),
            open: { home.pick(day.date) }
        ) {
            if let free = home.dashboard.nextFreeDay {
                Button("Catch up on \(Days.weekday(free))") { home.store.move(day: day.date, to: free) }
                    .buttonStyle(GlassPillStyle())
                    .focusRing(.capsule)
                    .help("Moves the open blocks to \(Days.long(free)), the next free day")
            }
            Button("Let it go") { home.store.skip(day: day.date) }
                .buttonStyle(GlassPillStyle())
                .focusRing(.capsule)
                .help("Drops the open blocks, so the day no longer counts as missed. The sections stay next in line.")
        }
    }
}

struct NoticeCard: View {
    let notice: Notice
    let store: Store

    var body: some View {
        ReminderCard(
            symbol: notice.symbol, tint: notice.tint, title: notice.title, detail: notice.detail,
            open: { store.tab = notice.target }, hasActions: !notice.actions.isEmpty
        ) {
            ForEach(notice.actions) { action in
                Button(action.title) { store.perform(action.command) }
                    .buttonStyle(GlassPillStyle())
                    .focusRing(.capsule)
                    .help(action.help)
            }
        }
    }
}

/// A dot for each planned block of a day: filled once completed.
struct BlockDots: View {
    let home: Home
    let plan: DayPlan
    var size: CGFloat = 8

    var body: some View {
        HStack(spacing: 4) {
            ForEach(plan.blocks) { block in
                let tint = home.tint(block.subjectId)
                Circle()
                    .fill(tint.opacity(block.done || plan.isFuture || plan.isToday ? 1 : 0.25))
                    .overlay {
                        if block.done, plan.isFuture {
                            Image(systemName: "checkmark").font(.system(size: size * 0.6, weight: .black)).foregroundStyle(.black.opacity(0.7))
                        }
                    }
                    .frame(width: size, height: size)
            }
        }
        .frame(height: size)
        .accessibilityHidden(true)
    }
}

/// The seven days of a week across the top; picks the day shown below. The arrows turn the week.
struct WeekStrip: View {
    let home: Home

    var body: some View {
        HStack(spacing: Space.s) {
            WeekArrow(home: home, direction: -1)
            ForEach(home.shownWeek, id: \.self) { date in
                DayPill(home: home, date: date)
            }
            WeekArrow(home: home, direction: 1)
        }
        .fixedSize(horizontal: false, vertical: true)
    }
}

/// Turns the shown week back or forward, keeping the weekday.
struct WeekArrow: View {
    let home: Home
    let direction: Int

    var body: some View {
        let target = home.weekShift(direction)
        let shape = RoundedRectangle(cornerRadius: Radius.control + 2, style: .continuous)
        Button {
            if let target { home.pick(target) }
        } label: {
            Image(systemName: direction < 0 ? "chevron.left" : "chevron.right")
                .font(.app(12, .semibold))
                .foregroundStyle(.secondary)
                .frame(width: 24)
                .frame(maxHeight: .infinity)
                .background(shape.fill(Glass.card))
                .overlay(shape.strokeBorder(Glass.line))
                .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focusRing(.rounded(Radius.control + 2))
        .disabled(target == nil)
        .help(direction < 0 ? "The week before" : "The week after")
        .accessibilityLabel(direction < 0 ? "Previous week" : "Next week")
    }
}

private struct DayPill: View {
    let home: Home
    let date: String

    var body: some View {
        let plan = home.plan(date)
        let picked = date == home.picked
        let isToday = date == home.today
        let shape = RoundedRectangle(cornerRadius: Radius.card, style: .continuous)
        Button {
            home.pick(date)
        } label: {
            VStack(spacing: 3) {
                Text(isToday ? "Today" : Days.weekdayShort(date))
                    .font(.app(12, isToday ? .bold : .regular))
                    .foregroundStyle(isToday ? Color.primary : Color.secondary)
                Text(Days.dayNumber(date)).font(.app(19, .bold)).monospacedDigit()
                Group {
                    if plan.state == .upcoming {
                        BlockDots(home: home, plan: plan)
                    } else {
                        StateLine(plan: plan, text: plan.brief, size: 11.5)
                    }
                }
                .frame(height: 15 * home.prefs.textSize.scale)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, Space.s + 2)
            .background(shape.fill(picked ? Theme.accent.opacity(0.2) : Glass.card))
            .overlay(shape.strokeBorder(picked ? Theme.accent.opacity(0.75) : Glass.line, lineWidth: picked ? 1.5 : 1))
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focusRing(.rounded(Radius.card))
        .accessibilityLabel("\(Days.long(date)), \(plan.label)")
        .accessibilityAddTraits(picked ? .isSelected : [])
    }
}

/// The current month as a grid of days with their block dots.
struct MonthGrid: View {
    let home: Home

    private static let weekdays = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
    private let columns = Array(repeating: GridItem(.flexible(), spacing: Space.xs), count: 7)

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            HStack {
                SectionLabel(symbol: "calendar", title: home.month?.title ?? "This month", tint: .blue)
                Spacer()
                Button("Open calendar") { home.store.show(day: home.picked) }
                    .buttonStyle(.link)
                    .focusRing()
                    .font(.app(12))
            }
            HStack(spacing: Space.xs) {
                ForEach(Self.weekdays, id: \.self) { day in
                    Text(day).font(.app(11)).foregroundStyle(.secondary).frame(maxWidth: .infinity)
                }
            }
            LazyVGrid(columns: columns, spacing: Space.xs) {
                ForEach(home.month?.days ?? []) { day in
                    cell(day)
                }
            }
        }
        .card()
    }

    private func cell(_ day: CalendarDay) -> some View {
        let picked = day.date == home.picked
        let shape = RoundedRectangle(cornerRadius: Radius.control, style: .continuous)
        let due = !day.tests.isEmpty || !day.homework.isEmpty
        return Button {
            home.pick(day.date)
        } label: {
            VStack(spacing: 3) {
                Text("\(day.day)")
                    .font(.app(13, day.today ? .bold : .regular))
                    .foregroundStyle(day.today ? Theme.accent : day.inMonth ? Color.primary : Color.secondary.opacity(0.5))
                    .monospacedDigit()
                BlockDots(home: home, plan: home.plan(day.date), size: 6)
            }
            .frame(maxWidth: .infinity, minHeight: 46)
            .background(shape.fill(picked ? Theme.accent.opacity(0.22) : Color.primary.opacity(day.inMonth ? 0.05 : 0.02)))
            .overlay(shape.strokeBorder(picked ? Theme.accent : .clear, lineWidth: 1.5))
            .overlay(alignment: .topTrailing) {
                if due { Circle().fill(Color.orange).frame(width: 6, height: 6).padding(5) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focusRing(.rounded(Radius.control))
        .accessibilityLabel("\(Days.long(day.date)), \(home.plan(day.date).label)\(due ? ", something due" : "")")
        .accessibilityAddTraits(picked ? .isSelected : [])
    }
}

/// A video with its thumbnail; the picture opens it, the button marks it watched.
struct VideoCard: View {
    let home: Home
    let video: VideoItem

    var body: some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            Button {
                openLink(video.url)
            } label: {
                VStack(alignment: .leading, spacing: Space.xs) {
                    Color.clear
                        .aspectRatio(16 / 9, contentMode: .fit)
                        .overlay(RemoteImage(url: video.thumbnailUrl))
                        .clipShape(RoundedRectangle(cornerRadius: Radius.control, style: .continuous))
                    Text(video.title)
                        .font(.app(12, .medium))
                        .lineLimit(2, reservesSpace: true)
                        .multilineTextAlignment(.leading)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(PressStyle())
            .focusRing()
            .help("Open \(video.url)")
            HStack(spacing: Space.xs) {
                Circle().fill(home.tint(video.subjectId)).frame(width: 7, height: 7)
                Text(video.subjectName).font(.app(11)).foregroundStyle(.secondary).lineLimit(1)
                Spacer(minLength: Space.xs)
                Button {
                    home.store.perform(["video", "done", String(video.id)])
                } label: {
                    Image(systemName: "checkmark.circle").font(.app(15)).foregroundStyle(.secondary)
                }
                .buttonStyle(PressStyle())
                .focusRing()
                .help("Mark watched")
                .accessibilityLabel("Mark \(video.title) watched")
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// A book with how far through it you are; opens the subject.
struct BookRow: View {
    let home: Home
    let subject: SubjectProgress

    var body: some View {
        Button {
            home.store.tab = .subject(subject.id)
        } label: {
            HStack(spacing: Space.m) {
                RemoteImage(url: subject.coverUrl)
                    .frame(width: 38, height: 54)
                    .clipShape(RoundedRectangle(cornerRadius: 4, style: .continuous))
                VStack(alignment: .leading, spacing: Space.xs) {
                    Text(subject.name).font(.app(13, .semibold)).lineLimit(1)
                    ProgressBar(value: subject.unitsTotal > 0 ? Double(subject.unitsDone) / Double(subject.unitsTotal) : 0)
                        .tint(home.tint(subject.id))
                    Text("\(subject.unitsDone) of \(subject.unitsTotal) sections")
                        .font(.app(11.5))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .card(padding: Space.s + 2)
        }
        .buttonStyle(PressStyle())
        .focusRing()
        .accessibilityLabel("\(subject.name), \(subject.unitsDone) of \(subject.unitsTotal) sections")
    }
}
