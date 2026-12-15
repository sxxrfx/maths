import AppKit
import SwiftUI

/// Turns the deltas of one two-finger scroll into at most one sideways swipe.
struct SwipeTracker {
    /// Points of sideways travel that count as a swipe.
    static let distance: CGFloat = 80

    private var dx: CGFloat = 0
    private var dy: CGFloat = 0
    private var fired = false

    /// Feeds one scroll event; returns 1 (next) or -1 (previous) the moment the gesture becomes a swipe.
    mutating func feed(dx deltaX: CGFloat, dy deltaY: CGFloat, began: Bool) -> Int? {
        if began {
            dx = 0
            dy = 0
            fired = false
        }
        dx += deltaX
        dy += deltaY
        // Mostly sideways, so scrolling a list at a slant does not change the layout.
        guard !fired, abs(dx) >= Self.distance, abs(dx) > 3 * abs(dy) else { return nil }
        fired = true
        // Fingers moving left bring the next layout in from the right.
        return dx < 0 ? 1 : -1
    }
}

/// Watches two-finger sideways swipes over the view it sits behind.
struct SwipeCatcher: NSViewRepresentable {
    let onSwipe: (Int) -> Void

    func makeNSView(context: Context) -> CatcherView {
        let view = CatcherView()
        view.onSwipe = onSwipe
        return view
    }

    func updateNSView(_ view: CatcherView, context: Context) {
        view.onSwipe = onSwipe
    }

    final class CatcherView: NSView {
        var onSwipe: ((Int) -> Void)?
        private var monitor: Any?
        /// Shared, because switching layout can rebuild this view in the middle of a gesture.
        private static var tracker = SwipeTracker()
        /// `MATHS_BAR_POSTED_SWIPES=1` lets a test drive swipes with posted scroll events.
        private static let acceptsPosted = ProcessInfo.processInfo.environment["MATHS_BAR_POSTED_SWIPES"] == "1"

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let monitor {
                NSEvent.removeMonitor(monitor)
                self.monitor = nil
            }
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { [weak self] event in
                self?.handle(event)
                return event
            }
        }

        deinit {
            if let monitor { NSEvent.removeMonitor(monitor) }
        }

        private func handle(_ event: NSEvent) {
            // Trackpad only, while the fingers are down, and over this view.
            // Scroll events posted straight to the process by a test carry no window.
            let posted = Self.acceptsPosted && event.window == nil
            guard event.window === window || posted, event.hasPreciseScrollingDeltas, event.momentumPhase.isEmpty,
                  !event.phase.isEmpty, posted || bounds.contains(convert(event.locationInWindow, from: nil))
            else { return }
            if let direction = Self.tracker.feed(
                dx: event.scrollingDeltaX, dy: event.scrollingDeltaY, began: event.phase.contains(.began)) {
                onSwipe?(direction)
            }
        }
    }
}

extension HomeLayout {
    /// The layout `steps` further along, wrapping at both ends.
    func shifted(by steps: Int) -> HomeLayout {
        let all = HomeLayout.allCases
        let index = all.firstIndex(of: self) ?? 0
        return all[((index + steps) % all.count + all.count) % all.count]
    }
}

/// Names the layout a swipe just switched to, with a dot for each layout.
struct LayoutToast: View {
    let layout: HomeLayout

    var body: some View {
        VStack(spacing: Space.xs) {
            Text(layout.title).font(.app(13, .semibold))
            HStack(spacing: 4) {
                ForEach(HomeLayout.allCases) { item in
                    Circle()
                        .fill(item == layout ? Color.accentColor : Color.primary.opacity(0.25))
                        .frame(width: 6, height: 6)
                }
            }
        }
        .padding(.horizontal, Space.l)
        .padding(.vertical, Space.s)
        .background(.regularMaterial, in: Capsule())
        .overlay(Capsule().strokeBorder(Color.primary.opacity(0.12)))
        .shadow(color: .black.opacity(0.25), radius: 10, y: 3)
        .padding(.bottom, Space.l)
        .allowsHitTesting(false)
        .accessibilityLabel("\(layout.title) layout")
    }
}
