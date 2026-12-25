import SwiftUI

/// Tests on the left, homework on the right, each item a card with its date and what to do next.
struct DeadlinesPage: View, Equatable {
    let dashboard: Dashboard
    let store: Store

    static func == (old: DeadlinesPage, new: DeadlinesPage) -> Bool {
        old.dashboard == new.dashboard
    }

    private struct Undated: Identifiable {
        var subject: SubjectProgress
        var unit: UnitDetail
        var open: Int
        var id: String { "\(subject.id) \(unit.label)" }
    }

    /// Units with exercises still to attempt and no deadline.
    private var undated: [Undated] {
        dashboard.subjects.flatMap { subject -> [Undated] in
            let units = dashboard.detail?.subjects.first { $0.id == subject.id }?.units ?? []
            return units.compactMap { unit in
                let open = unit.exercises.filter { $0.status == "assigned" && $0.dueOn == nil }.count
                return open > 0 ? Undated(subject: subject, unit: unit, open: open) : nil
            }
        }
    }

    private func tint(_ subject: String?) -> Color {
        Tint.color(subject.flatMap { id in dashboard.subjects.firstIndex { $0.id == id } })
    }

    var body: some View {
        let _ = Diagnostics.log("render deadlines")
        HStack(alignment: .top, spacing: Space.l) {
            tests.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            homework.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
        .padding(Space.l)
    }

    private func heading(
        _ symbol: String, _ title: String, tint: Color, detail: String?, rules: Bool = false
    ) -> some View {
        HStack(alignment: .center) {
            SectionLabel(symbol: symbol, title: title, tint: tint)
            Spacer(minLength: Space.s)
            if let detail {
                Text(detail).font(.app(12)).foregroundStyle(.secondary).monospacedDigit()
            }
            if rules {
                Button {
                    SettingsWindow.show(store: store, tab: .tests)
                } label: {
                    Image(systemName: "wand.and.stars")
                        .font(.app(12, .medium))
                        .foregroundStyle(.secondary)
                        .frame(width: 26, height: 26)
                        .background(Circle().fill(Glass.fill))
                        .overlay(Circle().strokeBorder(Glass.line))
                }
                .buttonStyle(PressStyle())
                .focusRing(.circle)
                .help(ruleText(dashboard.rules))
                .accessibilityLabel("Test rules")
            }
        }
    }

    // MARK: Tests

    private var tests: some View {
        let open = dashboard.tests.filter { $0.state == "open" || $0.state == "overdue" }.count
        return VStack(alignment: .leading, spacing: Space.m) {
            heading(
                "doc.text.fill", "Tests", tint: .orange,
                detail: open > 0 ? "\(open) to take now" : "\(dashboard.tests.count) upcoming", rules: true)
            ScrollView {
                VStack(alignment: .leading, spacing: Space.s) {
                    ForEach(dashboard.tests) { test in
                        TestCard(test: test, tint: tint(test.subjectId), today: dashboard.date, store: store)
                    }
                    AddTestRow(subjects: dashboard.subjects, store: store)
                    results
                }
            }
            .scrollIndicators(.never)
        }
    }

    private func ruleText(_ rules: Rules) -> String {
        guard rules.autoTests else { return "Test rules: off. Tests are added by hand." }
        var text = "Test rules: a chapter test comes \(rules.testGap) day\(rules.testGap == 1 ? "" : "s") after you finish a chapter"
        if rules.reviewEvery > 0 {
            text += rules.reviewEvery == 1
                ? ", then a review test."
                : ", and a review test after every \(rules.reviewEvery) chapters."
        } else {
            text += "."
        }
        return text
    }

    @ViewBuilder private var results: some View {
        let past = dashboard.detail?.pastTests ?? []
        if !past.isEmpty {
            VStack(alignment: .leading, spacing: Space.s) {
                SectionLabel(symbol: "rosette", title: "Results", tint: .green)
                ForEach(past) { test in
                    HStack(alignment: .firstTextBaseline, spacing: Space.s) {
                        Image(systemName: test.status == "passed" ? "checkmark.circle.fill" : "xmark.circle.fill")
                            .foregroundStyle(test.status == "passed" ? Color.green.lifted : Color.red.lifted)
                        Text(test.title).lineLimit(1)
                        Spacer(minLength: Space.s)
                        Text(result(test)).foregroundStyle(.secondary).monospacedDigit()
                    }
                    .font(.app(12.5))
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .card()
        }
    }

    private func result(_ test: PastTest) -> String {
        var parts: [String] = []
        if let score = test.score, !score.isEmpty { parts.append(score) }
        if let day = test.takenOn { parts.append(Days.short(day)) }
        return parts.isEmpty ? (test.status == "passed" ? "Passed" : "Failed") : parts.joined(separator: ", ")
    }

    // MARK: Homework

    private var homework: some View {
        let undated = undated
        return VStack(alignment: .leading, spacing: Space.m) {
            heading(
                "pencil.circle.fill", "Homework", tint: .blue,
                detail: dashboard.homework.isEmpty ? nil : "\(dashboard.homework.count) with a date")
            ScrollView {
                VStack(alignment: .leading, spacing: Space.s) {
                    if dashboard.homework.isEmpty, undated.isEmpty {
                        EmptyNote("Nothing assigned")
                            .card()
                    }
                    ForEach(dashboard.homework) { item in
                        HomeworkCard(
                            subjectId: item.subjectId, tint: tint(item.subjectId),
                            title: "\(item.unitLabel)  \(item.unitTitle)", subject: item.subjectName,
                            count: "\(item.open) of \(item.total) left", daysLeft: item.daysLeft,
                            dueOn: item.dueOn, unit: item.unitLabel, today: dashboard.date, store: store)
                    }
                    ForEach(undated) { item in
                        HomeworkCard(
                            subjectId: item.subject.id, tint: tint(item.subject.id),
                            title: "\(item.unit.label)  \(item.unit.title)", subject: item.subject.name,
                            count: "\(item.open) left", daysLeft: nil,
                            dueOn: nil, unit: item.unit.label, today: dashboard.date, store: store)
                    }
                }
            }
            .scrollIndicators(.never)
        }
    }
}

/// A dot in the subject's colour with its name.
private struct SubjectTag: View {
    let name: String
    let tint: Color

    var body: some View {
        HStack(spacing: Space.xs) {
            Circle().fill(tint).frame(width: 7, height: 7)
            Text(name).font(.app(11.5)).foregroundStyle(.secondary).lineLimit(1)
        }
    }
}

private struct TestCard: View {
    let test: TestItem
    let tint: Color
    let today: String
    let store: Store

    @Local private var recording = false
    @Local private var score = ""

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            HStack(alignment: .top, spacing: Space.s) {
                Image(systemName: symbol)
                    .font(.app(13, .semibold))
                    .foregroundStyle(.white)
                    .frame(width: 28, height: 28)
                    .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(tint.backing.gradient))
                VStack(alignment: .leading, spacing: Space.xs) {
                    Text(test.title)
                        .font(.app(13.5, .medium))
                        .lineLimit(2)
                        .fixedSize(horizontal: false, vertical: true)
                    HStack(spacing: Space.s) {
                        SubjectTag(name: test.subjectName ?? "All subjects", tint: tint)
                        if test.auto {
                            Chip(symbol: "wand.and.stars", text: "By rule")
                                .help("Scheduled by the test rules when you finished the chapter")
                        }
                    }
                }
                Spacer(minLength: 0)
            }
            HStack(spacing: Space.s) {
                stateChip
                Spacer(minLength: Space.xs)
                DueDateControl(dueOn: test.dueOn, today: today, of: test.title) { date in
                    store.perform(["test", "due", String(test.id)] + (date.map { [$0] } ?? []))
                }
                Button("Result") {
                    withAnimation(Motion.quick) { recording.toggle() }
                }
                .buttonStyle(PillStyle(tint: recording ? .secondary : Theme.accent))
                .focusRing(.capsule)
                .help("Record how this test went")
                .accessibilityLabel("Record the result of \(test.title)")
            }
            if recording {
                HStack(spacing: Space.s) {
                    Text("Score").font(.app(12)).foregroundStyle(.secondary)
                    TextField("e.g. 4/5", text: $score)
                        .accessibilityLabel("Score for \(test.title)")
                        .textFieldStyle(.roundedBorder)
                        .frame(width: 88)
                    Spacer(minLength: 0)
                    Button("Passed") { record("passed") }.buttonStyle(PillStyle(tint: .green)).focusRing(.capsule)
                    Button("Failed") { record("failed") }.buttonStyle(PillStyle(tint: .red)).focusRing(.capsule)
                }
                .transition(.opacity)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card(tint: test.state == "overdue" ? .red : test.state == "open" ? .green : nil)
    }

    private var symbol: String {
        switch test.kind {
        case "review": "arrow.triangle.2.circlepath"
        case "diagnostic": "stethoscope"
        case "final": "graduationcap.fill"
        default: "doc.text.fill"
        }
    }

    @ViewBuilder private var stateChip: some View {
        switch test.state {
        case "open":
            Chip(
                symbol: "play.circle.fill",
                text: test.openUntil.flatMap { $0 == today ? nil : "Take it by \(Days.short($0))" } ?? "Take it today",
                tint: .green)
        case "overdue":
            Chip(symbol: "exclamationmark.circle.fill", text: test.daysLeft.map(Days.relative) ?? "Overdue", tint: .red)
        case "scheduled":
            Chip(symbol: "calendar", text: test.daysLeft.map(Days.relative) ?? "Scheduled", tint: dueColor(test.daysLeft))
        default:
            EmptyView()
        }
    }

    private func record(_ outcome: String) {
        let trimmed = score.trimmingCharacters(in: .whitespaces)
        store.perform(["test", "result", String(test.id), outcome] + (trimmed.isEmpty ? [] : ["--score", trimmed]))
    }
}

private struct AddTestRow: View {
    let subjects: [SubjectProgress]
    let store: Store

    @Local private var title = ""
    /// A subject id, or empty for a test across subjects.
    @Local private var subject = ""

    var body: some View {
        HStack(spacing: Space.s) {
            TextField("New test", text: $title)
                .accessibilityLabel("New test title")
                .textFieldStyle(.plain)
                .font(.app(13))
                .padding(.horizontal, Space.m)
                .frame(height: 30 * Preferences.shared.textSize.scale)
                .background(Capsule().fill(Glass.fill))
                .overlay(CapsuleLine().stroke(Glass.line, lineWidth: 1))
                .onSubmit(add)
            Picker("Subject", selection: $subject) {
                Text("All subjects").tag("")
                ForEach(subjects) { Text($0.name).tag($0.id) }
            }
            .labelsHidden()
            .fixedSize()
            Button("Add", action: add)
                .buttonStyle(PillStyle())
                .focusRing(.capsule)
                .disabled(title.trimmingCharacters(in: .whitespaces).isEmpty)
                .accessibilityLabel("Add test")
        }
        .card(padding: Space.s + 2)
    }

    private func add() {
        let name = title.trimmingCharacters(in: .whitespaces)
        guard !name.isEmpty else { return }
        store.perform(["test", "add"] + (subject.isEmpty ? [] : ["--subject", subject]) + ["--", name])
        title = ""
    }
}

private struct HomeworkCard: View {
    let subjectId: String
    let tint: Color
    let title: String
    let subject: String
    let count: String
    let daysLeft: Int?
    let dueOn: String?
    let unit: String
    let today: String
    let store: Store

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            Button {
                store.tab = .subject(subjectId)
            } label: {
                VStack(alignment: .leading, spacing: Space.xs) {
                    Text(title).font(.app(13.5, .medium)).lineLimit(1)
                    HStack(spacing: Space.s) {
                        SubjectTag(name: subject, tint: tint)
                        Text(count).font(.app(11.5)).foregroundStyle(.secondary).monospacedDigit()
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(PressStyle())
            .focusRing()
            .help("Open \(subject)")
            HStack(spacing: Space.s) {
                if let daysLeft {
                    Chip(
                        symbol: daysLeft < 0 ? "exclamationmark.circle.fill" : "calendar",
                        text: "Due \(Days.relative(daysLeft))", tint: dueColor(daysLeft))
                } else {
                    Chip(symbol: "calendar.badge.plus", text: "No date yet", tint: .blue)
                }
                Spacer(minLength: Space.xs)
                DueDateControl(dueOn: dueOn, today: today, of: "the \(subject) section \(unit) exercises") { date in
                    store.perform(["exercise", "due", subjectId, unit] + (date.map { [$0] } ?? []))
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card(tint: (daysLeft ?? 0) < 0 ? .red : nil)
    }
}
