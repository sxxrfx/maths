import SwiftUI

// MARK: Forecast

/// Which section each coming block reaches. The book is a queue: every study block not yet
/// completed takes the next unfinished section, so finishing early or late moves all that follows.
struct Forecast {
    struct Slot {
        var unit: UnitDetail?
        var video: VideoItem?
    }

    /// By day, then by block number. Covers today and the later days of the loaded month.
    private var slots: [String: [Int: Slot]] = [:]
    /// Sections finished on a day, by day and subject.
    private var finished: [String: [String: [UnitRef]]] = [:]

    init(dashboard: Dashboard, month: MonthCalendar?) {
        guard let detail = dashboard.detail else { return }
        var queues: [String: ArraySlice<UnitDetail>] = [:]
        var last: [String: UnitDetail] = [:]
        var videos: [String: [VideoItem]] = [:]
        let shownToday = Set(dashboard.blocks.compactMap { $0.video?.id })
        for subject in detail.subjects {
            queues[subject.id] = subject.units.filter { $0.status != "done" }[...]
            let name = dashboard.subjects.first { $0.id == subject.id }?.name ?? subject.id
            videos[subject.id] = subject.videos
                .filter { $0.status != "done" && !shownToday.contains($0.id) }
                .map {
                    VideoItem(
                        id: $0.id, subjectId: subject.id, subjectName: name, title: $0.title, url: $0.url,
                        minutes: $0.minutes, thumbnailUrl: $0.thumbnailUrl, unitLabel: $0.unitLabel)
                }
            for unit in subject.units {
                guard let day = unit.doneOn else { continue }
                finished[day, default: [:]][subject.id, default: []].append(
                    UnitRef(label: unit.label, title: unit.title, read: true))
            }
        }
        for day in month?.days ?? [] where day.date >= dashboard.date {
            let isToday = day.date == dashboard.date
            let blocks: [(number: Int, kind: String, subject: String?, done: Bool)] =
                isToday && !dashboard.blocks.isEmpty
                ? dashboard.blocks.map { ($0.block, $0.kind, $0.subjectId, $0.done) }
                : day.planned.map { planned in
                    (planned.block, planned.kind, planned.subjectId, day.sessions.contains { $0.block == planned.block })
                }
            for block in blocks {
                guard let subject = block.subject, let queue = queues[subject] else { continue }
                // A later block already completed was done ahead: what it covered is listed on the day it was done.
                if block.done, !isToday { continue }
                var slot = Slot()
                if block.kind == "study", !block.done {
                    slot.unit = queue.first
                    if let unit = queue.first {
                        last[subject] = unit
                        queues[subject] = queue.dropFirst()
                        let pool = videos[subject] ?? []
                        let index = pool.firstIndex { $0.unitLabel == unit.label } ?? pool.firstIndex { $0.unitLabel == nil }
                        if let index {
                            slot.video = pool[index]
                            videos[subject]?.remove(at: index)
                        }
                    }
                } else if block.kind == "tutor" {
                    // The tutor goes over the section just studied.
                    slot.unit = last[subject] ?? queue.first
                } else {
                    slot.unit = queue.first
                }
                slots[day.date, default: [:]][block.number] = slot
            }
        }
    }

    /// Gives a block of today or a later day its section, exercises and video.
    func fill(_ block: DayBlock, on date: String) -> DayBlock {
        guard let slot = slots[date]?[block.number], let unit = slot.unit else { return block }
        // Today's first block of a subject already carries what the store says about its section.
        if block.reading?.label == unit.label { return block }
        var block = block
        let open = unit.exercises.filter { $0.status == "assigned" }
        block.reading = UnitRef(label: unit.label, title: unit.title, read: unit.read)
        block.exercises = unit.exercises.count
        block.exercisesLeft = open.count
        block.exercisesDue = open.compactMap(\.dueOn).min()
        block.video = slot.video
        block.videoWatched = false
        return block
    }

    func finished(on date: String, subject: String) -> [UnitRef] {
        finished[date]?[subject] ?? []
    }
}

// MARK: Tasks

/// One line of a block's checklist: the reading, the exercises, the video or the session itself.
struct BlockTask: Identifiable {
    enum Kind {
        case read, exercises, video, session
    }

    enum Action {
        case command([String])
        case completeBlock
        case subject(String)
        case setup(String)
        case link(String)
    }

    var id: String
    var kind: Kind
    var title: String
    /// What is still open, such as `3 left, due Fri 18 Dec`.
    var note: String?
    var noteTint: Color = Palette.warn
    var done: Bool
    /// Share of the exercises attempted; drawn as a pie in place of the box.
    var progress: Double?
    /// What clicking the box does; nil when the line only opens something.
    var tick: Action?
    /// What clicking the title does.
    var open: Action?
}

extension Home {
    func tasks(_ block: DayBlock, on date: String) -> [BlockTask] {
        guard let subject = block.subjectId else {
            return [
                BlockTask(id: "review", kind: .session, title: "Go over the week", done: block.done, tick: .completeBlock)
            ]
        }
        var tasks = block.finished.map { unit in
            BlockTask(
                id: "done \(unit.label)", kind: .read, title: "\(unit.label)  \(unit.title)", done: true,
                tick: .command(["unit", "todo", subject, unit.label]), open: .subject(subject))
        }
        if block.kind == "tutor" {
            tasks.append(BlockTask(
                id: "tutor", kind: .session,
                title: block.reading.map { "Tutor session on \($0.label)" } ?? "Tutor session", done: block.done,
                tick: .completeBlock, open: .setup(subject)))
            return tasks
        }
        // A completed block that finished a section shows what was done, not what comes after.
        let settled = block.done && !block.finished.isEmpty
        if let unit = block.reading, !settled {
            tasks.append(BlockTask(
                id: "read \(unit.label)", kind: .read, title: "\(unit.label)  \(unit.title)", done: unit.read,
                tick: .command(["unit", "read", subject, unit.label] + (unit.read ? ["--undo"] : [])),
                open: .subject(subject)))
            if block.exercises > 0 {
                let left = block.exercisesLeft
                let late = block.exercisesDue.map { $0 < today } ?? false
                let due = block.exercisesDue.map { ", due \(Days.short($0))" } ?? ""
                tasks.append(BlockTask(
                    id: "exercises \(unit.label)", kind: .exercises, title: "\(unit.label) exercises",
                    note: left > 0 ? "\(left) left\(due)" : nil, noteTint: late ? Palette.bad : Palette.warn,
                    done: left == 0, progress: Double(block.exercises - left) / Double(block.exercises),
                    open: .subject(subject)))
            }
        }
        if let video = block.video, block.videoWatched || !settled {
            tasks.append(BlockTask(
                id: "video \(video.id)", kind: .video, title: video.title, done: block.videoWatched,
                tick: .command(["video", block.videoWatched ? "todo" : "done", String(video.id)]),
                open: .link(video.url)))
        }
        return tasks
    }

    func run(_ action: BlockTask.Action, block: DayBlock, on date: String) {
        switch action {
        case .command(let arguments): store.perform(arguments)
        case .completeBlock: toggle(block, on: date)
        case .subject(let id): store.tab = .subject(id)
        case .setup(let id): store.planSetup(subject: id)
        case .link(let url): openLink(url)
        }
    }

    /// The section a block can be moved on from: read, and not a tutor or review block.
    func finishable(_ block: DayBlock, on date: String) -> UnitRef? {
        guard date >= today, block.kind == "study", let unit = block.reading, unit.read else { return nil }
        return unit
    }
}

/// A small rounded square holding an icon in one colour.
struct IconTile: View {
    let symbol: String
    let tint: Color
    var size: CGFloat = 26

    var body: some View {
        Image(systemName: symbol)
            .font(.system(size: size * 0.5, weight: .medium))
            .foregroundStyle(tint.lifted)
            .frame(width: size, height: size)
            .background(RoundedRectangle(cornerRadius: size * 0.3, style: .continuous).fill(tint.opacity(0.22)))
            .accessibilityHidden(true)
    }
}

/// The box of a checklist line: empty, ticked, or a pie for exercises part done.
private struct TaskCheck: View {
    let task: BlockTask
    let size: CGFloat

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: size / 3, style: .continuous)
        ZStack {
            if let progress = task.progress, !task.done {
                Circle().fill(Glass.fill)
                Pie(share: progress).fill(Palette.exercise)
                Circle().strokeBorder(Color.primary.opacity(0.45), lineWidth: 1.5)
            } else if task.done {
                shape.fill(Palette.ok.backing)
                Image(systemName: "checkmark").font(.system(size: size * 0.5, weight: .bold)).foregroundStyle(.white)
            } else {
                shape.strokeBorder(Color.primary.opacity(0.45), lineWidth: 1.5)
            }
        }
        .frame(width: size, height: size)
        .contentShape(Rectangle())
    }
}

private struct Pie: Shape {
    var share: Double

    func path(in rect: CGRect) -> Path {
        var path = Path()
        let centre = CGPoint(x: rect.midX, y: rect.midY)
        path.move(to: centre)
        path.addArc(
            center: centre, radius: rect.width / 2, startAngle: .degrees(-90),
            endAngle: .degrees(-90 + 360 * min(max(share, 0), 1)), clockwise: false)
        path.closeSubpath()
        return path
    }
}

private struct TaskRow: View {
    let home: Home
    let date: String
    let block: DayBlock
    let task: BlockTask
    var wraps = false

    var body: some View {
        let scale = home.prefs.textSize.scale
        HStack(spacing: Space.s + 2) {
            Button {
                if let action = task.tick ?? task.open { home.run(action, block: block, on: date) }
            } label: {
                TaskCheck(task: task, size: 22 * scale)
            }
            .buttonStyle(PressStyle())
            .focusRing()
            .disabled(task.kind == .session && block.done && block.sessionId == nil)
            .help(boxHelp)
            .accessibilityLabel("\(task.title), \(task.done ? "done" : "not done")")
            Button {
                if let action = task.open ?? task.tick { home.run(action, block: block, on: date) }
            } label: {
                HStack(spacing: Space.s) {
                    IconTile(symbol: symbol, tint: tint, size: 24 * scale)
                    if let note = task.note {
                        // Side by side where there is room, the note underneath where there is not.
                        ViewThatFits(in: .horizontal) {
                            HStack(spacing: Space.s) {
                                title
                                noteText(note)
                            }
                            VStack(alignment: .leading, spacing: 0) {
                                title
                                noteText(note).font(.app(12))
                            }
                        }
                    } else {
                        title
                    }
                    Spacer(minLength: 0)
                }
                .font(.app(13.5))
                .multilineTextAlignment(.leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(PressStyle())
            .focusRing()
            .help(titleHelp)
        }
    }

    private var title: some View {
        Text(task.title)
            .strikethrough(task.done)
            .foregroundStyle(task.done ? Color.secondary : Color.primary)
            .lineLimit(wraps ? 2 : 1)
    }

    private func noteText(_ note: String) -> some View {
        Text(note).foregroundStyle(task.noteTint.lifted).lineLimit(1)
    }

    private var symbol: String {
        switch task.kind {
        case .read: "book.closed"
        case .exercises: "pencil"
        case .video: "play"
        case .session: block.kind == "tutor" ? "bubble.left.and.bubble.right" : "arrow.triangle.2.circlepath"
        }
    }

    private var tint: Color {
        switch task.kind {
        case .read, .session: home.tint(block.subjectId)
        case .exercises: Palette.exercise
        case .video: Palette.video
        }
    }

    private var boxHelp: String {
        switch task.kind {
        case .read: task.done ? "Not read after all" : "Tick once you have read it"
        case .exercises: "Open the subject to record how each exercise went"
        case .video: task.done ? "Not watched after all" : "Tick once you have watched it"
        case .session: task.done ? "Take back: removes the logged session" : "Marks the block complete"
        }
    }

    private var titleHelp: String {
        switch task.kind {
        case .read, .exercises: "Open \(block.title)"
        case .video: "Play the video"
        case .session: block.kind == "tutor" ? "Open the tutor thread" : boxHelp
        }
    }
}

/// The checklist of a block. Ticking a line records it in the store.
struct TaskList: View {
    let home: Home
    let date: String
    let block: DayBlock
    var wraps = false

    var body: some View {
        let tasks = home.tasks(block, on: date)
        if !tasks.isEmpty {
            VStack(alignment: .leading, spacing: Space.s) {
                ForEach(tasks) { task in
                    TaskRow(home: home, date: date, block: block, task: task, wraps: wraps)
                }
                if let unit = home.finishable(block, on: date), let subject = block.subjectId, !block.done {
                    Button {
                        home.store.perform(["unit", "done", subject, unit.label])
                    } label: {
                        Label("Next section", systemImage: "arrow.right")
                    }
                    .buttonStyle(GlassPillStyle(small: true))
                    .focusRing(.capsule)
                    .help("Finishes \(unit.label) and brings up the section after it, for when there is time left")
                }
            }
        }
    }
}
