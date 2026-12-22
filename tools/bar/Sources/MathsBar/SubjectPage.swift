import SwiftUI

struct SubjectPage: View, Equatable {
    let subject: SubjectProgress
    let detail: SubjectDetail?
    let today: String
    /// The subject's colour, by its position among the subjects.
    let tint: Color
    let store: Store

    @Local private var openChapters: Set<String>
    @Local private var openUnit: String?

    init(subject: SubjectProgress, detail: SubjectDetail?, today: String, tint: Color, store: Store) {
        self.subject = subject
        self.detail = detail
        self.today = today
        self.tint = tint
        self.store = store
        // Start with the chapter being read open.
        let current = detail?.units.first { $0.status != "done" }?.chapter
        _openChapters = Local(initialValue: [current ?? detail?.units.first?.chapter ?? ""])
    }

    static func == (old: SubjectPage, new: SubjectPage) -> Bool {
        old.subject == new.subject && old.detail == new.detail && old.today == new.today
    }

    private struct Chapter: Identifiable {
        var title: String
        var units: [UnitDetail]
        var id: String { title }
    }

    /// Units grouped under their chapter, in book order.
    private var chapters: [Chapter] {
        var chapters: [Chapter] = []
        for unit in detail?.units ?? [] {
            if let last = chapters.indices.last, chapters[last].title == unit.chapter {
                chapters[last].units.append(unit)
            } else {
                chapters.append(Chapter(title: unit.chapter, units: [unit]))
            }
        }
        return chapters
    }

    var body: some View {
        let _ = Diagnostics.log("render subject \(subject.id)")
        HStack(alignment: .top, spacing: Space.l) {
            ScrollView { sidebar }
                .scrollIndicators(.never)
                .frame(width: 292, alignment: .topLeading)
            sections.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
        .padding(Space.l)
    }

    // MARK: Left column

    private var sidebar: some View {
        VStack(alignment: .leading, spacing: Space.m) {
            VStack(alignment: .leading, spacing: Space.m) {
                HStack(alignment: .top, spacing: Space.m) {
                    RemoteImage(url: subject.coverUrl)
                        .frame(width: 72, height: 104)
                        .clipShape(RoundedRectangle(cornerRadius: 5, style: .continuous))
                    VStack(alignment: .leading, spacing: Space.xs) {
                        Text(subject.book)
                            .font(.app(13.5, .semibold))
                            .lineLimit(4)
                            .fixedSize(horizontal: false, vertical: true)
                        Chip(
                            symbol: subject.role == "main" ? "star.fill" : "leaf.fill",
                            text: subject.role == "main" ? "Main" : "Light", tint: tint)
                    }
                }
                VStack(alignment: .leading, spacing: Space.xs) {
                    ProgressBar(value: subject.unitsTotal > 0 ? Double(subject.unitsDone) / Double(subject.unitsTotal) : 0)
                        .tint(tint)
                    Text("\(subject.unitsDone) of \(subject.unitsTotal) sections")
                        .font(.app(11.5))
                        .foregroundStyle(.secondary)
                        .monospacedDigit()
                }
                Button {
                    store.planSetup(subject: subject.id)
                } label: {
                    Label("Set up", systemImage: Preferences.shared.setupLayout.symbol)
                }
                .buttonStyle(PillStyle(tint: tint))
                .focusRing(.capsule)
                .help("Set up \(subject.name): \(Preferences.shared.setupLayout.help)")
                if let course = store.courses.first(where: { $0.subjectId == subject.id }) {
                    Button {
                        store.showResources(course: course.id)
                    } label: {
                        Label("Books and lectures", systemImage: "books.vertical")
                    }
                    .buttonStyle(GlassPillStyle())
                    .focusRing(.capsule)
                    .help("Other books for this course, and the lecture series that go with it")
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .card()

            VStack(alignment: .leading, spacing: Space.s) {
                SectionLabel(symbol: "chart.bar.fill", title: "Progress", tint: tint)
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: Space.s), count: 3), spacing: Space.s) {
                    stat("Unaided", "\(subject.exercisesUnaided)", .green)
                    stat("With a hint", "\(subject.exercisesHint)", .orange)
                    stat("Unsolved", "\(subject.exercisesUnsolved)", .red)
                    stat("To attempt", "\(subject.exercisesOpen)", .primary)
                    stat("This week", hours(subject.minutesWeek), .primary)
                    stat("In total", hours(subject.minutesTotal), .primary)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .card()

            SkillList(subject: subject.id, skills: detail?.skills ?? [], tint: tint, store: store).equatable()
            VideoList(videos: detail?.videos ?? [], store: store).equatable()
        }
    }

    private func stat(_ label: String, _ value: String, _ color: Color) -> some View {
        VStack(alignment: .leading, spacing: 1) {
            Text(value)
                .font(.app(15, .semibold))
                .monospacedDigit()
                .foregroundStyle(color)
                .contentTransition(.numericText())
            Text(label).font(.app(10.5)).foregroundStyle(.secondary).lineLimit(1).minimumScaleFactor(0.8)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .animation(Motion.quick, value: value)
    }

    // MARK: Right column

    private var sections: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            HStack(alignment: .firstTextBaseline, spacing: Space.s) {
                SectionLabel(symbol: "list.bullet.rectangle.fill", title: "Sections", tint: tint)
                Spacer(minLength: Space.s)
                if subject.currentUnit == nil {
                    Text("Finished").font(.app(12)).foregroundStyle(.secondary)
                }
            }
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(chapters) { chapter in
                        chapterHeader(chapter)
                        if openChapters.contains(chapter.title) {
                            ForEach(chapter.units) { unit in
                                UnitRow(
                                    subject: subject.id, unit: unit, today: today,
                                    open: openUnit == unit.label, store: store
                                ) {
                                    withAnimation(Motion.quick) {
                                        openUnit = openUnit == unit.label ? nil : unit.label
                                    }
                                }
                                .equatable()
                            }
                        }
                    }
                }
                .padding(.horizontal, Space.s)
            }
            .padding(.horizontal, -Space.s)
        }
        .card()
    }

    private func chapterHeader(_ chapter: Chapter) -> some View {
        let open = openChapters.contains(chapter.title)
        let done = chapter.units.filter { $0.status == "done" }.count
        return Button {
            withAnimation(Motion.quick) {
                if open { openChapters.remove(chapter.title) } else { openChapters.insert(chapter.title) }
            }
        } label: {
            HStack(spacing: Space.s) {
                Image(systemName: "chevron.right")
                    .font(.app(9, .semibold))
                    .foregroundStyle(.secondary)
                    .rotationEffect(.degrees(open ? 90 : 0))
                    .frame(width: Space.m)
                Text(chapter.title.isEmpty ? "Sections" : chapter.title)
                    .font(.app(13.5, .semibold))
                    .lineLimit(1)
                Spacer()
                if done == chapter.units.count {
                    Image(systemName: "checkmark.circle.fill").font(.app(12)).foregroundStyle(.green)
                }
                Text("\(done)/\(chapter.units.count)")
                    .font(.app(11.5))
                    .foregroundStyle(.secondary)
                    .monospacedDigit()
            }
            .padding(.vertical, Space.s)
        }
        .buttonStyle(RowButtonStyle())
        .focusRing(.rounded(6), bleed: RowButtonStyle.bleed)
        .accessibilityLabel("\(chapter.title), \(done) of \(chapter.units.count) sections done")
    }
}

private struct UnitRow: View, Equatable {
    let subject: String
    let unit: UnitDetail
    let today: String
    let open: Bool
    let store: Store
    let toggle: () -> Void

    /// One section changing should not redraw the rest of its chapter.
    static func == (old: UnitRow, new: UnitRow) -> Bool {
        old.subject == new.subject && old.unit == new.unit && old.today == new.today && old.open == new.open
    }

    var body: some View {
        let _ = Diagnostics.log("render unit \(unit.label)")
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: Space.s) {
                statusButton
                Button(action: toggle) {
                    HStack(alignment: .firstTextBaseline, spacing: Space.s) {
                        Text(unit.label)
                            .font(.app(11))
                            .monospacedDigit()
                            .foregroundStyle(.secondary)
                            .frame(width: 28, alignment: .leading)
                        Text(unit.title)
                            .font(.app(13))
                            .strikethrough(false)
                            .foregroundStyle(unit.status == "done" ? .secondary : .primary)
                            .lineLimit(1)
                        Spacer(minLength: Space.s)
                        if let summary {
                            Text(summary).font(.app(11)).foregroundStyle(.secondary).monospacedDigit()
                        }
                    }
                    .padding(.vertical, Space.xs)
                }
                .buttonStyle(RowButtonStyle())
                .focusRing(.rounded(6), bleed: RowButtonStyle.bleed)
            }
            if open {
                ExerciseEditor(subject: subject, unit: unit, today: today, store: store)
                    .padding(.leading, 56)
                    .padding(.vertical, Space.s)
                    .transition(.opacity)
            }
        }
        .padding(.leading, Space.xl)
    }

    private var summary: String? {
        guard !unit.exercises.isEmpty else { return nil }
        let attempted = unit.exercises.filter { $0.status != "assigned" }.count
        let count = "\(attempted)/\(unit.exercises.count) exercises"
        // A finished section's deadline no longer matters, and its title needs the room.
        guard unit.status != "done", let due = unit.dueOn else { return count }
        return "\(count), due \(Days.short(due))"
    }

    /// Read, or with exercises tried, but not marked: it is under way all the same.
    private var underWay: Bool {
        unit.status == "doing" || unit.read || unit.exercises.contains { $0.status != "assigned" }
    }

    /// Cycles not started, in progress, done.
    private var statusButton: some View {
        let (icon, color, name, next, command): (String, Color, String, String, String) =
            if unit.status == "done" {
                ("checkmark.circle.fill", .green, "done", "not started", "todo")
            } else if underWay {
                ("circle.lefthalf.filled", Theme.accent, unit.read ? "read, with exercises left" : "in progress", "done", "done")
            } else {
                ("circle", .secondary, "not started", "in progress", "start")
            }
        return Button {
            store.perform(["unit", command, subject, unit.label])
        } label: {
            Image(systemName: icon)
                .font(.app(14))
                .foregroundStyle(color)
                .frame(width: Space.xl, height: Space.xl)
                .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focusRing()
        .help("Section \(unit.label) is \(name). Click to mark it \(next).")
        .accessibilityLabel("Section \(unit.label) is \(name). Mark it \(next)")
    }
}

/// Assigns exercises to a section, records how each went, and sets the homework deadline.
private struct ExerciseEditor: View {
    let subject: String
    let unit: UnitDetail
    let today: String
    let store: Store

    @Local private var labels = ""
    @Local private var difficulty = "medium"

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            if !unit.exercises.isEmpty {
                FlowLayout(spacing: Space.xs) {
                    ForEach(unit.exercises) { exercise in
                        ExerciseChip(exercise: exercise) { arguments in
                            store.perform(["exercise", arguments[0], subject, unit.label, exercise.label] + arguments.dropFirst())
                        }
                    }
                }
            }
            HStack(spacing: Space.s) {
                Text("Assign").font(.app(11)).foregroundStyle(.secondary)
                TextField("Exercise numbers, e.g. 1 4 7", text: $labels)
                    .accessibilityLabel("Exercises to assign to section \(unit.label)")
                    .textFieldStyle(.roundedBorder)
                    .frame(width: 184)
                    .onSubmit(assign)
                Picker("Difficulty", selection: $difficulty) {
                    Text("Routine").tag("routine")
                    Text("Medium").tag("medium")
                    Text("Hard").tag("hard")
                }
                .labelsHidden()
                .fixedSize()
                Button("Assign", action: assign)
                    .disabled(tokens.isEmpty)
                    .accessibilityLabel("Assign exercises to section \(unit.label)")
            }
            if !unit.exercises.isEmpty {
                HStack(spacing: Space.s) {
                    Text("Due").font(.app(11)).foregroundStyle(.secondary)
                    DueDateControl(dueOn: unit.dueOn, today: today, of: "the section \(unit.label) exercises") { date in
                        store.perform(["exercise", "due", subject, unit.label] + (date.map { [$0] } ?? []))
                    }
                }
            }
        }
    }

    private var tokens: [String] {
        labels.split(whereSeparator: { $0 == " " || $0 == "," }).map(String.init)
    }

    private func assign() {
        guard !tokens.isEmpty else { return }
        store.perform(["exercise", "add", subject, unit.label, "--difficulty", difficulty, "--"] + tokens)
        labels = ""
    }
}

private struct ExerciseChip: View {
    let exercise: ExerciseDetail
    /// Called with the `exercise` subcommand and any trailing arguments.
    let run: ([String]) -> Void

    var body: some View {
        let (symbol, color, name): (String?, Color, String) =
            switch exercise.status {
            case "unaided": ("checkmark", .green, "solved unaided")
            case "hint": ("lightbulb", .orange, "solved with a hint")
            case "unsolved": ("xmark", .red, "unsolved")
            default: (nil, .primary, "not attempted")
            }
        Menu {
            Button("Solved unaided") { run(["mark", "unaided"]) }
            Button("Solved with a hint") { run(["mark", "hint"]) }
            Button("Unsolved") { run(["mark", "unsolved"]) }
            Divider()
            Button("Remove exercise", role: .destructive) { run(["remove"]) }
        } label: {
            if let symbol {
                Label(exercise.label, systemImage: symbol)
            } else {
                Text(exercise.label)
            }
        }
        .menuStyle(.borderlessButton)
        .menuIndicator(.hidden)
        .fixedSize()
        .padding(.horizontal, Space.s)
        .padding(.vertical, Space.xs)
        .background(RoundedRectangle(cornerRadius: 4, style: .continuous).fill(color.opacity(symbol == nil ? 0.06 : 0.16)))
        .help("Exercise \(exercise.label), \(exercise.difficulty), \(name)")
        .accessibilityLabel("Exercise \(exercise.label), \(name)")
    }
}

private struct SkillList: View, Equatable {
    let subject: String
    let skills: [SkillLevel]
    let tint: Color
    let store: Store

    static func == (old: SkillList, new: SkillList) -> Bool {
        old.subject == new.subject && old.skills == new.skills
    }

    @Local private var name = ""

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            HStack(alignment: .firstTextBaseline) {
                SectionLabel(symbol: "bubble.left.and.bubble.right.fill", title: "Tutor skills", tint: tint)
                Spacer(minLength: Space.s)

            }
            ForEach(skills) { skill in
                HStack(spacing: Space.s) {
                    Text(skill.name).font(.app(12)).lineLimit(1)
                    Spacer(minLength: Space.s)
                    Stepper(
                        "\(skill.level) of 5",
                        value: Binding(
                            get: { skill.level },
                            set: { store.perform(["skill", "set", subject, skill.name, String($0)]) }
                        ),
                        in: 0...5
                    )
                    .font(.app(11))
                    .monospacedDigit()
                    .controlSize(.small)
                }
            }
            HStack(spacing: Space.s) {
                TextField("New skill", text: $name)
                    .accessibilityLabel("New skill name")
                    .textFieldStyle(.plain)
                    .font(.app(12.5))
                    .padding(.horizontal, Space.s + 2)
                    .frame(height: 26 * Preferences.shared.textSize.scale)
                    .background(Capsule().fill(Glass.fill))
                    .overlay(CapsuleLine().stroke(Glass.line, lineWidth: 1))
                    .onSubmit(add)
                Button("Add skill", action: add)
                    .buttonStyle(GlassPillStyle(small: true))
                    .focusRing(.capsule)
                    .disabled(name.trimmingCharacters(in: .whitespaces).isEmpty)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card()
    }

    private func add() {
        let skill = name.trimmingCharacters(in: .whitespaces)
        guard !skill.isEmpty else { return }
        store.perform(["skill", "set", subject, skill, "0"])
        name = ""
    }
}

private struct VideoList: View, Equatable {
    let videos: [VideoDetail]
    let store: Store

    static func == (old: VideoList, new: VideoList) -> Bool { old.videos == new.videos }

    var body: some View {
        let watched = videos.filter { $0.status == "done" }.count
        let _ = Diagnostics.log("render video list")
        VStack(alignment: .leading, spacing: Space.s) {
            HStack(alignment: .firstTextBaseline) {
                SectionLabel(symbol: "play.rectangle.fill", title: "Videos", tint: .red)
                Spacer(minLength: Space.s)
                Text("\(watched) of \(videos.count) watched").font(.app(11.5)).foregroundStyle(.secondary).monospacedDigit()
            }
            Group {
                VStack(alignment: .leading, spacing: Space.s) {
                    ForEach(videos) { video in
                        let done = video.status == "done"
                        HStack(spacing: Space.s) {
                            Button {
                                openLink(video.url)
                            } label: {
                                HStack(spacing: Space.s) {
                                    RemoteImage(url: video.thumbnailUrl)
                                        .frame(width: 64, height: 36)
                                        .clipShape(RoundedRectangle(cornerRadius: 4, style: .continuous))
                                    Text(video.title)
                                        .font(.app(12))
                                        .foregroundStyle(done ? .secondary : .primary)
                                        .lineLimit(2)
                                        .multilineTextAlignment(.leading)
                                    Spacer(minLength: 0)
                                }
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(PressStyle())
                            .focusRing()
                            .help("Open \(video.url)")
                            Button {
                                store.perform(["video", done ? "todo" : "done", String(video.id)])
                            } label: {
                                Image(systemName: done ? "checkmark.circle.fill" : "circle")
                                    .foregroundStyle(done ? Color.green : Color.secondary)
                            }
                            .buttonStyle(PressStyle())
                            .focusRing()
                            .help(done ? "Watched. Click to put it back in the queue." : "Mark watched")
                            .accessibilityLabel(done ? "Mark \(video.title) unwatched" : "Mark \(video.title) watched")
                        }
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card()
    }
}
