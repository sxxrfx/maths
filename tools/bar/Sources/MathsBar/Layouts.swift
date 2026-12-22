import SwiftUI

/// The home screen, drawn in the layout chosen in Settings.
struct HomeView: View {
    let home: Home
    let layout: HomeLayout

    var body: some View {
        let _ = Diagnostics.log("render home \(layout.rawValue)")
        Group {
            switch layout {
            case .timeline: TimelineLayout(home: home)
            case .planner: PlannerLayout(home: home)
            case .feed: FeedLayout(home: home)
            case .gallery: GalleryLayout(home: home)
            case .nowNext: NowNextLayout(home: home)
            case .weekBoard: WeekBoardLayout(home: home)
            case .dayList: DayListLayout(home: home)
            case .focus: FocusLayout(home: home)
            case .month: MonthLayout(home: home)
            case .dashboard: DashboardLayout(home: home)
            }
        }
        .padding(Space.l)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

/// A scrolling column that takes the space left over.
private struct Column<Content: View>: View {
    var spacing: CGFloat = Space.m
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: spacing) { content }
                .frame(maxWidth: .infinity, alignment: .topLeading)
        }
        .scrollIndicators(.never)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

/// The narrow column of reminders and totals beside a day.
private struct Rail: View {
    let home: Home
    var width: CGFloat = 250
    var notices = 2
    var bars = true

    var body: some View {
        Column {
            NoticeStack(home: home, limit: notices)
            WeekCard(home: home, bars: bars)
        }
        .frame(width: width)
    }
}

// MARK: Timeline

private struct TimelineLayout: View {
    let home: Home

    var body: some View {
        let plan = home.plan(home.picked)
        HStack(alignment: .top, spacing: Space.l) {
            Column {
                DayHeader(home: home, date: home.picked)
                ForEach(plan.blocks) { block in
                    HStack(alignment: .top, spacing: Space.s) {
                        Text(home.prefs.clock(block: block.number))
                            .font(.app(12, .medium))
                            .monospacedDigit()
                            .foregroundStyle(.secondary)
                            .frame(width: 42 * home.prefs.textSize.scale, alignment: .trailing)
                            .padding(.top, Space.m + 4)
                        rail(block, last: block.id == plan.blocks.last?.id)
                        BlockCard(home: home, date: home.picked, block: block)
                    }
                }
            }
            Rail(home: home)
        }
    }

    private func rail(_ block: DayBlock, last: Bool) -> some View {
        let tint = home.tint(block.subjectId)
        return VStack(spacing: 0) {
            Circle()
                .fill(block.done ? tint : Color.clear)
                .overlay(Circle().strokeBorder(tint, lineWidth: 2))
                .frame(width: 12, height: 12)
                .padding(.top, Space.m + 6)
            Rectangle().fill(Color.primary.opacity(last ? 0 : 0.15)).frame(width: 2).padding(.top, Space.xs)
        }
        .frame(width: 12)
        .accessibilityHidden(true)
    }
}

// MARK: Planner

private struct PlannerLayout: View {
    let home: Home

    var body: some View {
        VStack(spacing: Space.l) {
            WeekStrip(home: home)
            HStack(alignment: .top, spacing: Space.l) {
                Column { DayPanel(home: home, date: home.picked, compactHeader: true) }
                Rail(home: home, width: 280)
            }
        }
    }
}

// MARK: Feed

private struct FeedLayout: View {
    let home: Home
    @Local private var filter = Filter.all

    private enum Filter: String, CaseIterable, Identifiable {
        case all = "All"
        case todo = "To do"
        case done = "Completed"
        case reminders = "Reminders"

        var id: String { rawValue }
    }

    var body: some View {
        let plan = home.plan(home.today)
        let notices = home.notices
        let left = plan.blocks.filter { !$0.done }
        let done = plan.blocks.filter(\.done)
        HStack(alignment: .top, spacing: Space.l) {
            VStack(alignment: .leading, spacing: Space.m) {
                DayHeader(home: home, date: home.today, compact: true)
                HStack(spacing: Space.xs) {
                    tab(.all, count: plan.blocks.count + notices.count)
                    tab(.todo, count: left.count)
                    tab(.done, count: done.count)
                    tab(.reminders, count: notices.count)
                }
                Column {
                    if filter == .all || filter == .reminders {
                        ForEach(home.dashboard.missed.reversed()) { MissedCard(home: home, day: $0) }
                    }
                    if filter == .all, let first = left.first { card(first) }
                    if filter == .all || filter == .reminders {
                        ForEach(notices) { NoticeCard(notice: $0, store: home.store) }
                    }
                    if filter == .all || filter == .todo {
                        ForEach(filter == .all ? Array(left.dropFirst()) : left) { card($0) }
                    }
                    if filter == .all || filter == .done {
                        ForEach(done) { card($0) }
                    }
                    if isEmpty(plan: plan, left: left, done: done, notices: notices) {
                        EmptyNote(emptyText(plan))
                    }
                }
            }
            Column {
                WeekCard(home: home)
                ForEach(home.dashboard.subjects) { BookRow(home: home, subject: $0) }
            }
            .frame(width: 250)
        }
    }

    private func card(_ block: DayBlock) -> some View {
        BlockCard(home: home, date: home.today, block: block)
    }

    private func isEmpty(plan: DayPlan, left: [DayBlock], done: [DayBlock], notices: [Notice]) -> Bool {
        switch filter {
        case .all: plan.blocks.isEmpty && notices.isEmpty
        case .todo: left.isEmpty
        case .done: done.isEmpty
        case .reminders: notices.isEmpty
        }
    }

    private func emptyText(_ plan: DayPlan) -> String {
        switch filter {
        case .all, .todo:
            if plan.blocks.isEmpty {
                return home.nextStudyDay.map { "Rest day. The next study day is \(Days.weekday($0))." } ?? "Nothing is planned today."
            }
            return "Nothing is left for today."
        case .done: return "Nothing is completed yet today. Mark a block complete when you finish it."
        case .reminders: return "Nothing needs you right now."
        }
    }

    private func tab(_ value: Filter, count: Int) -> some View {
        let selected = filter == value
        return Button {
            filter = value
        } label: {
            HStack(spacing: Space.xs) {
                Text(value.rawValue)
                Text("\(count)").monospacedDigit().opacity(0.6)
            }
            .font(.app(12.5, .medium))
            .frame(maxWidth: .infinity)
            .padding(.vertical, 6)
            .foregroundStyle(Color.primary)
            .background(Capsule().fill(selected ? Color.accentColor.opacity(0.28) : Glass.card))
            .overlay(CapsuleLine().stroke(selected ? Color.accentColor.opacity(0.7) : Glass.line, lineWidth: 1))
            .contentShape(Capsule())
        }
        .buttonStyle(PressStyle())
        .focusRing(.capsule)
        .accessibilityLabel("\(value.rawValue), \(count)")
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

// MARK: Gallery

private struct GalleryLayout: View {
    let home: Home

    var body: some View {
        let plan = home.plan(home.today)
        Column(spacing: Space.l) {
            DayHeader(home: home, date: home.today, compact: true)
            if !plan.blocks.isEmpty {
                HStack(alignment: .top, spacing: Space.m) {
                    ForEach(plan.blocks) { block in
                        BlockCard(home: home, date: home.today, block: block, media: true, brief: true)
                    }
                }
            }
            SectionLabel(symbol: "play.rectangle", title: "Watch next", tint: Palette.video)
            if home.dashboard.videos.isEmpty {
                EmptyNote("Every queued video is watched.")
            } else {
                HStack(alignment: .top, spacing: Space.m) {
                    ForEach(home.dashboard.videos.prefix(4)) { VideoCard(home: home, video: $0) }
                }
            }
            SectionLabel(symbol: "books.vertical", title: "Books", tint: Palette.info)
            HStack(alignment: .top, spacing: Space.m) {
                ForEach(home.dashboard.subjects) { BookRow(home: home, subject: $0) }
            }
        }
    }
}

// MARK: Now and next

private struct NowNextLayout: View {
    let home: Home

    var body: some View {
        let plan = home.plan(home.today)
        let now = plan.blocks.first { !$0.done }
        let later = plan.blocks.filter { !$0.done && $0.id != now?.id }
        let done = plan.blocks.filter(\.done)
        HStack(alignment: .top, spacing: Space.l) {
            Column {
                DayHeader(home: home, date: home.today, compact: true, stacked: true)
                if let now {
                    BlockCard(home: home, date: home.today, block: now, media: true, brief: true)
                }
            }
            Column {
                SectionLabel(symbol: "arrow.right.circle", title: later.isEmpty ? "Next" : "Later today")
                if !later.isEmpty { rows(later, date: home.today) }
                if let next = home.nextStudyDay {
                    Text(Days.long(next)).font(.app(12.5, .medium)).foregroundStyle(.secondary).padding(.top, Space.xs)
                    rows(home.plan(next).blocks, date: next)
                }
                if later.isEmpty, home.nextStudyDay == nil { EmptyNote("Nothing else is planned.") }
                NoticeStack(home: home, limit: 2)
            }
            Column {
                SectionLabel(symbol: "checkmark.circle", title: "Completed", tint: Palette.ok)
                if !done.isEmpty { rows(done, date: home.today) }
                WeekCard(home: home, bars: false)
            }
        }
    }

    private func rows(_ blocks: [DayBlock], date: String) -> some View {
        ForEach(blocks) { BlockCard(home: home, date: date, block: $0, brief: true) }
    }
}

// MARK: Week board

private struct WeekBoardLayout: View {
    let home: Home

    var body: some View {
        VStack(spacing: Space.l) {
            HStack(alignment: .top, spacing: Space.s) {
                WeekArrow(home: home, direction: -1)
                ForEach(home.shownWeek, id: \.self) { column($0) }
                WeekArrow(home: home, direction: 1)
            }
            .fixedSize(horizontal: false, vertical: true)
            Column {
                DayPanel(home: home, date: home.picked, columns: 3, brief: true, compactHeader: true)
            }
        }
    }

    /// The longest day of the week, so every column is the same height.
    private var mostBlocks: Int {
        home.shownWeek.map { home.plan($0).blocks.count }.max() ?? 0
    }

    private func column(_ date: String) -> some View {
        let plan = home.plan(date)
        let picked = date == home.picked
        let shape = RoundedRectangle(cornerRadius: Radius.card, style: .continuous)
        return VStack(spacing: Space.xs) {
            Button {
                home.pick(date)
            } label: {
                VStack(spacing: 2) {
                    Text(date == home.today ? "Today" : Days.weekdayShort(date))
                        .font(.app(12, date == home.today ? .bold : .regular))
                        .foregroundStyle(date == home.today ? Color.primary : Color.secondary)
                    Text(Days.dayNumber(date)).font(.app(18, .bold)).monospacedDigit()
                    StateLine(plan: plan, text: plan.brief, size: 11)
                        .frame(height: 14 * home.prefs.textSize.scale)
                }
                .frame(maxWidth: .infinity)
                .contentShape(Rectangle())
            }
            .buttonStyle(PressStyle())
            .focusRing()
            .accessibilityLabel("\(Days.long(date)), \(plan.label)")
            .accessibilityAddTraits(picked ? .isSelected : [])
            ForEach(plan.blocks) { pill($0, date: date) }
            Spacer(minLength: 0)
        }
        .padding(Space.s)
        .frame(maxWidth: .infinity)
        .frame(height: CGFloat(78 + 33 * max(mostBlocks, 1)) * home.prefs.textSize.scale)
        .background(shape.fill(picked ? Color.accentColor.opacity(0.16) : Glass.card))
        .overlay(shape.strokeBorder(picked ? Color.accentColor.opacity(0.75) : Glass.line, lineWidth: picked ? 1.5 : 1))
    }

    /// Ticks the block off right on the board.
    private func pill(_ block: DayBlock, date: String) -> some View {
        let tint = home.tint(block.subjectId)
        return Button {
            home.toggle(block, on: date)
        } label: {
            HStack(spacing: Space.xs) {
                Image(systemName: block.done ? "checkmark.circle.fill" : "circle")
                // The column is narrow, so the first word stands for the subject.
                Text(block.title.split(separator: " ").first.map(String.init) ?? block.title).lineLimit(1)
                Spacer(minLength: 0)
            }
            .font(.app(11.5, .medium))
            .padding(.horizontal, 6)
            .padding(.vertical, 5)
            .foregroundStyle(block.done ? Color.secondary : tint.lifted)
            .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(tint.opacity(block.done ? 0.1 : 0.22)))
        }
        .buttonStyle(PressStyle())
        .focusRing(.rounded(7))
        .disabled(block.done && block.sessionId == nil)
        .help(block.reading.map { "\(block.title), \($0.label) \($0.title)" } ?? block.title)
        .accessibilityLabel("\(block.title), block \(block.number), \(Days.long(date)), \(block.done ? "completed" : "mark complete")")
    }
}

// MARK: Day list

private struct DayListLayout: View {
    let home: Home

    var body: some View {
        let days = home.twoWeeks
        HStack(alignment: .top, spacing: Space.l) {
            Column(spacing: Space.xs) {
                ForEach(Array(days.enumerated()), id: \.element) { index, date in
                    if index == 7 {
                        Text("Next week").font(.app(12)).foregroundStyle(.secondary).padding(.top, Space.s)
                    }
                    row(date)
                }
            }
            .frame(width: 260)
            Column { DayPanel(home: home, date: home.picked) }
        }
    }

    private func row(_ date: String) -> some View {
        let plan = home.plan(date)
        let picked = date == home.picked
        let shape = RoundedRectangle(cornerRadius: Radius.control + 2, style: .continuous)
        return Button {
            home.pick(date)
        } label: {
            HStack(spacing: Space.m) {
                Text(Days.dayNumber(date))
                    .font(.app(17, .semibold))
                    .monospacedDigit()
                    .frame(width: 28 * home.prefs.textSize.scale)
                VStack(alignment: .leading, spacing: 1) {
                    Text(date == home.today ? "Today" : Days.weekday(date))
                        .font(.app(13, date == home.today ? .bold : .medium))
                    if plan.state != .upcoming {
                        HStack(spacing: Space.xs) {
                            Image(systemName: plan.state.symbol)
                            Text(plan.label).lineLimit(1)
                        }
                        .font(.app(11.5))
                        .foregroundStyle(plan.state.tint == .secondary ? Color.secondary : plan.state.tint.lifted)
                    }
                }
                Spacer(minLength: Space.xs)
                BlockDots(home: home, plan: plan)
            }
            .padding(.horizontal, Space.m)
            .padding(.vertical, Space.s)
            .background(shape.fill(picked ? Color.accentColor.opacity(0.2) : Glass.card))
            .overlay(shape.strokeBorder(picked ? Color.accentColor.opacity(0.75) : Glass.line, lineWidth: picked ? 1.5 : 1))
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focusRing(.rounded(Radius.control + 2))
        .accessibilityLabel("\(Days.long(date)), \(plan.label)")
        .accessibilityAddTraits(picked ? .isSelected : [])
    }
}

// MARK: Focus

private struct FocusLayout: View {
    let home: Home
    /// The block being shown; nil follows the first one not completed.
    @Local private var focus: Int?

    var body: some View {
        VStack(spacing: Space.l) {
            WeekStrip(home: home)
            if home.picked != home.today {
                Column { DayPanel(home: home, date: home.picked, columns: 3, brief: true, compactHeader: true) }
            } else {
                today
            }
        }
    }

    private var today: some View {
        let plan = home.plan(home.today)
        let block = plan.blocks.first { $0.number == focus } ?? plan.blocks.first { !$0.done } ?? plan.blocks.last
        return HStack(alignment: .top, spacing: Space.l) {
            if let block {
                stage(block, plan: plan)
            } else {
                Column { DayHeader(home: home, date: home.today) }
            }
            Column {
                if !plan.blocks.isEmpty {
                    VStack(spacing: Space.xs) {
                        ForEach(plan.blocks) { item in
                            pick(item, current: item.id == block?.id)
                        }
                    }
                }
                UndoPushButton(home: home, plan: plan)
                NoticeStack(home: home, limit: 1)
            }
            .frame(width: 240)
        }
    }

    private func stage(_ block: DayBlock, plan: DayPlan) -> some View {
        let tint = home.tint(block.subjectId)
        let next = plan.blocks.first { !$0.done && $0.id != block.id }
        return HStack(alignment: .top, spacing: Space.l) {
            BlockMedia(home: home, block: block).frame(width: 250)
            VStack(alignment: .leading, spacing: Space.m) {
                HStack(spacing: Space.s) {
                    BlockBadge(number: block.number, tint: tint, size: 30)
                    SubjectLink(home: home, block: block, size: 15)
                    Spacer(minLength: Space.xs)
                    Text("\(home.prefs.clock(block: block.number)), \(home.prefs.blockMinutes) min")
                        .font(.app(12))
                        .foregroundStyle(.secondary)
                        .monospacedDigit()
                }
                Text(block.reading.map { "\($0.label)  \($0.title)" } ?? "Go over the week")
                    .font(.app(22, .semibold))
                    .lineLimit(2)
                    .fixedSize(horizontal: false, vertical: true)
                TaskList(home: home, date: home.today, block: block, wraps: true)
                HStack(spacing: Space.s) {
                    CompleteButton(home: home, date: home.today, block: block, primary: true)
                    Spacer(minLength: 0)
                    actions(block, next: next, tint: tint)
                }
                if !block.done {
                    Button {
                        home.store.pushBlock(day: home.today, block: block.number)
                    } label: {
                        Label("Can't do it now? Push it back a block", systemImage: "forward")
                            .font(.app(12.5))
                            .foregroundStyle(.secondary)
                    }
                    .buttonStyle(PressStyle())
                    .focusRing()
                    .help("\(block.title) moves to the next block, and every later block's course moves one along")
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .card(padding: Space.l)
        .frame(maxHeight: .infinity, alignment: .top)
    }

    /// The buttons after Complete: the next block once this one is done, otherwise set up.
    @ViewBuilder
    private func actions(_ block: DayBlock, next: DayBlock?, tint: Color) -> some View {
        if block.done, let next {
            Button {
                focus = next.number
            } label: {
                Label("Next block", systemImage: "arrow.right")
            }
            .buttonStyle(GlassPillStyle())
            .focusRing(.capsule)
        }
        if let id = block.subjectId, !block.done {
            Button {
                home.store.planSetup(subject: id)
            } label: {
                Label("Set up", systemImage: home.prefs.setupLayout.symbol)
            }
            .buttonStyle(PillStyle(tint: tint))
            .focusRing(.capsule)
            .help("Set up \(block.title): \(home.prefs.setupLayout.help)")
        }
    }

    private func pick(_ block: DayBlock, current: Bool) -> some View {
        let shape = RoundedRectangle(cornerRadius: Radius.control + 2, style: .continuous)
        return Button {
            focus = block.number
        } label: {
            HStack(spacing: Space.s) {
                BlockBadge(number: block.number, tint: home.tint(block.subjectId), size: 24)
                VStack(alignment: .leading, spacing: 1) {
                    Text(block.title).font(.app(13, .medium)).lineLimit(1)
                    Text("\(block.reading?.label ?? "Review"), \(home.prefs.clock(block: block.number))")
                        .font(.app(11.5))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
                Spacer(minLength: 0)
                if block.done {
                    Image(systemName: "checkmark").font(.app(12, .bold)).foregroundStyle(Palette.ok.lifted)
                }
            }
            .padding(Space.s)
            .background(shape.fill(current ? Color.accentColor.opacity(0.2) : Glass.card))
            .overlay(shape.strokeBorder(current ? Color.accentColor.opacity(0.75) : Glass.line, lineWidth: current ? 1.5 : 1))
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focusRing(.rounded(Radius.control + 2))
        .accessibilityAddTraits(current ? .isSelected : [])
    }
}

// MARK: Month

private struct MonthLayout: View {
    let home: Home

    var body: some View {
        HStack(alignment: .top, spacing: Space.l) {
            Column {
                MonthGrid(home: home)
                NoticeStack(home: home, limit: 1)
            }
            .frame(width: 430)
            Column { DayPanel(home: home, date: home.picked, brief: true, compactHeader: true) }
        }
    }
}

// MARK: Dashboard

private struct DashboardLayout: View {
    let home: Home

    var body: some View {
        let plan = home.plan(home.picked)
        VStack(spacing: Space.l) {
            WeekStrip(home: home)
            HStack(alignment: .top, spacing: Space.l) {
                Column {
                    DayHeader(home: home, date: home.picked, compact: true, stacked: true)
                    ForEach(plan.blocks) { BlockCard(home: home, date: home.picked, block: $0, brief: true) }
                }
                .frame(width: 300)
                Column {
                    NoticeStack(home: home, limit: 2)
                    tests
                }
                Column {
                    WeekCard(home: home)
                    if !home.dashboard.videos.isEmpty {
                        HStack(alignment: .top, spacing: Space.m) {
                            ForEach(home.dashboard.videos.prefix(2)) { VideoCard(home: home, video: $0) }
                        }
                        .card()
                    }
                }
            }
        }
    }

    private var tests: some View {
        VStack(alignment: .leading, spacing: Space.s) {
            SectionLabel(symbol: "doc.text", title: "Tests", tint: Palette.warn)
            if home.dashboard.tests.isEmpty { EmptyNote("No tests are coming up.") }
            ForEach(home.dashboard.tests.prefix(4)) { test in
                Button {
                    home.store.tab = .deadlines
                } label: {
                    HStack(spacing: Space.s) {
                        VStack(alignment: .leading, spacing: 1) {
                            Text(test.title).font(.app(13)).lineLimit(1)
                            Text(test.subjectName ?? "All subjects").font(.app(11.5)).foregroundStyle(.secondary).lineLimit(1)
                        }
                        Spacer(minLength: Space.xs)
                        Text(test.daysLeft.map(Days.relative) ?? "No date")
                            .font(.app(11.5))
                            .foregroundStyle(dueColor(test.daysLeft))
                            .lineLimit(1)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(PressStyle())
                .focusRing()
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card()
    }
}
