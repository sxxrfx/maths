import AppKit
import SwiftUI
import UniformTypeIdentifiers

/// Every course's books and lectures: which are chosen, which are on this Mac, and what is missing.
struct ResourcesPage: View, Equatable {
    let library: Library
    /// Subject ids in the store's order, for their colours.
    let subjects: [String]
    let store: Store
    /// Which of the five arrangements to show.
    var view = ResourceView.courses

    static func == (old: ResourcesPage, new: ResourcesPage) -> Bool {
        old.library == new.library && old.subjects == new.subjects && old.view == new.view
    }

    @Local private var open: Set<String>
    /// The course the Compare and By department views show.
    @Local private var picked: String?
    @Local private var search = ""
    @Local private var allLater = false
    @Local private var shelfFilter = ResourceShelf.Filter.chosen
    /// What the last filing did, shown in the footer.
    @Local private var status: String?
    @Local private var dropping = false

    /// Courses listed under "Later" before the rest are asked for.
    private static let laterShown = 3

    init(library: Library, subjects: [String], store: Store, view: ResourceView = .courses) {
        self.library = library
        self.subjects = subjects
        self.store = store
        self.view = view
        _open = Local(initialValue: Set([store.resourceCourse].compactMap { $0 }))
        _picked = Local(initialValue: store.resourceCourse)
    }

    private var searching: Bool { !search.trimmingCharacters(in: .whitespaces).isEmpty }

    private var tools: ResourceTools {
        ResourceTools(store: store, tint: tint, attach: pickFile) { course in
            // Back to the list of courses, with this one open and scrolled to.
            open.insert(course.id)
            store.resourceCourse = course.id
            Preferences.shared.resourceView = .courses
        }
    }

    var body: some View {
        let _ = Diagnostics.log("render resources")
        VStack(alignment: .leading, spacing: Space.m) {
            header
            // A search lists matching courses whichever view is picked.
            Group {
                switch searching ? .courses : view {
                case .courses: list
                case .checklist: ResourceChecklist(library: library, tools: tools)
                case .compare: ResourceCompare(library: library, tools: tools, picked: $picked)
                case .shelf: ResourceShelf(library: library, tools: tools, filter: shelfFilter)
                case .departments: ResourceDepartments(library: library, tools: tools, picked: $picked)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            footer
        }
        .padding(Space.l)
        .overlay {
            if dropping {
                RoundedRectangle(cornerRadius: Radius.card, style: .continuous)
                    .strokeBorder(Color.accentColor, style: StrokeStyle(lineWidth: 2, dash: [6, 4]))
                    .padding(Space.s)
                    .allowsHitTesting(false)
            }
        }
        .onDrop(of: [.fileURL], isTargeted: $dropping) { providers in
            Dropped.urls(providers) { file($0) }
            return true
        }
        .onAppear(perform: fileInbox)
    }

    // MARK: Parts

    private var list: some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: Space.s + 2) { content }
                    .padding(.bottom, Space.xs)
            }
            .scrollIndicators(.never)
            .onAppear {
                guard let course = store.resourceCourse else { return }
                store.resourceCourse = nil
                proxy.scrollTo(course, anchor: .top)
            }
        }
    }

    /// The five arrangements, as icons; the picked one is filled.
    private var switcher: some View {
        HStack(spacing: 2) {
            ForEach(ResourceView.allCases) { item in
                let on = item == view
                Button {
                    Preferences.shared.resourceView = item
                } label: {
                    Image(systemName: item.symbol)
                        .font(.app(12, .medium))
                        .foregroundStyle(on ? AnyShapeStyle(Color.white) : AnyShapeStyle(.secondary))
                        .frame(width: 30, height: 24)
                        .background(Capsule().fill(on ? Color.accentColor.opacity(0.85) : Color.clear))
                        .contentShape(Capsule())
                }
                .buttonStyle(PressStyle())
                .focusRing(.capsule)
                .help("\(item.title): \(item.blurb)")
                .accessibilityLabel("\(item.title) view")
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .padding(2)
        .background(Capsule().fill(Glass.fill))
        .overlay(CapsuleLine().stroke(Glass.line, lineWidth: 1))
    }

    private var header: some View {
        let summary = library.summary
        // The course list and the checklist open with a card for each of these books, so the counts
        // would say it twice.
        let cardsShown = (view == .courses || view == .checklist) && !searching
        // The shelf's filters carry their own counts, over every book rather than the chosen ones.
        let shelf = view == .shelf && !searching
        return HStack(spacing: Space.s) {
            if shelf {
                ResourceShelf.filters(library, picked: $shelfFilter)
            } else {
                Chip(symbol: "checkmark.circle.fill", text: "\(summary.have) on this Mac", tint: Palette.ok)
                Chip(symbol: "globe", text: "\(summary.online) online", tint: Palette.info)
            }
            if summary.missing > 0 && !cardsShown && !shelf {
                Chip(symbol: "exclamationmark.triangle.fill", text: "\(summary.missing) missing", tint: Palette.bad)
            }
            if summary.soon > 0 && !cardsShown && !shelf {
                Chip(symbol: "clock.fill", text: "\(summary.soon) to get soon", tint: Palette.warn)
            }
            Spacer(minLength: Space.s)
            switcher
            HStack(spacing: Space.xs + 2) {
                Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
                TextField("Find a book or course", text: $search)
                    .textFieldStyle(.plain)
                    // A plain field's placeholder is not spoken as its name.
                    .accessibilityLabel("Find a book or course")
                if !search.isEmpty {
                    Button {
                        search = ""
                    } label: {
                        Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary)
                    }
                    .buttonStyle(PressStyle())
                    .focusRing()
                    .accessibilityLabel("Clear the search")
                }
            }
            .font(.app(12.5))
            .padding(.horizontal, Space.s + 2)
            .frame(width: 190, height: 28)
            .background(Capsule().fill(Glass.fill))
            .overlay(CapsuleLine().stroke(Glass.line, lineWidth: 1))
        }
    }

    @ViewBuilder private var content: some View {
        let words = search.trimmingCharacters(in: .whitespaces).lowercased()
        if !words.isEmpty {
            let found = matches(words)
            if found.isEmpty {
                EmptyNote("No book or course matches “\(search)”.").padding(.top, Space.s)
            }
            ForEach(found, id: \.course.id) { match in
                card(match.course, showing: match.resources, expanded: true, canToggle: false)
            }
        } else {
            ForEach(library.problems) { problem in
                ProblemCard(problem: problem, resource: resource(problem.resourceId)) {
                    if let resource = resource(problem.resourceId) {
                        pickFile(for: resource)
                    } else {
                        open.insert(problem.courseId)
                    }
                }
            }
            group("Studying now", courses("now"))
            group("Up next", courses("next"))
            laterGroup
            group("Finished", courses("done"))
        }
    }

    @ViewBuilder private func group(_ title: String, _ list: [CourseResources]) -> some View {
        if !list.isEmpty {
            heading(title, count: list.count)
            ForEach(list) { card($0, showing: $0.resources, expanded: open.contains($0.id), canToggle: true) }
        }
    }

    @ViewBuilder private var laterGroup: some View {
        let later = courses("later")
        let shown = allLater ? later : Array(later.prefix(Self.laterShown))
        if !later.isEmpty {
            heading("Later", count: later.count)
            ForEach(shown) { card($0, showing: $0.resources, expanded: open.contains($0.id), canToggle: true) }
            if shown.count < later.count {
                Button {
                    allLater = true
                } label: {
                    Label("\(later.count - shown.count) more", systemImage: "chevron.down")
                }
                .buttonStyle(GlassPillStyle(small: true))
                .focusRing(.capsule)
            }
        }
    }

    private func heading(_ title: String, count: Int) -> some View {
        SectionHeader(title)
            .padding(.top, Space.s)
            .padding(.horizontal, Space.xs)
    }

    private func card(_ course: CourseResources, showing resources: [Resource], expanded: Bool, canToggle: Bool) -> some View {
        CourseCard(
            course: course, resources: resources, expanded: expanded, tint: tint(course), store: store,
            toggle: canToggle
                ? {
                    withAnimation(Motion.quick) {
                        if open.contains(course.id) { open.remove(course.id) } else { open.insert(course.id) }
                    }
                }
                : nil,
            attach: pickFile
        )
        .id(course.id)
    }

    private var footer: some View {
        HStack(spacing: Space.s) {
            if let status {
                Text(status).foregroundStyle(.secondary).lineLimit(1).help(status)
            }
            Spacer(minLength: Space.s)
            Button("File new books") { file([]) }
                .buttonStyle(GlassPillStyle(small: true))
                .focusRing(.capsule)
                .help("Matches the files in the resources folder to their books")
            Button("Open folder") { Folders.open(library.inbox) }
                .buttonStyle(GlassPillStyle(small: true))
                .focusRing(.capsule)
                .help("Shows the inbox in Finder. Each course has its own folder beside it")
        }
        .font(.app(12))
    }

    // MARK: Data

    private func courses(_ status: String) -> [CourseResources] {
        library.courses.filter { $0.status == status }
    }

    private func resource(_ id: Int?) -> Resource? {
        guard let id else { return nil }
        for course in library.courses {
            if let found = course.resources.first(where: { $0.id == id }) { return found }
        }
        return nil
    }

    /// Courses whose title matches keep every resource; the others keep the resources that match.
    private func matches(_ words: String) -> [(course: CourseResources, resources: [Resource])] {
        library.courses.compactMap { course in
            if course.title.lowercased().contains(words) { return (course, course.resources) }
            let found = course.resources.filter { $0.name.lowercased().contains(words) }
            return found.isEmpty ? nil : (course, found)
        }
    }

    /// A course being studied has its subject's colour; the others have their strand's.
    private func tint(_ course: CourseResources) -> Color {
        if let subject = course.subjectId, let index = subjects.firstIndex(of: subject) { return Tint.color(index) }
        return Strand(rawValue: course.strand)?.tint ?? .gray
    }

    // MARK: Actions

    private func pickFile(for resource: Resource) {
        let panel = NSOpenPanel()
        panel.message = "Choose the file for \(resource.name)"
        panel.prompt = "Add"
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        // A test run starts the chooser in a known folder.
        if let start = ProcessInfo.processInfo.environment["MATHS_BAR_PICK_DIR"] {
            panel.directoryURL = URL(fileURLWithPath: start, isDirectory: true)
        }
        NSApp.activate(ignoringOtherApps: true)
        panel.begin { response in
            guard response == .OK, let url = panel.url else { return }
            store.attach(url, to: resource.id)
        }
    }

    /// Files anything waiting in the inbox when the page comes up.
    private func fileInbox() {
        guard store.live else { return }
        let waiting = (try? FileManager.default.contentsOfDirectory(atPath: library.inbox)) ?? []
        if waiting.contains(where: { !$0.hasPrefix(".") }) { file([]) }
    }

    /// Copies the given files into the inbox, then has every file there matched to its book.
    private func file(_ files: [URL]) {
        struct Outcome: Decodable {
            struct Attached: Decodable {
                var book: String
            }
            var attached: [Attached]
            var unmatched: [String]
        }
        store.fileAway(files) { text in
            guard case .success(let outcome) = CLI.decode(Outcome.self, from: Data(text.utf8)) else { return }
            var parts: [String] = []
            if let first = outcome.attached.first {
                let more = outcome.attached.count - 1
                parts.append("Filed \(first.book)" + (more > 0 ? " and \(more) more." : "."))
            }
            if let first = outcome.unmatched.first {
                // The scan covers the whole resources folder, so name the file instead of a place.
                let name = URL(fileURLWithPath: first).lastPathComponent
                let more = outcome.unmatched.count - 1
                parts.append(
                    "\u{201C}\(name)\u{201D}" + (more > 0 ? " and \(more) more match" : " matches")
                        + " no book. Drop \(more > 0 ? "each" : "it") on its book.")
            }
            status = parts.isEmpty ? "Nothing new to file." : parts.joined(separator: " ")
        }
    }
}

/// Reads the file URLs out of a drop.
private enum Dropped {
    static func urls(_ providers: [NSItemProvider], then: @escaping ([URL]) -> Void) {
        let group = DispatchGroup()
        var urls: [URL] = []
        for provider in providers where provider.canLoadObject(ofClass: URL.self) {
            group.enter()
            _ = provider.loadObject(ofClass: URL.self) { url, _ in
                DispatchQueue.main.async {
                    if let url, url.isFileURL { urls.append(url) }
                    group.leave()
                }
            }
        }
        group.notify(queue: .main) { if !urls.isEmpty { then(urls) } }
    }
}

private enum Folders {
    /// Shows a folder in Finder, making it first if it is not there yet.
    static func open(_ path: String) {
        let url = URL(fileURLWithPath: path)
        try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        NSWorkspace.shared.open(url)
    }
}

/// A book that is needed and not here, with the button that settles it.
private struct ProblemCard: View {
    let problem: ResourceProblem
    let resource: Resource?
    let settle: () -> Void

    var body: some View {
        let soon = problem.level == "soon"
        let tint = soon ? Palette.warn : Palette.bad
        HStack(spacing: Space.s + 2) {
            IconTile(symbol: soon ? "clock.fill" : "exclamationmark.triangle.fill", tint: tint, size: soon ? 24 : 30)
            if soon {
                // Not urgent, so one line: the book, then why it is listed.
                (Text(resource?.name ?? problem.text).font(.app(13, .semibold))
                    + Text("  \(detail)").font(.app(12)).foregroundColor(.secondary))
                    .lineLimit(1)
            } else {
                VStack(alignment: .leading, spacing: 1) {
                    Text(resource?.name ?? problem.text).font(.app(13.5, .semibold)).lineLimit(1)
                    Text(detail).font(.app(12)).foregroundStyle(.secondary).lineLimit(1)
                }
            }
            Spacer(minLength: Space.s)
            if resource != nil {
                Button(action: settle) { Label("Add file", systemImage: "plus") }
                    .buttonStyle(PillStyle(tint: tint, small: true))
                    .focusRing(.capsule)
                    .help("Choose the PDF or EPUB. A copy is filed under the course")
                    .accessibilityLabel("Add a file for \(resource?.name ?? problem.text)")
            } else {
                Button("Show", action: settle).buttonStyle(PillStyle(tint: tint, small: true)).focusRing(.capsule)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card(padding: soon ? Space.s : Space.s + 2, tint: tint)
    }

    private var detail: String {
        guard let resource else { return problem.courseTitle }
        if resource.state == "lost" { return "File moved or deleted, for \(problem.courseTitle)" }
        return problem.level == "soon" ? "For \(problem.courseTitle)" : "Needed now, for \(problem.courseTitle)"
    }
}

private struct CourseCard: View {
    let course: CourseResources
    /// The resources to list; a search narrows them.
    let resources: [Resource]
    let expanded: Bool
    let tint: Color
    let store: Store
    /// Nil when the card cannot be closed, as in search results.
    let toggle: (() -> Void)?
    let attach: (Resource) -> Void

    private var chosen: [Resource] { resources.filter(\.chosen) }
    private var otherBooks: [Resource] { resources.filter { !$0.chosen && $0.isBook } }
    private var otherLectures: [Resource] { resources.filter { !$0.chosen && !$0.isBook } }
    private var blocking: Int { course.checks.filter { !$0.ok && $0.level == "warn" }.count }

    var body: some View {
        VStack(alignment: .leading, spacing: Space.s + 2) {
            heading
            if resources.isEmpty {
                EmptyNote("No books listed yet. Add one with `maths resource add \(course.id)`.")
            }
            ForEach(chosen) { row($0) }
            if expanded {
                if !otherBooks.isEmpty {
                    label(chosen.contains(where: \.isBook) ? "Other books" : "Books")
                    ForEach(otherBooks) { row($0) }
                }
                if !otherLectures.isEmpty {
                    label("Lectures and notes")
                    ForEach(otherLectures) { row($0) }
                }
                if !course.checks.isEmpty {
                    label("Ready to study")
                    checks
                }
                actions
            } else if !otherBooks.isEmpty || !otherLectures.isEmpty {
                Button {
                    toggle?()
                } label: {
                    Label(others, systemImage: "plus")
                        .font(.app(12, .medium))
                        .foregroundStyle(.secondary)
                        .contentShape(Rectangle())
                }
                .buttonStyle(PressStyle())
                .focusRing()
                .padding(.leading, 36)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card(padding: Space.m)
    }

    private var heading: some View {
        Button {
            toggle?()
        } label: {
            HStack(spacing: Space.s) {
                Circle().fill(tint).frame(width: 8, height: 8)
                Text(course.title).font(.app(14.5, .semibold)).lineLimit(1)
                if blocking > 0 {
                    Chip(symbol: "exclamationmark.triangle.fill", text: "\(blocking) to sort out", tint: Palette.bad)
                }
                Spacer(minLength: Space.s)
                if toggle != nil {
                    Image(systemName: "chevron.right")
                        .font(.app(10.5, .semibold))
                        .foregroundStyle(.tertiary)
                        .rotationEffect(.degrees(expanded ? 90 : 0))
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(PressStyle())
        .focusRing()
        .disabled(toggle == nil)
        .accessibilityLabel("\(course.title), \(summary)")
        .accessibilityHint(expanded ? "Hides the other choices" : "Shows every choice")
    }

    /// `2 of 7 books chosen, 1 lecture series`, counted over the whole course.
    private var summary: String {
        let books = course.resources.filter(\.isBook)
        let lectures = course.resources.count - books.count
        let chosen = books.filter(\.chosen).count
        return "\(chosen) of \(books.count) book\(books.count == 1 ? "" : "s") chosen"
            + (lectures > 0 ? ", \(lectures) lecture series" : "")
    }

    private var others: String {
        var parts: [String] = []
        if !otherBooks.isEmpty { parts.append("\(otherBooks.count) other book\(otherBooks.count == 1 ? "" : "s")") }
        if !otherLectures.isEmpty { parts.append("\(otherLectures.count) lecture series") }
        return parts.joined(separator: " and ")
    }

    private func label(_ text: String) -> some View {
        Text(text)
            .font(.app(12, .semibold))
            .foregroundStyle(.secondary)
            .padding(.top, Space.xs)
    }

    private func row(_ resource: Resource) -> some View {
        ResourceRow(
            resource: resource, studied: course.status == "now" && course.subjectId != nil, detailed: expanded,
            tint: tint, store: store, attach: { attach(resource) })
    }

    private var checks: some View {
        FlowLayout(spacing: Space.s) {
            ForEach(course.checks) { check in
                HStack(spacing: Space.xs) {
                    Image(systemName: check.ok ? "checkmark.circle.fill" : check.level == "warn" ? "exclamationmark.triangle.fill" : "circle.dashed")
                        .foregroundStyle(check.ok ? Palette.ok : check.level == "warn" ? Palette.bad : Color.secondary)
                    Text(check.text).foregroundStyle(check.ok ? .primary : .secondary)
                }
                .font(.app(12))
                .padding(.trailing, Space.s)
            }
        }
    }

    private var actions: some View {
        HStack(spacing: Space.s) {
            Button("Open folder") { Folders.open(course.folder) }
                .buttonStyle(GlassPillStyle(small: true))
                .focusRing(.capsule)
                .help("Shows this course's files in Finder")
            if let subject = course.subjectId, course.status == "now" {
                Button("Course page") { store.tab = .subject(subject) }
                    .buttonStyle(GlassPillStyle(small: true))
                    .focusRing(.capsule)
            }
        }
        .padding(.top, Space.xs)
    }
}

/// One book or lecture series: what it is, who assigns it, and the buttons that act on it.
private struct ResourceRow: View {
    let resource: Resource
    /// The course is being studied, so its plan book cannot be swapped here.
    let studied: Bool
    let detailed: Bool
    let tint: Color
    let store: Store
    let attach: () -> Void

    @Local private var targeted = false

    private var absent: Bool { resource.absent }
    private var id: String { String(resource.id) }

    var body: some View {
        HStack(alignment: .top, spacing: Space.s + 2) {
            IconTile(symbol: mark.symbol, tint: mark.tint, size: 26)
                .help(mark.help)
                .accessibilityHidden(false)
                .accessibilityLabel(mark.help)
            VStack(alignment: .leading, spacing: 3) {
                title
                FlowLayout(spacing: Space.xs + 2) { meta }
                if detailed, !resource.why.isEmpty {
                    Text(resource.why)
                        .font(.app(12))
                        .foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            HStack(spacing: Space.xs + 2) { buttons }
        }
        .padding(Space.xs)
        .background(
            RoundedRectangle(cornerRadius: Radius.control, style: .continuous)
                .fill(Color.accentColor.opacity(targeted ? 0.2 : 0)))
        .padding(-Space.xs)
        .contentShape(Rectangle())
        .contextMenu { menu }
        .onDrop(of: [.fileURL], isTargeted: $targeted) { providers in
            Dropped.urls(providers) { urls in
                if let first = urls.first { store.attach(first, to: resource.id) }
            }
            return true
        }
    }

    private var title: some View {
        let edition = resource.isBook
            ? resource.edition.split(separator: "(").first.map { $0.trimmingCharacters(in: .whitespaces) } ?? ""
            : ""
        return (Text(resource.name).font(.app(13, resource.chosen ? .semibold : .regular))
            + Text(edition.isEmpty ? "" : "  \(edition)").font(.app(11.5)).foregroundColor(.secondary))
            .lineLimit(detailed ? 2 : 1)
            .multilineTextAlignment(.leading)
            .fixedSize(horizontal: false, vertical: true)
    }

    @ViewBuilder private var meta: some View {
        if resource.plan {
            Text("Plan book").font(.app(11.5, .medium)).foregroundStyle(tint.lifted)
        }
        if let level = resource.level { LevelMark(level: level) }
        if resource.use == "problems" || resource.use == "reference" {
            Text(resource.use == "problems" ? "Problem book" : "Reference").font(.app(11.5)).foregroundStyle(.secondary)
        }
        if resource.isBook, resource.state == "online" {
            Text("Free online").font(.app(11.5, .medium)).foregroundStyle(Palette.info.lifted)
        }
        if !resource.usedAt.isEmpty {
            Image(systemName: "building.columns")
                .font(.app(11))
                .foregroundStyle(.tertiary)
                .help("Assigned at")
                .accessibilityLabel("Assigned at")
            ForEach(resource.usedAt) { DepartmentChip(citation: $0) }
        }
    }

    @ViewBuilder private var buttons: some View {
        if resource.state == "have", let file = resource.file {
            round("arrow.up.forward.square", "Open the file") { NSWorkspace.shared.open(URL(fileURLWithPath: file)) }
        } else if let url = resource.url, !url.isEmpty {
            round("link", resource.isBook ? "Open the free copy" : "Open it in the browser") { openLink(url) }
        }
        if resource.chosen, absent {
            if let warning = resource.warning {
                Button(action: attach) { Label("Add file", systemImage: "plus") }
                    .buttonStyle(PillStyle(tint: warning == "soon" ? Palette.warn : Palette.bad, small: true))
                    .focusRing(.capsule)
                    .help(addHelp)
                    .accessibilityLabel("Add a file for \(resource.name)")
            } else {
                Button(action: attach) { Label("Add file", systemImage: "plus") }
                    .buttonStyle(GlassPillStyle(small: true))
                    .focusRing(.capsule)
                    .help(addHelp)
                    .accessibilityLabel("Add a file for \(resource.name)")
            }
        }
        if !resource.chosen {
            Button("Choose") { store.perform(["resource", "choose", id]) }
                .buttonStyle(GlassPillStyle(small: true))
                .focusRing(.capsule)
                .help("Adds this to what you use for the course")
                .accessibilityLabel("Choose \(resource.name)")
        } else if !resource.plan, detailed || !absent {
            Button {
                store.perform(["resource", "drop", id])
            } label: {
                Label("Chosen", systemImage: "checkmark")
            }
            .buttonStyle(PillStyle(tint: Palette.ok, small: true))
            .focusRing(.capsule)
            .help("You use this. Click to stop using it")
            .accessibilityLabel("\(resource.name), chosen. Stop using it")
        }
    }

    private var addHelp: String { "Choose the PDF or EPUB. A copy is filed under the course" }

    @ViewBuilder private var menu: some View {
        if let file = resource.file, resource.state == "have" {
            Button("Open the file") { NSWorkspace.shared.open(URL(fileURLWithPath: file)) }
            Button("Show in Finder") {
                NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: file)])
            }
        }
        if let url = resource.url, !url.isEmpty {
            Button("Open the link") { openLink(url) }
        }
        Divider()
        Button(resource.file == nil ? "Add a file…" : "Replace the file…", action: attach)
        if resource.file != nil, !(studied && resource.plan) {
            Button("Forget the file") { store.perform(["resource", "file", id]) }
        }
        Divider()
        if !resource.chosen {
            Button("Choose") { store.perform(["resource", "choose", id]) }
        } else if !resource.plan {
            Button("Stop using it") { store.perform(["resource", "drop", id]) }
        }
        if resource.isBook, !resource.plan, !studied {
            Button("Follow this book in the plan") { store.perform(["resource", "follow", id]) }
        }
        Button("Copy the title") {
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(resource.name, forType: .string)
        }
    }

    private func round(_ symbol: String, _ help: String, action: @escaping () -> Void) -> some View {
        let side = 26 * Preferences.shared.textSize.scale
        return Button(action: action) {
            Image(systemName: symbol)
                .font(.app(12, .medium))
                .frame(width: side, height: side)
                .background(Circle().fill(Glass.fill))
                .overlay(Circle().strokeBorder(Glass.line))
                .contentShape(Circle())
        }
        .buttonStyle(PressStyle())
        .focusRing(.circle)
        .help(help)
        .accessibilityLabel(help)
    }

    private var mark: (symbol: String, tint: Color, help: String) { resource.mark }
}

/// How hard a book is, as one to three bars with the word beside them.
private struct LevelMark: View {
    let level: String

    var body: some View {
        let filled = level == "gentle" ? 1 : level == "standard" ? 2 : 3
        HStack(spacing: Space.xs) {
            HStack(alignment: .bottom, spacing: 2) {
                ForEach(0..<3, id: \.self) { index in
                    RoundedRectangle(cornerRadius: 1, style: .continuous)
                        .fill(Color.primary.opacity(index < filled ? 0.7 : 0.18))
                        .frame(width: 3, height: CGFloat(5 + index * 2))
                }
            }
            Text(level.capitalized).font(.app(11.5)).foregroundStyle(.secondary)
        }
        .help(help)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(level.capitalized) level")
    }

    private var help: String {
        switch level {
        case "gentle": "Gentle: assumes little and explains every step"
        case "standard": "Standard: the usual level for the course"
        default: "Demanding: terse, with hard problems"
        }
    }
}

/// A department that assigns the book; a click opens the course page it was found on.
private struct DepartmentChip: View {
    let citation: Citation

    var body: some View {
        if citation.url.isEmpty {
            name.help(help)
        } else {
            Button {
                openLink(citation.url)
            } label: {
                name
            }
            .buttonStyle(PressStyle())
            .focusRing()
            .help(help + ". Click for the course page")
        }
    }

    private var name: some View {
        Text(short)
            .font(.app(11, .medium))
            .foregroundStyle(.secondary)
            .padding(.horizontal, 6)
            .padding(.vertical, 1.5)
            .background(Capsule().fill(Glass.fill))
            .contentShape(Capsule())
    }

    private var short: String {
        citation.university
            .replacingOccurrences(of: "University of ", with: "")
            .replacingOccurrences(of: "UC ", with: "")
            .replacingOccurrences(of: " Zurich", with: "")
    }

    private var help: String {
        citation.course.isEmpty ? citation.university : "\(citation.university), \(citation.course)"
    }
}
