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
                        .foregroundStyle(.red)
                        .fixedSize(horizontal: false, vertical: true)
                        .textSelection(.enabled)
                }
                buttons
            }
            .padding(Space.xl)
            .frame(width: 600)
            .background(RoundedRectangle(cornerRadius: 16, style: .continuous).fill(.regularMaterial))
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

    private var header: some View {
        HStack(spacing: Space.m) {
            Image(systemName: "rectangle.split.2x1.fill")
                .font(.app(16))
                .foregroundStyle(.white)
                .frame(width: 34, height: 34)
                .background(Circle().fill(Color.accentColor.gradient))
            VStack(alignment: .leading, spacing: 1) {
                Text(title).font(.app(17, .semibold))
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
                DeskPicture(side: prefs.setupSide, tutor: prefs.setupThread)
                Text(arrangement).font(.app(11.5)).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            .frame(width: 170)
        }
        let failed = plan.steps.filter { !$0.ok }
        if !failed.isEmpty {
            VStack(alignment: .leading, spacing: Space.xs) {
                ForEach(failed, id: \.step) { step in
                    Label(step.detail, systemImage: "exclamationmark.triangle.fill")
                        .font(.app(12))
                        .foregroundStyle(.red)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }

    private var arrangement: String {
        var parts: [String] = []
        switch (prefs.setupSide, prefs.setupThread) {
        case (.none, _): parts.append("Windows stay where they open.")
        case (_, false): parts.append("The browser fills the screen.")
        case (_, true): break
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
                    missing: subject.thread == nil)
            }
            if prefs.setupBooks {
                line("book.fill", bookText(subject), missing: subject.bookUrl == nil && subject.bookApp == nil)
            }
            ForEach(subject.videos) { video in
                line("play.rectangle.fill", video.title, missing: false)
            }
        }
    }

    private func bookText(_ subject: SetupSubject) -> String {
        if subject.bookApp != nil { return subject.book }
        guard subject.bookUrl != nil else { return "No book file yet" }
        if let page = subject.unit?.page { return "\(subject.book), page \(page)" }
        return subject.book
    }

    private func line(_ symbol: String, _ text: String, missing: Bool) -> some View {
        HStack(spacing: Space.s) {
            Image(systemName: missing ? "exclamationmark.circle" : symbol)
                .frame(width: 18)
                .foregroundStyle(missing ? Color.orange : Color.secondary)
            Text(text).lineLimit(1).foregroundStyle(missing ? Color.orange : Color.primary)
        }
        .font(.app(12.5))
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
            Button(prefs.setupSide == .none ? "Open" : "Open and arrange") { store.startSetup() }
                .buttonStyle(PillStyle())
                .focusRing(.capsule)
                .keyboardShortcut(.defaultAction)
                .disabled(sheet.running || sheet.plan == nil || sheet.plan?.subjects.isEmpty == true)
        }
    }
}

/// A small picture of the screen after set up: which half each window takes.
struct DeskPicture: View {
    let side: TutorSide
    /// False when the tutor thread is not opened, so the browser has the screen to itself.
    var tutor = true

    var body: some View {
        let screen = RoundedRectangle(cornerRadius: 8, style: .continuous)
        ZStack {
            screen.fill(Color.primary.opacity(0.08))
            if side == .none {
                if tutor { window("T3 Code", .purple).frame(width: 84, height: 54).offset(x: -22, y: -8) }
                window("Browser", .blue).frame(width: 84, height: 54).offset(x: tutor ? 22 : 0, y: tutor ? 10 : 0)
            } else {
                HStack(spacing: 4) {
                    if tutor, side == .left { window("T3 Code", .purple) }
                    window("Browser", .blue)
                    if tutor, side == .right { window("T3 Code", .purple) }
                }
                .padding(6)
            }
        }
        .frame(height: 100)
        .overlay(screen.strokeBorder(Color.primary.opacity(0.15)))
        .accessibilityHidden(true)
    }

    private func window(_ name: String, _ tint: Color) -> some View {
        RoundedRectangle(cornerRadius: 5, style: .continuous)
            .fill(tint.opacity(0.35))
            .overlay(RoundedRectangle(cornerRadius: 5, style: .continuous).strokeBorder(tint.opacity(0.7)))
            .overlay(Text(name).font(.app(10.5, .medium)).lineLimit(1).minimumScaleFactor(0.7).padding(2))
    }
}
