import SwiftUI

/// The whole curriculum as five phases of courses, each with its Harvard equivalent.
struct CoursesPage: View, Equatable {
    let courses: [Course]
    let subjects: [SubjectProgress]
    let store: Store

    static func == (old: CoursesPage, new: CoursesPage) -> Bool {
        old.courses == new.courses && old.subjects.map(\.id) == new.subjects.map(\.id)
    }

    private struct Phase: Identifiable {
        var number: Int
        var title: String
        var courses: [Course]
        var id: Int { number }
    }

    private var phases: [Phase] {
        Dictionary(grouping: courses, by: \.phase)
            .map { Phase(number: $0.key, title: $0.value.first?.phaseTitle ?? "", courses: $0.value) }
            .sorted { $0.number < $1.number }
    }

    var body: some View {
        let _ = Diagnostics.log("render courses")
        if courses.isEmpty {
            EmptyNote("No courses yet. Add one with `maths course add`.")
                .padding(Space.l)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        } else {
            VStack(alignment: .leading, spacing: Space.m) {
                legend
                ScrollView {
                    HStack(alignment: .top, spacing: Space.s) {
                        ForEach(phases) { phase in
                            column(phase)
                        }
                    }
                }
                .scrollIndicators(.never)
            }
            .padding(Space.l)
        }
    }

    private var legend: some View {
        let now = courses.filter { $0.status == "now" }.count
        return HStack(spacing: Space.m) {
            Text("\(courses.count) courses, \(now) in progress")
                .font(.app(12.5, .medium))
                .layoutPriority(1)
            Spacer(minLength: Space.s)
            ForEach(Strand.allCases) { strand in
                HStack(spacing: Space.xs) {
                    Circle().fill(strand.tint).frame(width: 8, height: 8)
                    Text(strand.title).font(.app(11.5)).foregroundStyle(.secondary).minimumScaleFactor(0.8)
                }
            }
        }
        .lineLimit(1)
    }

    private func column(_ phase: Phase) -> some View {
        let done = phase.courses.filter { $0.status == "done" }.count
        return VStack(alignment: .leading, spacing: Space.s) {
            VStack(alignment: .leading, spacing: 1) {
                Text("Phase \(phase.number)").font(.app(11.5, .medium)).foregroundStyle(.secondary)
                Text(phase.title).font(.app(14, .semibold)).lineLimit(1).minimumScaleFactor(0.8)
                Text("\(done)/\(phase.courses.count)").font(.app(11)).foregroundStyle(.tertiary).monospacedDigit()
            }
            .padding(.horizontal, Space.xs)
            ForEach(phase.courses) { course in
                CourseCard(course: course, subject: subjects.first { $0.id == course.subjectId }, store: store)
            }
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
    }
}

/// The seven strands a course can belong to, each with its colour.
enum Strand: String, CaseIterable, Identifiable {
    case foundations, algebra, analysis, geometry
    case numberTheory = "number-theory"
    case probability, logic

    var id: String { rawValue }

    var title: String {
        self == .numberTheory ? "Number theory" : rawValue.capitalized
    }

    var tint: Color {
        switch self {
        case .foundations: .gray
        case .algebra: .purple
        case .analysis: .blue
        case .geometry: .green
        case .numberTheory: .orange
        case .probability: .pink
        case .logic: .teal
        }
    }
}

private struct CourseCard: View {
    let course: Course
    let subject: SubjectProgress?
    let store: Store

    @Local private var open = false

    private var tint: Color { Strand(rawValue: course.strand)?.tint ?? .gray }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Radius.control + 2, style: .continuous)
        let active = course.status == "now"
        Button {
            open = true
        } label: {
            VStack(alignment: .leading, spacing: 3) {
                HStack(alignment: .top, spacing: Space.xs) {
                    Circle().fill(tint).frame(width: 8, height: 8).padding(.top, 4)
                    Text(course.title)
                        .font(.app(12.5, active ? .semibold : .medium))
                        .multilineTextAlignment(.leading)
                        .lineLimit(3)
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                    statusMark
                }
                if !course.harvard.isEmpty {
                    Text(course.harvard)
                        .font(.app(11))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .padding(.leading, 12)
                }
                if course.unitsTotal > 0 {
                    ProgressBar(value: Double(course.unitsDone) / Double(course.unitsTotal))
                        .tint(tint)
                        .padding(.leading, 12)
                        .padding(.top, 2)
                }
            }
            .padding(Space.s)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(shape.fill(active ? tint.opacity(0.18) : Color.primary.opacity(course.status == "later" ? 0.035 : 0.06)))
            .overlay(shape.strokeBorder(active ? tint.opacity(0.7) : Color.primary.opacity(0.09), lineWidth: active ? 1.5 : 1))
            .opacity(course.status == "later" ? 0.8 : 1)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focusRing(.rounded(Radius.control + 2))
        .accessibilityLabel("\(course.title), \(statusTitle), \(course.harvard.isEmpty ? "no Harvard match" : course.harvard)")
        .popover(isPresented: $open, arrowEdge: .trailing) { detail }
    }

    @ViewBuilder private var statusMark: some View {
        switch course.status {
        case "done": Image(systemName: "checkmark.circle.fill").font(.app(12)).foregroundStyle(.green)
        case "now": Image(systemName: "circle.lefthalf.filled").font(.app(12)).foregroundStyle(tint)
        case "next": Image(systemName: "arrow.right.circle.fill").font(.app(12)).foregroundStyle(.orange)
        default: EmptyView()
        }
    }

    private var statusTitle: String {
        switch course.status {
        case "done": "Finished"
        case "now": "In progress"
        case "next": "Up next"
        default: "Later"
        }
    }

    private var detail: some View {
        VStack(alignment: .leading, spacing: Space.m) {
            VStack(alignment: .leading, spacing: 2) {
                Text(course.title).font(.app(15, .semibold))
                Text("Phase \(course.phase), \(course.phaseTitle) · \(Strand(rawValue: course.strand)?.title ?? course.strand)")
                    .font(.app(12))
                    .foregroundStyle(.secondary)
            }
            Chip(symbol: "flag.fill", text: statusTitle, tint: course.status == "later" ? .secondary : tint)
            if !course.harvard.isEmpty { line("building.columns.fill", "Harvard", course.harvard) }
            if !course.book.isEmpty { line("book.closed.fill", "Book", course.book) }
            if course.unitsTotal > 0 {
                line("list.bullet", "Sections", "\(course.unitsDone) of \(course.unitsTotal) done")
            }
            if !course.note.isEmpty {
                Text(course.note).font(.app(12)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            HStack(spacing: Space.s) {
                if let subject {
                    Button("Open \(subject.name)") {
                        open = false
                        store.tab = .subject(subject.id)
                    }
                    .buttonStyle(PillStyle(tint: tint))
                    .focusRing(.capsule)
                } else if course.subjectId == nil {
                    // A course with no subject yet keeps its own status.
                    ForEach(["later", "next", "done"], id: \.self) { status in
                        Button(status.capitalized) {
                            store.perform(["course", "set", course.id, "--status", status])
                        }
                        .buttonStyle(PillStyle(tint: course.status == status ? tint : .secondary))
                        .focusRing(.capsule)
                    }
                }
                Button("Books") {
                    open = false
                    store.showResources(course: course.id)
                }
                .buttonStyle(PillStyle(tint: .secondary))
                .focusRing(.capsule)
                .help("The books and lectures for this course, and which you have")
                if let url = harvardLink {
                    Button("Harvard listing") { openLink(url) }
                        .buttonStyle(PillStyle(tint: .secondary))
                        .focusRing(.capsule)
                }
            }
        }
        .padding(Space.l)
        .frame(width: 320, alignment: .leading)
    }

    private func line(_ symbol: String, _ label: String, _ value: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.s) {
            Image(systemName: symbol).font(.app(11)).foregroundStyle(.secondary).frame(width: 16)
            Text(label).font(.app(12)).foregroundStyle(.secondary).frame(width: 58, alignment: .leading)
            Text(value).font(.app(12.5)).fixedSize(horizontal: false, vertical: true)
        }
    }

    /// The department's listing the course number belongs to: introductory, upper level or graduate.
    private var harvardLink: String? {
        guard let number = course.harvard.split(whereSeparator: { !$0.isNumber }).first.flatMap({ Int($0) }) else {
            return nil
        }
        let list = number < 100 ? 63 : number < 200 ? 64 : 65
        return "https://www.math.harvard.edu/undergraduate/?courseid=\(list)"
    }
}
