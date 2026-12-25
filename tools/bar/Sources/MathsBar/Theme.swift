import AppKit
import CoreText
import SwiftUI

/// SwiftUI's `State` property wrapper under another name. The Command Line Tools ship
/// without the SwiftUI macro plugin, so a bare `@State` (now a macro) does not compile there.
typealias Local<Value> = SwiftUI.State<Value>

/// The spacing scale. Every gap and padding in the panel is one of these.
enum Space {
    static let xs: CGFloat = 4
    static let s: CGFloat = 8
    static let m: CGFloat = 12
    static let l: CGFloat = 16
    static let xl: CGFloat = 20
}

enum Radius {
    static var card: CGFloat { Theme.ink ? 8 : 14 }
    static var control: CGFloat { Theme.ink ? 5 : 8 }
}

/// The theme chosen in Settings, read when a view draws.
enum Theme {
    static var ink: Bool { Preferences.shared.theme == .ink }
    /// The accent for selections, progress and the main button.
    static var accent: Color { ink ? Ink.accent : .accentColor }
    /// Text and icons on an accent fill.
    static var onAccent: Color { ink ? Ink.onAccent : .white }
    /// Behind a sheet or a toast that floats over the page.
    static var sheet: AnyShapeStyle { ink ? AnyShapeStyle(Ink.surface) : AnyShapeStyle(.regularMaterial) }
}

/// The Ink theme's colours: flat black or white, warm greys and a taupe accent,
/// after the palette of slopalytics.com.
enum Ink {
    static let background = Color.adaptive(dark: .black, light: .white)
    static let surface = Color.adaptive(dark: Color(hex: 0x0D0B0A), light: Color(hex: 0xF8F6F3))
    static let hover = Color.adaptive(dark: Color(hex: 0x141210), light: Color(hex: 0xF1EEEA))
    static let line = Color.adaptive(dark: Color(hex: 0x1C1A18), light: Color(hex: 0xE8E4DF))
    static let strongLine = Color.adaptive(dark: Color(hex: 0x36312D), light: Color(hex: 0xCCC5BE))
    static let text = Color.adaptive(dark: .white, light: Color(hex: 0x20201E))
    static let secondaryText = Color.adaptive(dark: Color(hex: 0xAAA39D), light: Color(hex: 0x625D57))
    static let tertiaryText = Color.adaptive(dark: Color(hex: 0x8A837D), light: Color(hex: 0x716B66))
    static let accent = Color.adaptive(dark: Color(hex: 0xC5AC98), light: Color(hex: 0x806047))
    static let onAccent = Color.adaptive(dark: .black, light: .white)
}

/// The theme's accent, text colours and typeface for everything inside.
struct ThemeStyle: ViewModifier {
    let theme: AppTheme

    func body(content: Content) -> some View {
        switch theme {
        case .glass:
            content.tint(Color.accentColor)
        case .ink:
            content
                .tint(Ink.accent)
                .foregroundStyle(Ink.text, Ink.secondaryText, Ink.tertiaryText)
                .font(.app(13))
        }
    }
}

extension View {
    func themed(_ theme: AppTheme) -> some View { modifier(ThemeStyle(theme: theme)) }
}

extension Color {
    init(hex: UInt32) {
        self.init(
            .sRGB, red: Double((hex >> 16) & 0xFF) / 255, green: Double((hex >> 8) & 0xFF) / 255,
            blue: Double(hex & 0xFF) / 255)
    }

    /// The colour pulled a little towards the text colour, for text and icons on a tinted fill.
    var lifted: Color {
        let base = NSColor(self)
        return Color(nsColor: NSColor(name: nil) { appearance in
            let dark = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            let resolved = base.usingColorSpace(.sRGB) ?? base
            return resolved.blended(withFraction: dark ? 0.24 : 0.4, of: dark ? .white : .black) ?? resolved
        })
    }

    /// The colour darkened only as far as white text on it needs to be readable (4.5 to 1).
    var backing: Color {
        let base = NSColor(self)
        return Color(nsColor: NSColor(name: nil) { _ in
            guard let start = base.usingColorSpace(.sRGB) else { return base }
            var color = start
            var share: CGFloat = 0
            while share < 0.9, 1.05 / (color.luminance + 0.05) < 4.5 {
                share += 0.05
                color = start.blended(withFraction: share, of: .black) ?? color
            }
            return color
        })
    }

    /// This colour with a share of another, resolved for the current appearance.
    func mix(_ other: Color, _ share: CGFloat) -> Color {
        let (base, added) = (NSColor(self), NSColor(other))
        return Color(nsColor: NSColor(name: nil) { _ in base.blended(withFraction: share, of: added) ?? base })
    }

    /// One colour in dark mode and another in light mode.
    static func adaptive(dark: Color, light: Color) -> Color {
        Color(nsColor: NSColor(name: nil) { appearance in
            NSColor(appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light)
        })
    }
}

private extension NSColor {
    /// Relative luminance as WCAG defines it, for a colour in sRGB.
    var luminance: CGFloat {
        func linear(_ part: CGFloat) -> CGFloat {
            part <= 0.04045 ? part / 12.92 : pow((part + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * linear(redComponent) + 0.7152 * linear(greenComponent) + 0.0722 * linear(blueComponent)
    }
}

/// The outline of a capsule, half a point inside its frame, for a one-point border.
/// Drawn as a path: `Capsule().strokeBorder` leaves a stray tick at each end.
struct CapsuleLine: Shape {
    func path(in rect: CGRect) -> Path {
        let inner = rect.insetBy(dx: 0.5, dy: 0.5)
        return Path(roundedRect: inner, cornerRadius: inner.height / 2, style: .circular)
    }
}

/// The colours that carry a meaning, the same on every page.
enum Palette {
    static let ok = Color(hex: 0x3FB97A)
    static let warn = Color(hex: 0xE8A23D)
    static let bad = Color(hex: 0xF0616D)
    static let info = Color(hex: 0x4AA8E8)
    static let video = Color(hex: 0xC678DD)
    static let exercise = Color(hex: 0xF0616D)
}

/// The glass surfaces: translucent cards and hairlines over the coloured backdrop.
/// In the Ink theme they are flat: a near-black surface with a hairline round it.
enum Glass {
    private static let glassCard = Color.adaptive(dark: Color(hex: 0xD9C4FF).opacity(0.05), light: Color.white.opacity(0.62))
    private static let glassBase = Color.adaptive(dark: Color(hex: 0x1E1A23), light: Color(hex: 0xF4F1F6))

    static var card: Color { Theme.ink ? Ink.surface : glassCard }
    static var line: Color { Theme.ink ? Ink.strongLine : Color.primary.opacity(0.13) }
    static var fill: Color { Theme.ink ? Ink.line : Color.primary.opacity(0.08) }
    static var base: Color { Theme.ink ? Ink.background : glassBase }
}

/// The backdrop of the panel: a dark base with a soft glow of each subject colour in the corners.
struct GlassBackground: View {
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        if Theme.ink {
            Ink.background.accessibilityHidden(true)
        } else {
            glows
        }
    }

    private var glows: some View {
        GeometryReader { proxy in
            let size = proxy.size
            ZStack {
                Glass.base
                glow(Tint.color(0), 0.36, x: 0.06, y: 0, rx: 0.62, ry: 0.52, in: size)
                glow(Palette.video, 0.30, x: 1, y: 0.08, rx: 0.52, ry: 0.46, in: size)
                glow(Tint.color(1), 0.28, x: 0.84, y: 1, rx: 0.60, ry: 0.50, in: size)
                glow(Tint.color(2), 0.24, x: 0, y: 1, rx: 0.46, ry: 0.42, in: size)
            }
        }
        .clipped()
        .accessibilityHidden(true)
    }

    private func glow(_ color: Color, _ strength: Double, x: CGFloat, y: CGFloat, rx: CGFloat, ry: CGFloat, in size: CGSize) -> some View {
        let strength = scheme == .dark ? strength : strength * 0.55
        return EllipticalGradient(
            stops: [.init(color: color.opacity(strength), location: 0), .init(color: color.opacity(0), location: 0.72)],
            center: .center, startRadiusFraction: 0, endRadiusFraction: 0.5
        )
        .frame(width: size.width * rx * 2, height: size.height * ry * 2)
        .position(x: size.width * x, y: size.height * y)
    }
}

extension Font {
    /// The theme's typeface at the text size chosen in Settings: the system font, or DM Sans for Ink.
    static func app(_ size: CGFloat, _ weight: Font.Weight = .regular) -> Font {
        let size = size * Preferences.shared.textSize.scale
        guard Theme.ink, inkFace else { return .system(size: size, weight: weight) }
        return .custom("DM Sans", size: size).weight(weight)
    }

    /// Registers DM Sans from the app's resources the first time Ink asks for it; false if it is missing.
    private static let inkFace: Bool = {
        guard let url = Bundle.main.url(forResource: "DMSans", withExtension: "ttf") else { return false }
        return CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
    }()
}

/// One colour and symbol per subject, by its position in the store.
enum Tint {
    private static let palette: [Color] = [
        Color(hex: 0xBB407A), Color(hex: 0x2CD4C0), Color(hex: 0xE8A93B), Color(hex: 0x5B9DF5), Color(hex: 0xC678DD),
        Color(hex: 0x3FB97A),
    ]

    static func color(_ index: Int?) -> Color {
        index.map { palette[$0 % palette.count] } ?? .gray
    }

    static func symbol(_ id: String) -> String {
        switch id {
        case "proofs": "checkmark.seal"
        case "la": "square.grid.3x3"
        case "calc": "function"
        case "groups": "circle.hexagongrid"
        default: "book.closed"
        }
    }
}

private struct PreviewKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    /// True inside the layout thumbnails in Settings, which must not act or take shortcuts.
    var isPreview: Bool {
        get { self[PreviewKey.self] }
        set { self[PreviewKey.self] = newValue }
    }
}

enum Motion {
    /// The one transition: short, ease-out, and only in answer to something the user did.
    static let quick = Animation.easeOut(duration: 0.15)
}

enum PanelSize {
    static let width: CGFloat = 880
    /// `MATHS_BAR_HEIGHT` makes a taller panel, for a snapshot of a whole long page.
    static let height: CGFloat = ProcessInfo.processInfo.environment["MATHS_BAR_HEIGHT"]
        .flatMap(Double.init).map { CGFloat($0) } ?? 620
    /// Concentric with the day cards: their 10 point corners, 16 points in.
    static let cornerRadius: CGFloat = 26
    static let shape = RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
}

struct SectionHeader: View {
    let title: String
    var detail: String?

    init(_ title: String, detail: String? = nil) {
        self.title = title
        self.detail = detail
    }

    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            Text(title).font(.app(13, .semibold))
            Spacer(minLength: Space.s)
            if let detail {
                Text(detail).font(.app(11)).foregroundStyle(.secondary).monospacedDigit()
            }
        }
    }
}

struct ProgressBar: View {
    /// 0 to 1.
    let value: Double

    var body: some View {
        GeometryReader { proxy in
            ZStack(alignment: .leading) {
                Capsule().fill(Glass.fill)
                Capsule().fill(.tint)
                    .frame(width: proxy.size.width * min(max(value, 0), 1))
            }
        }
        .frame(height: Space.xs)
        .animation(Motion.quick, value: value)
    }
}

/// The outline a control's keyboard focus ring follows.
enum RingShape {
    case capsule, circle, rounded(CGFloat)

    /// The outline grown by `gap` on every side, so a rounded corner stays concentric.
    func grown(by gap: CGFloat) -> AnyShape {
        switch self {
        case .capsule: AnyShape(Capsule())
        case .circle: AnyShape(Circle())
        case .rounded(let radius): AnyShape(RoundedRectangle(cornerRadius: radius + gap, style: .continuous))
        }
    }
}

/// A keyboard focus ring that follows the control's outline, in place of macOS's rectangle,
/// which would box a capsule or a circle in. It goes on the button itself: a button style is
/// never told that its button has focus.
private struct FocusRing: ViewModifier {
    let shape: RingShape
    let bleed: CGSize
    @FocusState private var focused: Bool
    @ObservedObject private var keyboard = KeyboardFocus.shared
    private let gap: CGFloat = 3

    func body(content: Content) -> some View {
        content
            .focused($focused)
            .focusEffectDisabled()
            .overlay {
                shape.grown(by: gap)
                    .stroke(Color.accentColor, lineWidth: 2)
                    .padding(.horizontal, -(bleed.width + gap))
                    .padding(.vertical, -(bleed.height + gap))
                    .opacity(focused && keyboard.inUse ? 1 : 0)
                    .allowsHitTesting(false)
            }
    }
}

extension View {
    /// Draws the keyboard focus ring just outside this button. `bleed` is how far its visible
    /// shape already reaches past its frame.
    func focusRing(_ shape: RingShape = .rounded(7), bleed: CGSize = .zero) -> some View {
        modifier(FocusRing(shape: shape, bleed: bleed))
    }
}

/// Whether the keyboard is being used to move between controls, so focus rings show only then,
/// as browsers do with `:focus-visible`. macOS focuses a window's first button whenever it
/// opens; a ring there on every open reads as a highlight, not as the keyboard's place.
final class KeyboardFocus: ObservableObject {
    static let shared = KeyboardFocus()
    @Published private(set) var inUse = false

    private static let tab: UInt16 = 48
    private static let space: UInt16 = 49

    /// The window was opened or brought back: hide the rings until Tab is pressed.
    func reset() {
        if inUse { inUse = false }
    }

    /// Returns the event to deliver, or nil to swallow it.
    func handle(_ event: NSEvent, in window: NSWindow) -> NSEvent? {
        let typing = window.firstResponder is NSText
        if inUse || typing {
            if event.keyCode == Self.tab { inUse = true }
            return event
        }
        switch event.keyCode {
        case Self.tab:
            // The first Tab shows the ring where focus already is, so it starts on the first control.
            inUse = true
            return nil
        case Self.space:
            // Space presses the focused button; with no ring showing it would press it blind.
            return nil
        default:
            return event
        }
    }
}

/// Feeds the window's key presses to `KeyboardFocus`, and resets it each time the window becomes key.
struct KeyboardFocusWatcher: NSViewRepresentable {
    func makeNSView(context: Context) -> Watcher { Watcher() }
    func updateNSView(_ view: Watcher, context: Context) {}

    final class Watcher: NSView {
        private var observer: NSObjectProtocol?
        private var monitor: Any?

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            stop()
            guard let window else { return }
            KeyboardFocus.shared.reset()
            observer = NotificationCenter.default.addObserver(
                forName: NSWindow.didBecomeKeyNotification, object: window, queue: .main
            ) { _ in KeyboardFocus.shared.reset() }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak window] event in
                guard let window, event.window === window else { return event }
                return KeyboardFocus.shared.handle(event, in: window)
            }
        }

        private func stop() {
            if let observer { NotificationCenter.default.removeObserver(observer) }
            if let monitor { NSEvent.removeMonitor(monitor) }
            observer = nil
            monitor = nil
        }

        deinit { stop() }
    }
}

/// Rounds the menu bar panel's window to `PanelSize.shape`. macOS fills the window with its
/// own dark material, layers below the SwiftUI content, and cuts it with a tight corner of its
/// own; masking the hosting view cuts the material too. Titled windows are left alone.
struct PanelCorners: NSViewRepresentable {
    func makeNSView(context: Context) -> Rounder { Rounder() }
    func updateNSView(_ view: Rounder, context: Context) {}

    final class Rounder: NSView {
        private var observer: NSObjectProtocol?

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let observer { NotificationCenter.default.removeObserver(observer) }
            observer = nil
            guard let window, !window.styleMask.contains(.titled) else { return }
            Self.round(window)
            // The shadow is taken from what is drawn, so it is retaken once the panel shows.
            observer = NotificationCenter.default.addObserver(
                forName: NSWindow.didBecomeKeyNotification, object: window, queue: .main
            ) { [weak window] _ in
                guard let window else { return }
                Self.round(window)
                // After the first frame is on screen, so the new shape is what it reads.
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) {
                    window.display()
                    window.invalidateShadow()
                }
            }
        }

        private static func round(_ window: NSWindow) {
            guard let content = window.contentView else { return }
            content.wantsLayer = true
            content.layer?.cornerRadius = PanelSize.cornerRadius
            content.layer?.cornerCurve = .continuous
            content.layer?.masksToBounds = true
            // The window server cuts the window, and its shadow, with a corner of its own.
            // AppKit has no public setter for it (macOS 27's `cornerConfiguration` is read
            // only), so this uses the private one when it is there. Circular, and a point
            // tighter, so the continuous corner above stays inside it.
            let setter = Selector(("_setCornerRadius:"))
            guard window.responds(to: setter) else { return }
            typealias SetRadius = @convention(c) (AnyObject, Selector, CGFloat) -> Void
            unsafeBitCast(window.method(for: setter), to: SetRadius.self)(window, setter, PanelSize.cornerRadius - 1)
        }

        deinit {
            if let observer { NotificationCenter.default.removeObserver(observer) }
        }
    }
}

/// A clickable row: the highlight bleeds past the content so text stays on the column edge.
struct RowButtonStyle: ButtonStyle {
    /// How far the highlight reaches past the row, for its focus ring.
    static let bleed = CGSize(width: Space.s, height: Space.xs)

    func makeBody(configuration: Configuration) -> some View {
        Row(configuration: configuration)
    }

    private struct Row: View {
        let configuration: Configuration
        @Local private var hovering = false

        var body: some View {
            configuration.label
                .contentShape(Rectangle())
                .background(
                    RoundedRectangle(cornerRadius: 6, style: .continuous)
                        .fill(Color.primary.opacity(configuration.isPressed ? 0.1 : hovering ? 0.05 : 0))
                        .padding(.horizontal, -RowButtonStyle.bleed.width)
                        .padding(.vertical, -RowButtonStyle.bleed.height)
                )
                .onHover { hovering = $0 }
        }
    }
}

struct MinutesField: View {
    @Binding var minutes: Int
    /// What the minutes are for, read out by VoiceOver.
    var label = "Minutes"

    var body: some View {
        HStack(spacing: Space.xs) {
            TextField("Minutes", value: $minutes, format: .number)
                .accessibilityLabel(label)
                .textFieldStyle(.roundedBorder)
                .multilineTextAlignment(.trailing)
                .frame(width: 48)
            Text("min").font(.app(11)).foregroundStyle(.secondary)
        }
    }
}

/// Shows a due date that can be changed or cleared, or a button to set one.
struct DueDateControl: View {
    let dueOn: String?
    /// The store's date for today; a new deadline starts a week after it.
    let today: String
    /// What the date belongs to, for VoiceOver: `Axler chapter 1 check`.
    var of = ""
    let onChange: (String?) -> Void

    private var name: String { of.isEmpty ? "Due date" : "Due date of \(of)" }

    var body: some View {
        if let dueOn, let date = Days.date(dueOn) {
            HStack(spacing: Space.xs) {
                DatePicker(
                    name,
                    selection: Binding(get: { date }, set: { onChange(Days.text($0)) }),
                    displayedComponents: .date
                )
                .labelsHidden()
                .datePickerStyle(.stepperField)
                .accessibilityLabel(name)
                Button {
                    onChange(nil)
                } label: {
                    Image(systemName: "xmark.circle.fill").foregroundStyle(.tertiary)
                }
                .buttonStyle(PressStyle())
                .focusRing()
                .accessibilityLabel(of.isEmpty ? "Clear date" : "Clear the date of \(of)")
                .help("Clear date")
            }
        } else {
            Button("Set date") {
                let start = Days.date(today) ?? Date()
                let week = Calendar.current.date(byAdding: .day, value: 7, to: start) ?? start
                onChange(Days.text(week))
            }
            .buttonStyle(GlassPillStyle(small: true))
            .focusRing(.capsule)
            .help("Sets it a week from today. Change the date afterwards")
            .accessibilityLabel(of.isEmpty ? "Set date" : "Set a date for \(of)")
        }
    }
}

func dueColor(_ daysLeft: Int?) -> Color {
    guard let daysLeft else { return .secondary }
    if daysLeft < 0 { return Color.red.lifted }
    return daysLeft <= 2 ? Color.orange.lifted : .secondary
}

/// Lays children out left to right, wrapping to a new line when the row is full.
struct FlowLayout: Layout {
    var spacing: CGFloat = Space.xs

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? .infinity
        let rows = arrange(subviews, width: width)
        return CGSize(width: proposal.width ?? rows.width, height: rows.height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let rows = arrange(subviews, width: bounds.width)
        for (subview, origin) in zip(subviews, rows.origins) {
            subview.place(
                at: CGPoint(x: bounds.minX + origin.x, y: bounds.minY + origin.y), proposal: .unspecified)
        }
    }

    private func arrange(_ subviews: Subviews, width: CGFloat) -> (origins: [CGPoint], width: CGFloat, height: CGFloat) {
        var origins: [CGPoint] = []
        var x: CGFloat = 0
        var y: CGFloat = 0
        var rowHeight: CGFloat = 0
        var widest: CGFloat = 0
        for subview in subviews {
            let size = subview.sizeThatFits(.unspecified)
            if x > 0, x + size.width > width {
                x = 0
                y += rowHeight + spacing
                rowHeight = 0
            }
            origins.append(CGPoint(x: x, y: y))
            x += size.width + spacing
            rowHeight = max(rowHeight, size.height)
            widest = max(widest, x - spacing)
        }
        return (origins, widest, y + rowHeight)
    }
}

func openLink(_ text: String) {
    guard let url = URL(string: text) else { return }
    NSWorkspace.shared.open(url)
}
