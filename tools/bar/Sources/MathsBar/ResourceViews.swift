import AppKit
import SwiftUI

/// What the other Resources views need from the page: colours, and the actions on a book.
struct ResourceTools {
    let store: Store
    let tint: (CourseResources) -> Color
    /// Asks for the book's file.
    let attach: (Resource) -> Void
    /// Opens the course in the By course view.
    let show: (CourseResources) -> Void

    func choose(_ resource: Resource) {
        guard !resource.plan else { return }
        store.perform(["resource", resource.chosen ? "drop" : "choose", String(resource.id)])
    }
}

/// The ten departments whose reading lists were read, in the order they are shown.
enum Departments {
    static let ten: [(name: String, short: String, letter: String)] = [
        ("MIT", "MIT", "M"), ("Harvard", "Harvard", "H"), ("Princeton", "Princeton", "P"),
        ("Stanford", "Stanford", "S"), ("UC Berkeley", "Berkeley", "B"), ("University of Chicago", "Chicago", "C"),
        ("Yale", "Yale", "Y"), ("University of Cambridge", "Cambridge", "Ca"), ("University of Oxford", "Oxford", "O"),
        ("ETH Zurich", "ETH", "E"),
    ]
}

extension Resource {
    var absent: Bool { state == "none" || state == "lost" }

    /// The icon that says where the book stands: missing, on this Mac, online, or not chosen.
    var mark: (symbol: String, tint: Color, help: String) {
        if let warning {
            if warning == "soon" { return ("clock.fill", Palette.warn, "Get it before the course starts") }
            return (
                "exclamationmark.triangle.fill", Palette.bad,
                state == "lost" ? "The file is no longer where it was" : "No copy on this Mac")
        }
        if chosen {
            switch state {
            case "have": return ("checkmark", Palette.ok, "On this Mac")
            case "online": return ("globe", Palette.info, "Opens from its link")
            default: return ("circle.dashed", .secondary, "Chosen, with no copy yet")
            }
        }
        switch kind {
        case "book": return ("book.closed", .secondary, "A book you have not chosen")
        case "video": return ("play.rectangle", .secondary, "Lectures you have not chosen")
        default: return ("doc.text", .secondary, "Notes you have not chosen")
        }
    }

    /// `The plan follows this`, `On this Mac`, `Chosen`, or the level.
    var standing: String {
        if plan { return "Plan book" }
        if chosen { return state == "have" ? "On this Mac" : state == "online" ? "Free online" : "Chosen, no copy yet" }
        return level?.capitalized ?? ""
    }
}

extension CourseResources {
    var books: [Resource] { resources.filter(\.isBook) }
    var lectures: [Resource] { resources.filter { !$0.isBook } }
    var planBook: Resource? { resources.first(where: \.plan) ?? books.first(where: \.chosen) ?? books.first }

    /// The worst warning among the course's books, if any.
    var warning: String? {
        resources.contains { $0.warning == "missing" } ? "missing" : resources.contains { $0.warning != nil } ? "soon" : nil
    }
}

/// The tick box that chooses a book. The plan's book is ticked and cannot be dropped here.
struct ChooseBox: View {
    let resource: Resource
    let tint: Color
    let action: () -> Void

    var body: some View {
        let on = resource.chosen || resource.plan
        Button(action: action) {
            RoundedRectangle(cornerRadius: 6, style: .continuous)
                .fill(resource.plan ? tint.backing : on ? Palette.ok.backing : Color.clear)
                .overlay(
                    RoundedRectangle(cornerRadius: 6, style: .continuous)
                        .strokeBorder(on ? Color.clear : Color.primary.opacity(0.3), lineWidth: 1.2))
                .overlay(Image(systemName: "checkmark").font(.system(size: 10, weight: .bold)).foregroundStyle(.white).opacity(on ? 1 : 0))
                .frame(width: 20, height: 20)
                .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focusRing()
        .help(help)
        .accessibilityLabel("\(resource.name), \(help)")
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private var help: String {
        resource.plan ? "The plan follows this book" : resource.chosen ? "Chosen. Click to stop using it" : "Choose this book"
    }
}

/// A small round button with only an icon.
struct RoundButton: View {
    let symbol: String
    let help: String
    var tint: Color?
    let action: () -> Void

    var body: some View {
        let side = 26 * Preferences.shared.textSize.scale
        Button(action: action) {
            Image(systemName: symbol)
                .font(.app(12, .medium))
                .foregroundStyle(tint?.lifted ?? Color.primary)
                .frame(width: side, height: side)
                .background(Circle().fill(tint?.opacity(0.22) ?? Glass.fill))
                .overlay(Circle().strokeBorder(tint?.opacity(0.5) ?? Glass.line))
                .contentShape(Circle())
        }
        .buttonStyle(PressStyle())
        .focusRing(.circle)
        .help(help)
        .accessibilityLabel(help)
    }
}

/// The button that fits a book's state: add its file, open it, or open its free copy.
struct ResourceAction: View {
    let resource: Resource
    let attach: () -> Void

    var body: some View {
        if let warning = resource.warning {
            RoundButton(
                symbol: "plus", help: "Add a file for \(resource.name)", tint: warning == "soon" ? Palette.warn : Palette.bad,
                action: attach)
        } else if resource.state == "have", let file = resource.file {
            RoundButton(symbol: "arrow.up.forward.square", help: "Open \(resource.name)") {
                NSWorkspace.shared.open(URL(fileURLWithPath: file))
            }
        } else if let url = resource.url, !url.isEmpty {
            RoundButton(symbol: "link", help: resource.isBook ? "Open the free copy of \(resource.name)" : "Open \(resource.name)") {
                openLink(url)
            }
        } else if resource.chosen {
            RoundButton(symbol: "plus", help: "Add a file for \(resource.name)", action: attach)
        }
    }
}

/// How hard a book is, as one to three bars.
struct LevelBars: View {
    let level: String?

    var body: some View {
        let filled = level == "gentle" ? 1 : level == "standard" ? 2 : level == nil ? 0 : 3
        HStack(alignment: .bottom, spacing: 2) {
            ForEach(0..<3, id: \.self) { index in
                RoundedRectangle(cornerRadius: 1, style: .continuous)
                    .fill(Color.primary.opacity(index < filled ? 0.7 : 0.18))
                    .frame(width: 3, height: CGFloat(5 + index * 2))
            }
        }
        .help(level.map { "\($0.capitalized) level" } ?? "Level not given")
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(level.map { "\($0.capitalized) level" } ?? "Level not given")
    }
}

// MARK: Checklist

/// What is ready and what to get: now, next, and a line for the rest.
struct ResourceChecklist: View {
    let library: Library
    let tools: ResourceTools

    private var missing: [(course: CourseResources, resource: Resource)] {
        library.courses.flatMap { course in
            course.resources.filter { $0.warning == "missing" }.map { (course, $0) }
        }
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.s + 2) {
                hero
                let now = library.courses.filter { $0.status == "now" }
                if !now.isEmpty {
                    heading("Studying now")
                    LazyVGrid(columns: [GridItem(.flexible(), spacing: Space.s + 2), GridItem(.flexible())], spacing: Space.s + 2) {
                        ForEach(now) { ReadyCard(course: $0, tools: tools) }
                    }
                }
                let next = library.courses.filter { $0.status == "next" }
                if !next.isEmpty {
                    heading("Up next")
                    ForEach(next) { NextRow(course: $0, tools: tools) }
                }
                let later = library.courses.filter { $0.status == "later" }
                if !later.isEmpty {
                    heading("Later")
                    Text("\(later.count) course\(later.count == 1 ? "" : "s"), nothing needed yet")
                        .font(.app(13))
                        .foregroundStyle(.secondary)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .card(padding: Space.m)
                }
            }
            .padding(.bottom, Space.xs)
        }
        .scrollIndicators(.never)
    }

    private func heading(_ title: String) -> some View {
        SectionHeader(title).padding(.top, Space.s).padding(.horizontal, Space.xs)
    }

    @ViewBuilder private var hero: some View {
        let missing = missing
        if missing.isEmpty {
            HStack(spacing: Space.m) {
                IconTile(symbol: "checkmark", tint: Palette.ok, size: 34)
                Text("Every current course has its book").font(.app(15, .semibold))
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .card(padding: Space.m, tint: Palette.ok)
        } else {
            HStack(alignment: .top, spacing: Space.m) {
                IconTile(symbol: "exclamationmark.triangle.fill", tint: Palette.bad, size: 34)
                VStack(alignment: .leading, spacing: Space.s) {
                    Text(missing.count == 1
                        ? "One book is missing for what you study now"
                        : "\(missing.count) books are missing for what you study now")
                        .font(.app(15, .semibold))
                    ForEach(missing, id: \.resource.id) { item in
                        HStack(spacing: Space.s) {
                            VStack(alignment: .leading, spacing: 1) {
                                Text(item.resource.name).font(.app(13, .semibold)).lineLimit(1)
                                Text(item.course.title).font(.app(12)).foregroundStyle(.secondary).lineLimit(1)
                            }
                            Spacer(minLength: Space.s)
                            Button {
                                tools.attach(item.resource)
                            } label: {
                                Label("Add file", systemImage: "plus")
                            }
                            .buttonStyle(PillStyle(tint: Palette.bad, small: true))
                            .focusRing(.capsule)
                            .accessibilityLabel("Add a file for \(item.resource.name)")
                        }
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .card(padding: Space.m, tint: Palette.bad)
        }
    }
}

/// A studied course: how many of its checks pass, and each check.
private struct ReadyCard: View {
    let course: CourseResources
    let tools: ResourceTools

    var body: some View {
        let passed = course.checks.filter(\.ok).count
        let tint = tools.tint(course)
        VStack(alignment: .leading, spacing: Space.s) {
            HStack(spacing: Space.s + 2) {
                ZStack {
                    Circle().stroke(Glass.fill, lineWidth: 4)
                    Circle()
                        .trim(from: 0, to: course.checks.isEmpty ? 0 : CGFloat(passed) / CGFloat(course.checks.count))
                        .stroke(passed == course.checks.count ? Palette.ok : tint, style: StrokeStyle(lineWidth: 4, lineCap: .round))
                        .rotationEffect(.degrees(-90))
                    Text("\(passed)/\(course.checks.count)").font(.app(10.5, .semibold)).monospacedDigit()
                }
                .frame(width: 38, height: 38)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel("\(passed) of \(course.checks.count) ready")
                VStack(alignment: .leading, spacing: 1) {
                    Text(course.title).font(.app(14.5, .semibold)).lineLimit(1)
                    Text(subtitle).font(.app(12)).foregroundStyle(.secondary).lineLimit(1)
                }
            }
            VStack(alignment: .leading, spacing: 5) {
                ForEach(course.checks) { check in
                    line(
                        check.ok ? "checkmark.circle.fill" : check.level == "warn" ? "exclamationmark.triangle.fill" : "circle.dashed",
                        check.ok ? Palette.ok : check.level == "warn" ? Palette.bad : .secondary, check.text, dim: !check.ok)
                }
                ForEach(course.resources.filter { $0.warning != nil && !$0.plan }) { resource in
                    line("exclamationmark.triangle.fill", Palette.bad, "\(resource.name): no copy", dim: false)
                }
            }
            Button {
                tools.show(course)
            } label: {
                Label("Books and lectures", systemImage: "chevron.right")
            }
            .buttonStyle(GlassPillStyle(small: true))
            .focusRing(.capsule)
            .accessibilityLabel("Books and lectures for \(course.title)")
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .card(padding: Space.m)
    }

    private var subtitle: String {
        let chosen = course.books.filter(\.chosen).count
        let author = course.planBook?.author ?? ""
        let others = course.books.count - chosen
        return author + (chosen > 1 ? " and \(chosen - 1) more chosen" : "") + ", \(others) other choice\(others == 1 ? "" : "s")"
    }

    private func line(_ symbol: String, _ tint: Color, _ text: String, dim: Bool) -> some View {
        HStack(spacing: Space.xs + 2) {
            Image(systemName: symbol).foregroundStyle(tint).frame(width: 14)
            Text(text).foregroundStyle(dim ? .secondary : .primary).lineLimit(1)
        }
        .font(.app(12))
    }
}

/// A course that comes next: the book its plan follows and whether there is a copy.
private struct NextRow: View {
    let course: CourseResources
    let tools: ResourceTools

    var body: some View {
        HStack(spacing: Space.s + 2) {
            if let book = course.planBook {
                IconTile(symbol: book.mark.symbol, tint: book.mark.tint, size: 26).help(book.mark.help)
                VStack(alignment: .leading, spacing: 1) {
                    Text(book.name).font(.app(13, .semibold)).lineLimit(1)
                    Text(detail(book)).font(.app(12)).foregroundStyle(.secondary).lineLimit(1)
                }
                Spacer(minLength: Space.s)
                if book.warning != nil {
                    Button {
                        tools.attach(book)
                    } label: {
                        Label("Add file", systemImage: "plus")
                    }
                    .buttonStyle(PillStyle(tint: Palette.warn, small: true))
                    .focusRing(.capsule)
                    .accessibilityLabel("Add a file for \(book.name)")
                } else {
                    Text(book.standing).font(.app(11.5, .medium)).foregroundStyle(book.mark.tint.lifted)
                }
            } else {
                Text(course.title).font(.app(13, .semibold))
                Spacer(minLength: Space.s)
            }
            RoundButton(symbol: "chevron.right", help: "See the other choices for \(course.title)") { tools.show(course) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card(padding: Space.s + 2)
    }

    private func detail(_ book: Resource) -> String {
        let others = course.books.count - 1
        var parts = [course.title, "\(others) other choice\(others == 1 ? "" : "s")"]
        if !book.usedAt.isEmpty { parts.append("\(book.usedAt.count) department\(book.usedAt.count == 1 ? "" : "s")") }
        return parts.joined(separator: " · ")
    }
}

// MARK: Compare

/// One course's books in a table: level, the departments that assign each, and a tick to choose.
struct ResourceCompare: View {
    let library: Library
    let tools: ResourceTools
    @Binding var picked: String?

    @Local private var explained: Set<Int> = []

    private var course: CourseResources? {
        library.courses.first { $0.id == picked } ?? library.courses.first { $0.status == "now" } ?? library.courses.first
    }

    var body: some View {
        HStack(alignment: .top, spacing: Space.m) {
            CoursePicker(library: library, tools: tools, picked: course?.id) { picked = $0 }
                .frame(width: 214)
            if let course {
                ScrollView {
                    VStack(alignment: .leading, spacing: Space.s + 2) {
                        heading(course)
                        if !course.books.isEmpty { table(course) }
                        if !course.lectures.isEmpty { lectures(course) }
                    }
                    .padding(.bottom, Space.xs)
                }
                .scrollIndicators(.never)
            }
        }
    }

    private func heading(_ course: CourseResources) -> some View {
        let departments = Set(course.books.flatMap { $0.usedAt.map(\.university) }).count
        return HStack(spacing: Space.s) {
            Circle().fill(tools.tint(course)).frame(width: 9, height: 9)
            Text(course.title).font(.app(17, .semibold)).lineLimit(1)
            Spacer(minLength: Space.s)
            Text("\(course.books.count) book\(course.books.count == 1 ? "" : "s"), from \(departments) of the 10 departments")
                .font(.app(11.5))
                .foregroundStyle(.secondary)
                .lineLimit(1)
        }
        .padding(.horizontal, Space.xs)
    }

    /// Ten columns, one per department, shared by the header letters and the dots.
    static let column: CGFloat = 14
    private static let dotsWidth = column * 10
    private var actionWidth: CGFloat { 26 * Preferences.shared.textSize.scale }

    private func table(_ course: CourseResources) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: Space.s + 2) {
                Text("Book and level").frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: 0) {
                    ForEach(Departments.ten, id: \.name) { department in
                        Text(department.letter)
                            .lineLimit(1)
                            .fixedSize()
                            .frame(width: Self.column)
                            .help(department.name)
                    }
                }
                .frame(width: Self.dotsWidth)
                .accessibilityHidden(true)
                Color.clear.frame(width: actionWidth + 20 + Space.s + 2, height: 1)
            }
            .font(.app(10.5, .medium))
            .foregroundStyle(.secondary)
            .padding(.bottom, Space.xs + 2)
            ForEach(course.books) { book in
                Divider().opacity(0.5)
                row(book, in: course)
            }
        }
        .card(padding: Space.m)
    }

    private func row(_ book: Resource, in course: CourseResources) -> some View {
        let open = explained.contains(book.id)
        return VStack(alignment: .leading, spacing: Space.xs + 2) {
            HStack(spacing: Space.s + 2) {
                Button {
                    withAnimation(Motion.quick) {
                        if open { explained.remove(book.id) } else { explained.insert(book.id) }
                    }
                } label: {
                    HStack(spacing: Space.s) {
                        IconTile(symbol: book.mark.symbol, tint: book.mark.tint, size: 24).help(book.mark.help)
                        VStack(alignment: .leading, spacing: 1) {
                            Text(book.name).font(.app(13, book.chosen ? .semibold : .regular)).lineLimit(1)
                            Text(book.standing.isEmpty ? book.edition : book.standing)
                                .font(.app(11.5))
                                .foregroundStyle(book.plan ? AnyShapeStyle(tools.tint(course).lifted) : AnyShapeStyle(.secondary))
                                .lineLimit(1)
                        }
                        Spacer(minLength: Space.xs)
                        LevelBars(level: book.level)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(PressStyle())
                .focusRing()
                .help(open ? "Hide the note on this book" : "Why this book, and where it is assigned")
                .accessibilityHint("Shows why this book")
                DepartmentDots(book: book, tint: tools.tint(course)).frame(width: Self.dotsWidth)
                // The column keeps its width when a book has no action, so the rows line up.
                Color.clear
                    .frame(width: actionWidth, height: actionWidth)
                    .overlay { ResourceAction(resource: book) { tools.attach(book) } }
                ChooseBox(resource: book, tint: tools.tint(course)) { tools.choose(book) }
            }
            if open {
                VStack(alignment: .leading, spacing: Space.xs) {
                    if !book.why.isEmpty {
                        Text(book.why).font(.app(12)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    }
                    ForEach(book.usedAt) { citation in
                        Button {
                            openLink(citation.url)
                        } label: {
                            Text(citation.course.isEmpty ? citation.university : "\(citation.university): \(citation.label)")
                                .font(.app(11.5))
                                .foregroundStyle(Palette.info.lifted)
                                .lineLimit(1)
                        }
                        .buttonStyle(PressStyle())
                        .focusRing()
                        .disabled(citation.url.isEmpty)
                        .help([citation.course, "Click for the page that names this book"].filter { !$0.isEmpty }.joined(separator: ". "))
                    }
                }
                .padding(.leading, 32)
            }
        }
        .padding(.vertical, Space.s - 1)
    }

    private func lectures(_ course: CourseResources) -> some View {
        VStack(alignment: .leading, spacing: Space.s) {
            Text("Lectures and notes").font(.app(10.5, .medium)).foregroundStyle(.secondary)
            ForEach(course.lectures) { item in
                HStack(spacing: Space.s) {
                    IconTile(symbol: item.mark.symbol, tint: item.mark.tint, size: 24).help(item.mark.help)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(item.title).font(.app(13, item.chosen ? .semibold : .regular)).lineLimit(1)
                        Text(item.author).font(.app(11.5)).foregroundStyle(.secondary).lineLimit(1)
                    }
                    Spacer(minLength: Space.s)
                    ResourceAction(resource: item) { tools.attach(item) }
                    ChooseBox(resource: item, tint: tools.tint(course)) { tools.choose(item) }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card(padding: Space.m)
    }
}

/// Ten dots, one per department: filled where the department assigns the book.
private struct DepartmentDots: View {
    let book: Resource
    let tint: Color

    var body: some View {
        HStack(spacing: 0) {
            ForEach(Departments.ten, id: \.name) { department in
                if let citation = book.usedAt.first(where: { $0.university == department.name }) {
                    Button {
                        openLink(citation.url)
                    } label: {
                        Circle().fill(tint).frame(width: 10, height: 10)
                            .frame(width: ResourceCompare.column, height: 16)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(PressStyle())
                    .focusRing()
                    .disabled(citation.url.isEmpty)
                    .help(citation.course.isEmpty ? department.name : "\(department.name): \(citation.course)")
                    .accessibilityLabel("Assigned at \(department.name)")
                } else {
                    Circle()
                        .strokeBorder(Color.primary.opacity(0.18), lineWidth: 1)
                        .frame(width: 10, height: 10)
                        .frame(width: ResourceCompare.column, height: 16)
                        .help("\(department.name): not found on its course pages")
                        .accessibilityHidden(true)
                }
            }
        }
    }
}

/// The courses down the side, grouped by when they are studied.
private struct CoursePicker: View {
    let library: Library
    let tools: ResourceTools
    let picked: String?
    let pick: (String) -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 1) {
                group("Studying now", "now")
                group("Up next", "next")
                group("Later", "later")
                group("Finished", "done")
            }
            .padding(Space.s)
        }
        .scrollIndicators(.never)
        .card(padding: 0)
    }

    @ViewBuilder private func group(_ title: String, _ status: String) -> some View {
        let courses = library.courses.filter { $0.status == status }
        if !courses.isEmpty {
            Text(title)
                .font(.app(10.5, .semibold))
                .foregroundStyle(.secondary)
                .padding(.horizontal, Space.s)
                .padding(.top, Space.s)
                .padding(.bottom, 2)
            ForEach(courses) { course in
                let selected = course.id == picked
                Button {
                    pick(course.id)
                } label: {
                    HStack(spacing: Space.s) {
                        Circle().fill(tools.tint(course)).frame(width: 7, height: 7)
                        Text(course.title).font(.app(12.5, selected ? .semibold : .regular)).lineLimit(1)
                        Spacer(minLength: 0)
                        if let warning = course.warning {
                            Image(systemName: warning == "soon" ? "clock.fill" : "exclamationmark.triangle.fill")
                                .font(.app(10))
                                .foregroundStyle(warning == "soon" ? Palette.warn : Palette.bad)
                                .help(warning == "soon" ? "A book to get before it starts" : "A book is missing")
                        }
                    }
                    .padding(.horizontal, Space.s)
                    .padding(.vertical, 5)
                    .background(
                        RoundedRectangle(cornerRadius: Radius.control, style: .continuous)
                            .fill(selected ? tools.tint(course).opacity(0.25) : Color.clear))
                    .contentShape(Rectangle())
                }
                .buttonStyle(PressStyle())
                .focusRing(.rounded(Radius.control))
                .accessibilityAddTraits(selected ? .isSelected : [])
            }
        }
    }
}

// MARK: Shelf

/// Every book as a cover, filtered by whether there is a copy.
struct ResourceShelf: View {
    let library: Library
    let tools: ResourceTools

    enum Filter: String, CaseIterable, Identifiable {
        case chosen, need, have, online

        var id: String { rawValue }

        var title: String {
            switch self {
            case .chosen: "Chosen"
            case .need: "Needs a copy"
            case .have: "On this Mac"
            case .online: "Free online"
            }
        }

        func keeps(_ book: Resource) -> Bool {
            switch self {
            case .chosen: book.chosen
            case .need: book.warning != nil || (book.chosen && book.absent)
            case .have: book.state == "have"
            case .online: book.state == "online"
            }
        }
    }

    /// Picked with the filter pills in the page's header.
    let filter: Filter

    static func books(_ library: Library) -> [(course: CourseResources, book: Resource)] {
        library.courses.flatMap { course in course.books.map { (course: course, book: $0) } }
    }

    /// One pill per filter with its count; the picked one is filled.
    static func filters(_ library: Library, picked: Binding<Filter>) -> some View {
        let all = books(library)
        return HStack(spacing: Space.s) {
            ForEach(Filter.allCases) { item in
                let count = all.filter { item.keeps($0.book) }.count
                if item == picked.wrappedValue {
                    Button("\(item.title) \(count)") {}.buttonStyle(PillStyle(small: true)).focusRing(.capsule).accessibilityAddTraits(.isSelected)
                } else {
                    Button("\(item.title) \(count)") { picked.wrappedValue = item }.buttonStyle(GlassPillStyle(small: true)).focusRing(.capsule)
                }
            }
        }
    }

    var body: some View {
        let kept = Self.books(library).filter { filter.keeps($0.book) }
        VStack(alignment: .leading, spacing: Space.s + 2) {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: Space.s + 2) {
                    section("Studying now", kept.filter { $0.course.status == "now" })
                    section("Up next", kept.filter { $0.course.status == "next" })
                    section("Later", kept.filter { $0.course.status == "later" })
                    section("Finished", kept.filter { $0.course.status == "done" })
                    if kept.isEmpty { EmptyNote("No book fits this filter.") }
                }
                .padding(.bottom, Space.xs)
            }
            .scrollIndicators(.never)
        }
    }

    @ViewBuilder private func section(_ title: String, _ items: [(course: CourseResources, book: Resource)]) -> some View {
        if !items.isEmpty {
            SectionHeader(title)
                .padding(.top, Space.xs)
                .padding(.horizontal, Space.xs)
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 124), spacing: Space.m, alignment: .top)], alignment: .leading, spacing: Space.m) {
                ForEach(items, id: \.book.id) { item in
                    ShelfTile(course: item.course, book: item.book, tools: tools)
                }
            }
        }
    }
}

private struct ShelfTile: View {
    let course: CourseResources
    let book: Resource
    let tools: ResourceTools

    var body: some View {
        let tint = tools.tint(course)
        // A book with a copy has a solid cover; one without is only an outline.
        let solid = book.state == "have" || (book.state == "online" && book.chosen)
        let shape = RoundedRectangle(cornerRadius: 8, style: .continuous)
        VStack(alignment: .leading, spacing: Space.xs + 2) {
            VStack(alignment: .leading, spacing: Space.xs) {
                Text(short)
                    .font(.app(12.5, .semibold))
                    .lineLimit(4)
                    .multilineTextAlignment(.leading)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
                // Keeps clear of the badge in the corner.
                Text(book.author).font(.app(11)).opacity(0.8).lineLimit(2).padding(.trailing, 22)
            }
            .foregroundStyle(solid ? AnyShapeStyle(.white) : AnyShapeStyle(.secondary))
            .padding(Space.s + 2)
            .frame(maxWidth: .infinity, alignment: .topLeading)
            .frame(height: 150)
            .background(
                solid
                    ? AnyShapeStyle(LinearGradient(
                        colors: [tint.backing, tint.backing.mix(.black, 0.35)], startPoint: .topLeading, endPoint: .bottomTrailing))
                    : AnyShapeStyle(Glass.fill.opacity(0.5)),
                in: shape)
            .overlay(
                shape.strokeBorder(
                    solid ? Color.white.opacity(0.14) : Color.primary.opacity(0.28),
                    style: StrokeStyle(lineWidth: 1, dash: solid ? [] : [4, 3])))
            .overlay(alignment: .bottomTrailing) {
                Image(systemName: book.mark.symbol)
                    .font(.system(size: 10, weight: .semibold))
                    .foregroundStyle(.white)
                    .frame(width: 20, height: 20)
                    .background(Circle().fill(book.chosen || book.warning != nil ? book.mark.tint.backing : Color.gray.backing))
                    .padding(6)
                    .help(book.mark.help)
            }
            .contextMenu {
                if book.state == "have", let file = book.file {
                    Button("Open the file") { NSWorkspace.shared.open(URL(fileURLWithPath: file)) }
                }
                if let url = book.url, !url.isEmpty { Button("Open the link") { openLink(url) } }
                Button(book.file == nil ? "Add a file…" : "Replace the file…") { tools.attach(book) }
                if !book.plan { Button(book.chosen ? "Stop using it" : "Choose") { tools.choose(book) } }
                Button("Show its course") { tools.show(course) }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("\(book.name), \(book.mark.help)")
            HStack(spacing: Space.xs + 1) {
                Circle().fill(tint).frame(width: 6, height: 6)
                Text(course.title).font(.app(11.5)).foregroundStyle(.secondary).lineLimit(1)
            }
            button
        }
    }

    /// The title without its subtitle, which does not fit a cover.
    private var short: String {
        book.title.split(separator: ":").first.map(String.init) ?? book.title
    }

    @ViewBuilder private var button: some View {
        if let warning = book.warning {
            Button {
                tools.attach(book)
            } label: {
                Label("Add file", systemImage: "plus")
            }
            .buttonStyle(PillStyle(tint: warning == "soon" ? Palette.warn : Palette.bad, small: true))
            .focusRing(.capsule)
            .accessibilityLabel("Add a file for \(book.name)")
        } else if !book.chosen {
            Button("Choose") { tools.choose(book) }
                .buttonStyle(GlassPillStyle(small: true))
                .focusRing(.capsule)
                .accessibilityLabel("Choose \(book.name)")
        } else if book.absent {
            Button {
                tools.attach(book)
            } label: {
                Label("Add file", systemImage: "plus")
            }
            .buttonStyle(GlassPillStyle(small: true))
            .focusRing(.capsule)
            .help("Not needed yet. Add the file whenever you have it")
            .accessibilityLabel("Add a file for \(book.name)")
        } else if book.state == "have", let file = book.file {
            Button("Open") { NSWorkspace.shared.open(URL(fileURLWithPath: file)) }
                .buttonStyle(GlassPillStyle(small: true))
                .focusRing(.capsule)
                .accessibilityLabel("Open \(book.name)")
        } else if let url = book.url, !url.isEmpty {
            Button("Open") { openLink(url) }
                .buttonStyle(GlassPillStyle(small: true))
                .focusRing(.capsule)
                .help("Opens the free copy")
                .accessibilityLabel("Open the free copy of \(book.name)")
        }
    }
}

// MARK: By department

/// What each of the ten departments assigns for one course, and which books are assigned most.
struct ResourceDepartments: View {
    let library: Library
    let tools: ResourceTools
    @Binding var picked: String?

    private var course: CourseResources? {
        library.courses.first { $0.id == picked } ?? library.courses.first { $0.status == "now" } ?? library.courses.first
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s + 2) {
            picker
            if let course {
                ScrollView {
                    HStack(alignment: .top, spacing: Space.s + 2) {
                        departments(course)
                        ranking(course).frame(width: 262)
                    }
                    .padding(.bottom, Space.xs)
                }
                .scrollIndicators(.never)
            }
        }
    }

    private var picker: some View {
        let quick = library.courses.filter { $0.status == "now" || $0.status == "next" }
        let rest = library.courses.filter { $0.status != "now" && $0.status != "next" }
        return ScrollView(.horizontal) {
            HStack(spacing: Space.s) {
                ForEach(quick) { item in
                    if item.id == course?.id {
                        Button(item.title) {}.buttonStyle(PillStyle(tint: tools.tint(item), small: true)).focusRing(.capsule).accessibilityAddTraits(.isSelected)
                    } else {
                        Button(item.title) { picked = item.id }.buttonStyle(GlassPillStyle(small: true)).focusRing(.capsule)
                    }
                }
                if !rest.isEmpty {
                    Menu {
                        ForEach(rest) { item in Button(item.title) { picked = item.id } }
                    } label: {
                        Text(rest.first { $0.id == course?.id }?.title ?? "Another course")
                    }
                    .menuStyle(.borderlessButton)
                    .fixedSize()
                    .padding(.horizontal, Space.s + 2)
                    .frame(height: 24 * Preferences.shared.textSize.scale)
                    .background(Capsule().fill(Glass.fill))
                    .overlay(CapsuleLine().stroke(Glass.line, lineWidth: 1))
                }
            }
        }
        .scrollIndicators(.never)
    }

    private func departments(_ course: CourseResources) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Text("Filled: a book you chose")
                .font(.app(11.5))
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.bottom, Space.s)
            ForEach(Departments.ten, id: \.name) { department in
                let books = course.books.filter { book in book.usedAt.contains { $0.university == department.name } }
                Divider().opacity(0.5)
                HStack(alignment: .firstTextBaseline, spacing: Space.s) {
                    Text(department.short)
                        .font(.app(12.5, .semibold))
                        .foregroundStyle(books.isEmpty ? .secondary : .primary)
                        .frame(width: 76, alignment: .leading)
                    if books.isEmpty {
                        Text("None found").font(.app(12)).foregroundStyle(.tertiary)
                    } else {
                        VStack(alignment: .leading, spacing: Space.xs) {
                            let named = heading(books, department.name)
                            if !named.isEmpty {
                                Text(named).font(.app(11.5)).foregroundStyle(.secondary).lineLimit(1)
                            }
                            FlowLayout(spacing: Space.xs + 2) {
                                ForEach(books) { book in
                                    chip(book, department.name, tools.tint(course))
                                }
                            }
                        }
                    }
                }
                .padding(.vertical, Space.s)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card(padding: Space.m)
    }

    /// The course a department's books are cited from: the one most of them name. Each book's
    /// full note is in its tooltip.
    private func heading(_ books: [Resource], _ department: String) -> String {
        let labels = books.compactMap { book in book.usedAt.first { $0.university == department } }
            .filter { !$0.course.isEmpty }
            .map(\.label)
        let counts = Dictionary(labels.map { ($0, 1) }, uniquingKeysWith: +)
        return labels.first { counts[$0] == counts.values.max() } ?? ""
    }

    private func chip(_ book: Resource, _ department: String, _ tint: Color) -> some View {
        let citation = book.usedAt.first { $0.university == department }
        let author = book.author.split(whereSeparator: { $0 == "," || $0 == "&" }).first
            .map { $0.trimmingCharacters(in: .whitespaces) } ?? book.title
        return Button {
            if let url = citation?.url { openLink(url) }
        } label: {
            HStack(spacing: 3) {
                if book.chosen { Image(systemName: book.mark.symbol).font(.system(size: 9, weight: .bold)) }
                Text(author).lineLimit(1)
            }
            .font(.app(11.5, book.chosen ? .semibold : .regular))
            .foregroundStyle(book.chosen ? AnyShapeStyle(.white) : AnyShapeStyle(.primary))
            .padding(.horizontal, 8)
            .padding(.vertical, 3)
            .background(Capsule().fill(book.chosen ? AnyShapeStyle(tint.backing) : AnyShapeStyle(Glass.fill)))
            .contentShape(Capsule())
        }
        .buttonStyle(PressStyle())
        .focusRing(.capsule)
        .disabled(citation?.url.isEmpty ?? true)
        .help([book.name, citation?.course ?? "", "Click for the page that names it"]
            .filter { !$0.isEmpty }.joined(separator: ". "))
        .accessibilityLabel("\(book.name)\(book.chosen ? ", chosen" : "")")
    }

    private func ranking(_ course: CourseResources) -> some View {
        let ranked = course.books.sorted { $0.usedAt.count > $1.usedAt.count }
        let most = max(1, ranked.first?.usedAt.count ?? 1)
        return VStack(alignment: .leading, spacing: 0) {
            Text("Most assigned").font(.app(11.5)).foregroundStyle(.secondary).padding(.bottom, Space.s)
            ForEach(ranked) { book in
                Divider().opacity(0.5)
                HStack(spacing: Space.s) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(book.name).font(.app(12.5, book.chosen ? .semibold : .regular)).lineLimit(1).help(book.name)
                        HStack(spacing: Space.xs + 2) {
                            ProgressBar(value: Double(book.usedAt.count) / Double(most)).frame(width: 64, height: 4)
                            Text(book.usedAt.isEmpty ? "Not on a list found" : "\(book.usedAt.count) of 10")
                                .font(.app(11))
                                .foregroundStyle(.secondary)
                                .monospacedDigit()
                                .lineLimit(1)
                        }
                    }
                    Spacer(minLength: 0)
                    ChooseBox(resource: book, tint: tools.tint(course)) { tools.choose(book) }
                }
                .padding(.vertical, Space.s - 1)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card(padding: Space.m)
    }
}
