import SwiftUI

/// Lists what `maths setup` will open, then runs it. Drawn over the panel.
struct SetupSheetView: View {
    let sheet: Store.SetupSheet
    let subjects: [SubjectProgress]
    let store: Store
    @ObservedObject var prefs: Preferences

    var body: some View {
        ZStack {
            Color.black.opacity(0.35)
                .contentShape(Rectangle())
                .onTapGesture { if !sheet.running { store.setup = nil } }
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: Space.m) {
                header
                if let plan = sheet.plan {
                    content(plan)
                } else if sheet.error == nil {
                    Text("Reading the plan").font(.app(13)).foregroundStyle(.secondary)
                }
                if let error = sheet.error {
                    Text(error)
                        .font(.app(12))
                        .foregroundStyle(Color.red.lifted)
                        .fixedSize(horizontal: false, vertical: true)
                        .textSelection(.enabled)
                }
                buttons
            }
            .padding(Space.xl)
            .frame(width: 600)
            .background(RoundedRectangle(cornerRadius: 16, style: .continuous).fill(Theme.sheet))
            .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).strokeBorder(Color.primary.opacity(0.12)))
            .shadow(color: .black.opacity(0.3), radius: 24, y: 8)
            .accessibilityAddTraits(.isModal)
        }
    }

    private var title: String {
        if let id = sheet.subject {
            return "Set up \(subjects.first { $0.id == id }?.name ?? id)"
        }
        guard let plan = sheet.plan else { return "Set up" }
        return plan.isToday ? "Set up today" : "Set up \(plan.weekday)"
    }

    private var subtitle: String? {
        switch prefs.setupLayout {
        case .desktops: "Each window gets its own desktop and fills the screen"
        case .left, .right: "The tutor and the browser share the screen"
        case .none: nil
        }
    }

    private var header: some View {
        HStack(spacing: Space.m) {
            Image(systemName: prefs.setupLayout.symbol)
                .font(.app(15, .semibold))
                .foregroundStyle(Theme.onAccent)
                .frame(width: 34, height: 34)
                .background(Circle().fill(Theme.accent.gradient))
            VStack(alignment: .leading, spacing: 1) {
                Text(title).font(.app(17, .semibold))
                if let subtitle {
                    Text(subtitle).font(.app(12)).foregroundStyle(.secondary)
                }
            }
            Spacer()
        }
    }

    @ViewBuilder private func content(_ plan: SetupPlan) -> some View {
        HStack(alignment: .top, spacing: Space.l) {
            VStack(alignment: .leading, spacing: Space.m) {
                if plan.subjects.isEmpty {
                    Text("No subject is planned for this day.").font(.app(13)).foregroundStyle(.secondary)
                }
                ForEach(plan.subjects) { subject in
                    self.subject(subject, focus: subject.id == plan.focus)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            VStack(alignment: .leading, spacing: Space.s) {
                DeskPicture(
                    layout: prefs.setupLayout, tutor: prefs.setupThread, video: prefs.setupVideos > 0,
                    book: prefs.setupBooks)
                Text(arrangement(plan)).font(.app(11.5)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            .frame(width: 210)
        }
        let failed = plan.steps.filter { !$0.ok }
        if !failed.isEmpty {
            VStack(alignment: .leading, spacing: Space.xs) {
                ForEach(failed, id: \.step) { step in
                    Label(step.detail, systemImage: "exclamationmark.triangle.fill")
                        .font(.app(12))
                        .foregroundStyle(Color.red.lifted)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }

    private func arrangement(_ plan: SetupPlan) -> String {
        var parts: [String] = []
        switch (prefs.setupLayout, prefs.setupThread) {
        case (.desktops, _):
            if let count = plan.desktops, count < 3 {
                parts.append("Only \(count) desktop\(count == 1 ? "" : "s"), so the last windows share one. Add desktops in Mission Control.")
            }
            if prefs.setupThread { parts.append("Ends on Desktop 1.") }
        case (.none, _): parts.append("Windows stay where they open.")
        case (_, false): parts.append("The browser fills the screen.")
        case (_, true): break
        }
        if plan.browser == "Ardia", let profile = plan.profile {
            parts.append("Video and book open in Ardia, \(profile) profile.")
        } else if let browser = plan.browser {
            parts.append("Pages open in \(browser).")
        }
        if prefs.setupHide { parts.append("Other apps hidden.") }
        if prefs.setupPrompt { parts.append("Opening message copied.") }
        return parts.joined(separator: " ")
    }

    private func subject(_ subject: SetupSubject, focus: Bool) -> some View {
        let index = subjects.firstIndex { $0.id == subject.id }
        return VStack(alignment: .leading, spacing: Space.xs) {
            HStack(spacing: Space.s) {
                Circle().fill(Tint.color(index)).frame(width: 9, height: 9)
                Text(subject.name).font(.app(14, .semibold))
                if subject.done { Chip(symbol: "checkmark", text: "Completed", tint: .green) }
                Spacer(minLength: Space.s)
                if sheet.subject == nil, (sheet.plan?.subjects.count ?? 0) > 1 {
                    Button("Only this") { store.planSetup(subject: subject.id) }
                        .buttonStyle(.link)
                        .font(.app(12))
                        .disabled(sheet.running)
                        .accessibilityLabel("Set up \(subject.name) only")
                }
            }
            Text(subject.unit.map { "\($0.label)  \($0.title)" } ?? "All sections finished")
                .font(.app(12.5))
                .foregroundStyle(.secondary)
                .lineLimit(1)
            if focus, prefs.setupThread {
                line(
                    "bubble.left.and.bubble.right.fill",
                    subject.thread == nil ? "No tutor thread linked" : "Tutor thread",
                    missing: subject.thread == nil, desktop: 1)
            }
            if prefs.setupBooks {
                line("book.fill", bookText(subject), missing: subject.bookUrl == nil && subject.bookApp == nil, desktop: 3)
            }
            ForEach(subject.videos) { video in
                line("play.rectangle.fill", video.title, missing: false, desktop: 2)
            }
        }
    }

    private func bookText(_ subject: SetupSubject) -> String {
        if subject.bookApp != nil { return subject.book }
        guard subject.bookUrl != nil else { return "No book file yet" }
        if let page = subject.unit?.page { return "\(subject.book), page \(page)" }
        return subject.book
    }

    /// One window set up opens, with the desktop it goes to when each has its own.
    private func line(_ symbol: String, _ text: String, missing: Bool, desktop: Int) -> some View {
        HStack(spacing: Space.s) {
            Image(systemName: missing ? "exclamationmark.circle" : symbol)
                .frame(width: 18)
                .foregroundStyle(missing ? Color.orange.lifted : Color.secondary)
            Text(text).lineLimit(1).foregroundStyle(missing ? Color.orange.lifted : Color.primary)
            if prefs.setupLayout == .desktops, !missing {
                Spacer(minLength: Space.xs)
                Text("Desktop \(desktop)")
                    .font(.app(10.5, .medium))
                    .foregroundStyle(.secondary)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 1)
                    .background(Capsule().fill(Color.primary.opacity(0.07)))
                    .fixedSize()
            }
        }
        .font(.app(12.5))
    }

    private var openTitle: String {
        switch prefs.setupLayout {
        case .desktops: "Open on desktops"
        case .left, .right: "Open and arrange"
        case .none: "Open"
        }
    }

    private var buttons: some View {
        HStack(spacing: Space.s) {
            if sheet.subject != nil, sheet.plan != nil, !sheet.running {
                Button("All of the day") { store.planSetup(subject: nil) }
            }
            Spacer(minLength: Space.s)
            if sheet.running {
                Text("Opening").font(.app(12)).foregroundStyle(.secondary)
            }
            Button(sheet.plan?.steps.isEmpty == false ? "Close" : "Cancel") { store.setup = nil }
                .buttonStyle(GlassPillStyle())
                .focusRing(.capsule)
                .keyboardShortcut(.cancelAction)
                .disabled(sheet.running)
            Button(openTitle) { store.startSetup() }
                .buttonStyle(PillStyle())
                .focusRing(.capsule)
                .keyboardShortcut(.defaultAction)
                .disabled(sheet.running || sheet.plan == nil || sheet.plan?.subjects.isEmpty == true)
        }
    }
}

/// A small picture of the screen after set up: which desktop, or which half, each window takes.
struct DeskPicture: View {
    let layout: SetupLayout
    /// Each is false when set up does not open it, so its desktop is drawn empty.
    var tutor = true
    var video = true
    var book = true

    var body: some View {
        Group {
            if layout == .desktops { desktops } else { screen }
        }
        .accessibilityHidden(true)
    }

    /// Desktops 1, 2 and 3 as Mission Control shows them, each filled by one window.
    private var desktops: some View {
        HStack(alignment: .top, spacing: 6) {
            desktop(1, Item(name: "T3 Code", symbol: "bubble.left.and.bubble.right.fill", tint: .purple), on: tutor)
            desktop(2, Item(name: "Video", symbol: "play.rectangle.fill", tint: .red), on: video)
            desktop(3, Item(name: "Book", symbol: "book.fill", tint: .orange), on: book)
        }
    }

    private struct Item {
        let name: String
        let symbol: String
        let tint: Color
    }

    private func desktop(_ number: Int, _ item: Item, on: Bool) -> some View {
        let shape = RoundedRectangle(cornerRadius: 6, style: .continuous)
        return VStack(spacing: 4) {
            VStack(spacing: 0) {
                // The menu bar.
                Rectangle().fill(Color.primary.opacity(0.14)).frame(height: 3)
                if on {
                    window(item).padding(2.5)
                } else {
                    Text("Off")
                        .font(.app(9.5, .medium))
                        .foregroundStyle(.tertiary)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            .background(Color.primary.opacity(0.08))
            .clipShape(shape)
            .overlay(shape.strokeBorder(Color.primary.opacity(on ? 0.15 : 0.08), style: StrokeStyle(lineWidth: 1, dash: on ? [] : [3, 2])))
            .aspectRatio(1.55, contentMode: .fit)
            Text("Desktop \(number)")
                .font(.app(10, .medium))
                .foregroundStyle(on ? .secondary : .tertiary)
                .lineLimit(1)
                .minimumScaleFactor(0.8)
        }
        .frame(maxWidth: .infinity)
    }

    private func window(_ item: Item) -> some View {
        let shape = RoundedRectangle(cornerRadius: 4, style: .continuous)
        return shape
            .fill(item.tint.opacity(0.3))
            .overlay(shape.strokeBorder(item.tint.opacity(0.7)))
            .overlay(
                VStack(spacing: 1) {
                    Image(systemName: item.symbol).font(.app(11, .semibold)).foregroundStyle(item.tint)
                    Text(item.name).font(.app(9.5, .medium)).lineLimit(1).minimumScaleFactor(0.6)
                }
                .padding(2))
    }

    /// One desktop: the tutor and the browser side by side, or wherever they open.
    private var screen: some View {
        let screen = RoundedRectangle(cornerRadius: 8, style: .continuous)
        let tutorWindow = Item(name: "T3 Code", symbol: "bubble.left.and.bubble.right.fill", tint: .purple)
        let browser = Item(name: "Video and book", symbol: "play.rectangle.fill", tint: .blue)
        return ZStack {
            screen.fill(Color.primary.opacity(0.08))
            if layout == .none {
                if tutor { window(tutorWindow).frame(width: 84, height: 54).offset(x: -22, y: -8) }
                window(browser).frame(width: 84, height: 54).offset(x: tutor ? 22 : 0, y: tutor ? 10 : 0)
            } else {
                HStack(spacing: 4) {
                    if tutor, layout == .left { window(tutorWindow) }
                    window(browser)
                    if tutor, layout == .right { window(tutorWindow) }
                }
                .padding(6)
            }
        }
        .frame(height: 100)
        .overlay(screen.strokeBorder(Color.primary.opacity(0.15)))
    }
}
