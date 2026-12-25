import AppKit
import SwiftUI

struct PanelView: View {
    @ObservedObject var store: Store
    @ObservedObject var prefs: Preferences
    /// Set for the thumbnails in Settings: draws the home screen in this layout and does nothing.
    var layout: HomeLayout?

    /// The layout a swipe just switched to, named briefly at the bottom.
    @Local private var toast: HomeLayout?
    /// Counts swipes, so an earlier swipe's timer does not hide a later one's name.
    @Local private var toastTurn = 0

    private var preview: Bool { layout != nil }
    private var tab: Tab { preview ? .overview : store.tab }

    var body: some View {
        let _ = Diagnostics.log("render panel")
        VStack(spacing: 0) {
            TopBar(
                title: title, tab: tab, subjects: store.dashboard?.subjects ?? [], badge: badge,
                missing: store.library?.summary.missing ?? 0, setupTitle: setupTitle, store: store)
            ZStack {
                page
                    .id(PageKey(tab: tab, size: prefs.textSize))
                    .transition(.opacity)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .animation(Motion.quick, value: tab)
            if let error = store.error, !preview {
                ErrorBar(message: error) { store.error = nil }
            }
        }
        .overlay {
            if let sheet = store.setup, !preview {
                SetupSheetView(sheet: sheet, subjects: store.dashboard?.subjects ?? [], store: store, prefs: prefs)
                    .transition(.opacity)
            }
        }
        .overlay(alignment: .bottom) {
            if let toast, !preview, tab == .overview {
                LayoutToast(layout: toast).transition(.opacity)
            }
        }
        .animation(Motion.quick, value: store.setup == nil)
        .animation(Motion.quick, value: toast)
        // A new theme draws every view again, since the colours are read as each view draws.
        .id(prefs.theme)
        .themed(prefs.theme)
        .frame(width: PanelSize.width, height: PanelSize.height)
        .background(GlassBackground())
        // Rounder and continuous, where macOS gives the panel a tight circular corner.
        .clipShape(PanelSize.shape)
        .overlay(PanelSize.shape.strokeBorder(Glass.line, lineWidth: 1))
        .background(PanelCorners())
        .background(KeyboardFocusWatcher())
        .environment(\.isPreview, preview)
        .onAppear { if !preview { store.setPanelOpen(true) } }
        .onDisappear { if !preview { store.setPanelOpen(false) } }
    }

    private struct PageKey: Hashable {
        var tab: Tab
        var size: TextSize
    }

    private var home: Home? {
        store.dashboard.map { dashboard in
            Home(
                dashboard: dashboard, month: store.thisMonth,
                picked: (layout ?? prefs.layout).picksDay ? store.homeDay ?? dashboard.date : dashboard.date,
                store: store, prefs: prefs)
        }
    }

    private var title: String {
        switch tab {
        case .overview:
            // The day in full, so the page itself need not repeat it.
            guard let home else { return "Today" }
            return Days.long(home.picked)
        case .calendar: return "Calendar"
        case .deadlines: return "Tests and homework"
        case .courses: return "Courses"
        case .resources: return "Resources"
        case .subject(let id): return store.dashboard?.subjects.first { $0.id == id }?.name ?? id
        }
    }

    private var badge: Int { home?.notices.filter { $0.target != .resources }.count ?? 0 }

    /// `Set up today`, or the next study day's name on a rest day.
    private var setupTitle: String {
        guard let dashboard = store.dashboard, dashboard.blocks.isEmpty, let next = dashboard.nextStudyDay else {
            return "Set up today"
        }
        return "Set up \(next.prefix(3))"
    }

    /// Moves to the next or previous layout and names it for a moment.
    private func swipe(_ direction: Int) {
        guard store.setup == nil else { return }
        let next = prefs.layout.shifted(by: direction)
        prefs.layout = next
        toast = next
        toastTurn += 1
        let turn = toastTurn
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.4) {
            if toastTurn == turn { toast = nil }
        }
    }

    @ViewBuilder private var page: some View {
        if let dashboard = store.dashboard {
            switch tab {
            case .overview:
                if let home {
                    HomeView(home: home, layout: layout ?? prefs.layout)
                        .background {
                            if !preview, prefs.swipeLayouts { SwipeCatcher(onSwipe: swipe) }
                        }
                }
            case .calendar:
                CalendarPage(
                    calendar: store.calendar, selectedDay: store.selectedDay, dashboard: dashboard,
                    weekPlan: store.weekPlan, store: store, prefs: prefs
                ).equatable()
            case .deadlines:
                DeadlinesPage(dashboard: dashboard, store: store).equatable()
            case .courses:
                CoursesPage(courses: store.courses, subjects: dashboard.subjects, store: store).equatable()
            case .resources:
                if let library = store.library {
                    ResourcesPage(library: library, subjects: dashboard.subjects.map(\.id), store: store, view: prefs.resourceView)
                        .equatable()
                }
            case .subject(let id):
                if let index = dashboard.subjects.firstIndex(where: { $0.id == id }) {
                    SubjectPage(
                        subject: dashboard.subjects[index],
                        detail: dashboard.detail?.subjects.first(where: { $0.id == id }),
                        today: dashboard.date, tint: Tint.color(index), store: store
                    ).equatable()
                }
            }
        } else if store.error == nil {
            Text("Reading the store")
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}

/// The bar on top is the same on every page: the title on the left, then icons that never move.
struct TopBar: View {
    let title: String
    let tab: Tab
    let subjects: [SubjectProgress]
    /// Reminders waiting, shown on the tests icon.
    let badge: Int
    /// Books needed now with no copy, shown on the resources icon.
    let missing: Int
    let setupTitle: String
    let store: Store

    @Environment(\.isPreview) private var preview

    var body: some View {
        HStack(spacing: Space.m) {
            Text(title).font(.app(20, .bold)).lineLimit(1)
            Spacer(minLength: Space.m)
            Button {
                store.planSetup(subject: nil)
            } label: {
                Label(setupTitle, systemImage: Preferences.shared.setupLayout.symbol)
                    .font(.app(13, .medium))
                    .padding(.horizontal, Space.m + 2)
                    .frame(height: 34)
                    .background(Capsule().fill(Theme.accent.opacity(0.3)))
                    .overlay(CapsuleLine().stroke(Theme.accent.opacity(0.6), lineWidth: 1))
                    .contentShape(Capsule())
            }
            .buttonStyle(PressStyle())
            .focusRing(.capsule)
            .help("Set up the day: \(Preferences.shared.setupLayout.help)")
            HStack(spacing: 2) {
                nav("house", "Today", .overview, key: "1", tint: Theme.accent)
                nav("calendar", "Calendar", .calendar, key: "2", tint: Palette.info)
                nav("checklist", "Tests and homework", .deadlines, key: "3", tint: Palette.warn, badge: badge)
                nav("graduationcap", "Courses", .courses, key: "4", tint: Palette.ok)
                nav("books.vertical", "Resources", .resources, key: "5", tint: Palette.video, badge: missing)
                separator
                ForEach(Array(subjects.enumerated()), id: \.element.id) { index, subject in
                    nav(
                        Tint.symbol(subject.id), subject.name, .subject(subject.id),
                        key: index < 4 ? Character(String(index + 6)) : nil, tint: Tint.color(index))
                }
                separator
                NavButton(symbol: "gearshape", label: "Settings", selected: false, tint: .secondary, badge: 0) {
                    SettingsWindow.show(store: store)
                }
                .keyboardShortcut(preview ? nil : KeyboardShortcut(",", modifiers: .command))
            }
            .padding(4)
            .background(Capsule().fill(Glass.card))
            .overlay(CapsuleLine().stroke(Glass.line, lineWidth: 1))
        }
        .padding(.horizontal, Space.l)
        .padding(.top, Space.xs)
        .frame(height: 58)
    }

    private var separator: some View {
        Rectangle().fill(Glass.line).frame(width: 1, height: Space.l).padding(.horizontal, Space.xs)
    }

    private func nav(_ symbol: String, _ label: String, _ target: Tab, key: Character?, tint: Color, badge: Int = 0) -> some View {
        NavButton(symbol: symbol, label: label, selected: tab == target, tint: tint, badge: badge) {
            if target == .overview, tab == .overview { store.homeDay = nil }
            store.tab = target
        }
        .keyboardShortcut(preview ? nil : key.map { KeyboardShortcut(KeyEquivalent($0), modifiers: .command) })
    }
}

/// A fixed-size icon button: selecting it changes its colour and nothing else.
private struct NavButton: View {
    let symbol: String
    let label: String
    let selected: Bool
    let tint: Color
    let badge: Int
    let action: () -> Void

    @Local private var hovering = false

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 15, weight: .medium))
                .foregroundStyle(selected ? tint.lifted : Color.primary.opacity(0.85))
                .frame(width: 34, height: 34)
                .background(Circle().fill(selected ? tint.opacity(0.3) : Color.primary.opacity(hovering ? 0.08 : 0)))
                .overlay(alignment: .topTrailing) {
                    if badge > 0 {
                        Text("\(badge)")
                            .font(.system(size: 9.5, weight: .bold))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 4)
                            .frame(minWidth: 15, minHeight: 15)
                            .background(Capsule().fill(Palette.bad.backing))
                            .offset(x: 3, y: -2)
                    }
                }
                .contentShape(Circle())
        }
        .buttonStyle(PressStyle())
        .focusRing(.circle)
        .onHover { hovering = $0 }
        .help(label)
        .accessibilityLabel(badge > 0 ? "\(label), \(badge) waiting" : label)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

private struct ErrorBar: View {
    let message: String
    let dismiss: () -> Void

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.s) {
            Text(message)
                .font(.app(11))
                .foregroundStyle(Color.red.lifted)
                .lineLimit(2)
                .textSelection(.enabled)
            Spacer()
            Button("Dismiss", action: dismiss).controlSize(.small)
        }
        .padding(.horizontal, Space.l)
        .padding(.vertical, Space.s)
        .background(Color.red.opacity(0.08))
    }
}
