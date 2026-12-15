import SwiftUI

/// A month of study days on the left, the picked day in full on the right.
struct CalendarPage: View, Equatable {
    let calendar: MonthCalendar?
    let selectedDay: String?
    let dashboard: Dashboard
    /// The weekly plan, which the day menu offers when a free day becomes a study day.
    let weekPlan: [ScheduleSlot]
    let store: Store
    let prefs: Preferences

    static func == (old: CalendarPage, new: CalendarPage) -> Bool {
        old.calendar == new.calendar && old.selectedDay == new.selectedDay
            && old.dashboard == new.dashboard && old.weekPlan == new.weekPlan
    }

    private static let weekdays = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
    private let columns = Array(repeating: GridItem(.flexible(), spacing: Space.xs), count: 7)

    var body: some View {
        let _ = Diagnostics.log("render calendar")
        if let calendar, let selected = selection(in: calendar) {
            let home = Home(dashboard: dashboard, month: calendar, picked: selected.date, store: store, prefs: prefs)
            HStack(alignment: .top, spacing: Space.l) {
                month(calendar, selected: selected, home: home)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                ScrollView {
                    DayDetail(home: home, day: selected)
                        .id(selected.date)
                }
                .scrollIndicators(.never)
                .frame(width: 292, alignment: .topLeading)
            }
            .padding(Space.l)
        } else {
            Text("Reading the calendar")
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private func month(_ calendar: MonthCalendar, selected: CalendarDay, home: Home) -> some View {
        VStack(alignment: .leading, spacing: Space.s) {
            HStack(spacing: Space.s) {
                SectionLabel(symbol: "calendar", title: calendar.title, tint: .blue)
                Spacer()
                step("chevron.left", "Previous month") { store.shiftMonth(by: -1) }
                Button("Today") { store.showCurrentMonth() }
                    .buttonStyle(PillStyle())
                    .focusRing(.capsule)
                step("chevron.right", "Next month") { store.shiftMonth(by: 1) }
            }
            HStack(spacing: Space.xs) {
                ForEach(Self.weekdays, id: \.self) { day in
                    Text(day)
                        .font(.app(11.5, .medium))
                        .foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity)
                }
            }
            LazyVGrid(columns: columns, spacing: Space.xs) {
                ForEach(calendar.days) { day in
                    DayCell(home: home, day: day, selected: day.date == selected.date) {
                        store.selectedDay = day.date
                    }
                }
            }
        }
        .card()
    }

    private func step(_ symbol: String, _ label: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.app(12, .semibold))
                .frame(width: 30 * prefs.textSize.scale, height: 30 * prefs.textSize.scale)
                .background(Circle().fill(Color.primary.opacity(0.09)))
        }
        .buttonStyle(PressStyle())
        .focusRing(.circle)
        .help(label)
        .accessibilityLabel(label)
    }

    /// The picked day, else today, else the first of the month.
    private func selection(in calendar: MonthCalendar) -> CalendarDay? {
        calendar.days.first { $0.date == selectedDay }
            ?? calendar.days.first { $0.today }
            ?? calendar.days.first { $0.inMonth }
    }
}

private struct DayCell: View {
    let home: Home
    let day: CalendarDay
    let selected: Bool
    let select: () -> Void

    @Local private var hovering = false

    var body: some View {
        let plan = home.plan(day.date)
        let shape = RoundedRectangle(cornerRadius: Radius.control, style: .continuous)
        Button(action: select) {
            VStack(alignment: .leading, spacing: 3) {
                HStack(alignment: .center, spacing: 3) {
                    Text("\(day.day)")
                        .font(.app(12.5, day.today ? .bold : .regular))
                        .monospacedDigit()
                        .foregroundStyle(day.today ? Color.accentColor : day.inMonth ? Color.primary : Color.secondary.opacity(0.6))
                    if plan.skipped {
                        Image(systemName: "forward.end.fill").font(.system(size: 8)).foregroundStyle(.secondary)
                    } else if plan.extra, day.minutes == 0 {
                        Image(systemName: "plus.circle.fill").font(.system(size: 9)).foregroundStyle(.teal)
                    }
                    Spacer(minLength: 0)
                    if day.minutes > 0 {
                        // `3h45`: the cell is too narrow for the usual `3h 45m`.
                        Text(day.minutes < 60 ? "\(day.minutes)m" : String(format: "%dh%02d", day.minutes / 60, day.minutes % 60))
                            .font(.app(10))
                            .monospacedDigit()
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                            .fixedSize()
                    }
                }
                BlockDots(home: home, plan: plan, size: 6)
                ForEach(deadlines, id: \.self) { line in
                    Text(line)
                        .font(.app(10, .medium))
                        .foregroundStyle(.orange)
                        .lineLimit(1)
                        .minimumScaleFactor(0.8)
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 6)
            .padding(.vertical, 5)
            .frame(maxWidth: .infinity, minHeight: 64, maxHeight: 64, alignment: .topLeading)
            .background(shape.fill(selected ? Color.accentColor.opacity(0.22) : Color.primary.opacity(hovering ? 0.09 : day.inMonth ? 0.05 : 0.02)))
            .overlay(shape.strokeBorder(selected ? Color.accentColor : .clear, lineWidth: 1.5))
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focusRing(.rounded(Radius.control))
        .onHover { hovering = $0 }
        .accessibilityLabel(label(plan))
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    /// `2 tests`, `homework`: counts, since titles do not fit a cell.
    private var deadlines: [String] {
        var lines: [String] = []
        if !day.tests.isEmpty { lines.append("\(day.tests.count) test\(day.tests.count == 1 ? "" : "s")") }
        if day.homework.contains(where: { !$0.finished }) { lines.append("homework") }
        return lines
    }

    private func label(_ plan: DayPlan) -> String {
        var parts = [Days.long(day.date), plan.label]
        if day.minutes > 0 { parts.append("\(hours(day.minutes)) studied") }
        parts += day.tests.map { "\($0.title) due" } + day.homework.filter { !$0.finished }.map { "\($0.unitLabel) exercises due" }
        return parts.joined(separator: ", ")
    }
}

/// The picked day: its blocks, what is due, what was logged, and a form to log more.
private struct DayDetail: View {
    let home: Home
    let day: CalendarDay

    /// A subject id, or empty for a review session.
    @Local private var subject: String
    @Local private var minutes: Int
    @Local private var block = 0

    init(home: Home, day: CalendarDay) {
        self.home = home
        self.day = day
        let open = day.planned.first { planned in !day.sessions.contains { $0.block == planned.block } }
        _subject = Local(initialValue: open?.subjectId ?? home.dashboard.subjects.first?.id ?? "")
        _block = Local(initialValue: open?.block ?? 0)
        _minutes = Local(initialValue: home.prefs.blockMinutes)
    }

    private var future: Bool { day.date > home.today }

    var body: some View {
        let plan = home.plan(day.date)
        VStack(alignment: .leading, spacing: Space.m) {
            DayHeader(home: home, date: day.date, compact: true, stacked: true, showsBack: false, dated: true)

            if !plan.blocks.isEmpty {
                VStack(alignment: .leading, spacing: Space.s) {
                    SectionLabel(symbol: "square.stack.fill", title: "Blocks")
                    ForEach(plan.blocks) { block in
                        BlockRow(home: home, date: day.date, block: block)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .card()
            }

            if !day.tests.isEmpty || !day.homework.isEmpty { due }
            if !day.sessions.isEmpty { logged }
            if !future { form }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
    }

    private var due: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            SectionLabel(symbol: "flag.fill", title: "Due this day", tint: .orange)
            ForEach(day.tests) { test in
                Button {
                    home.store.tab = .deadlines
                } label: {
                    Label(test.title, systemImage: "doc.text.fill")
                        .font(.app(13))
                        .lineLimit(2)
                        .multilineTextAlignment(.leading)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .buttonStyle(RowButtonStyle())
                .focusRing(.rounded(6), bleed: RowButtonStyle.bleed)
            }
            ForEach(day.homework) { item in
                Button {
                    home.store.tab = .subject(item.subjectId)
                } label: {
                    Label(item.summary, systemImage: item.finished ? "checkmark" : "pencil")
                        .font(.app(13))
                        .foregroundStyle(item.finished ? .secondary : .primary)
                        .lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .buttonStyle(RowButtonStyle())
                .focusRing(.rounded(6), bleed: RowButtonStyle.bleed)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card(tint: .orange)
    }

    private var logged: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            HStack {
                SectionLabel(symbol: "clock.fill", title: "Logged", tint: .green)
                Spacer()
                Text(hours(day.minutes)).font(.app(12.5, .medium)).monospacedDigit().foregroundStyle(.secondary)
            }
            ForEach(day.sessions) { session in
                HStack(spacing: Space.s) {
                    Circle().fill(home.tint(session.subjectId)).frame(width: 8, height: 8)
                    Text(session.subjectName ?? "Review").font(.app(13)).lineLimit(1)
                    if session.kind == "tutor" {
                        Text("tutor").font(.app(11)).foregroundStyle(.secondary)
                    }
                    Spacer(minLength: Space.s)
                    Text("\(session.minutes) min").font(.app(12)).foregroundStyle(.secondary).monospacedDigit()
                    Button {
                        home.store.perform(["unlog", String(session.id)])
                    } label: {
                        Image(systemName: "xmark.circle.fill").font(.app(14)).foregroundStyle(.tertiary)
                    }
                    .buttonStyle(PressStyle())
                    .focusRing()
                    .help("Remove this session")
                    .accessibilityLabel("Remove \(session.minutes) minute session")
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card()
    }

    private var form: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            SectionLabel(symbol: "plus.circle.fill", title: "Log a session", tint: .blue)
            Picker("Subject", selection: $subject) {
                ForEach(home.dashboard.subjects) { Text($0.name).tag($0.id) }
                Text("Review").tag("")
            }
            .labelsHidden()
            HStack(spacing: Space.s) {
                Picker("Block", selection: $block) {
                    Text("No block").tag(0)
                    ForEach(1...max(3, day.planned.map(\.block).max() ?? 0), id: \.self) { Text("Block \($0)").tag($0) }
                }
                .labelsHidden()
                .fixedSize()
                MinutesField(minutes: $minutes, label: "Minutes for the session on \(Days.short(day.date))")
                Spacer(minLength: 0)
                Button("Log") {
                    home.store.log(
                        subject: subject.isEmpty ? nil : subject, minutes: minutes,
                        block: block == 0 ? nil : block, day: day.date)
                }
                .buttonStyle(PillStyle(tint: .blue))
                .focusRing(.capsule)
                .disabled(minutes <= 0)
                .help("Log this session on \(Days.short(day.date))")
                .accessibilityLabel("Log session on \(Days.short(day.date))")
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card()
    }
}
