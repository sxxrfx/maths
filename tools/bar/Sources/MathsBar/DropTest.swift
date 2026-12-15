import AppKit

/// Test hook for `--window`: `MATHS_BAR_DROP="<file>|<x>|<y>[|<course id>]"` drops that file on the window at the
/// point (in points from the top left of the content), as a drag from Finder would, without the pointer.
/// The Resources page is shown first, at that course when one is given. Results go to the log (`MATHS_BAR_LOG`).
enum DropTest {
    private final class Drag: NSObject, NSDraggingInfo {
        let pasteboard: NSPasteboard
        let location: NSPoint
        weak var window: NSWindow?

        init(pasteboard: NSPasteboard, location: NSPoint, window: NSWindow) {
            self.pasteboard = pasteboard
            self.location = location
            self.window = window
        }

        var draggingDestinationWindow: NSWindow? { window }
        var draggingSourceOperationMask: NSDragOperation { [.copy, .generic] }
        var draggingLocation: NSPoint { location }
        var draggedImageLocation: NSPoint { location }
        var draggedImage: NSImage? { nil }
        var draggingPasteboard: NSPasteboard { pasteboard }
        var draggingSource: Any? { nil }
        var draggingSequenceNumber: Int { 1 }
        var draggingFormation: NSDraggingFormation = .default
        var animatesToDestination = false
        var numberOfValidItemsForDrop = 1
        var springLoadingHighlight: NSSpringLoadingHighlight { .none }
        func slideDraggedImage(to screenPoint: NSPoint) {}
        func resetSpringLoading() {}
        func enumerateDraggingItems(
            options: NSDraggingItemEnumerationOptions, for view: NSView?, classes: [AnyClass],
            searchOptions: [NSPasteboard.ReadingOptionKey: Any],
            using block: @escaping (NSDraggingItem, Int, UnsafeMutablePointer<ObjCBool>) -> Void
        ) {}
    }

    @MainActor
    static func schedule(in window: NSWindow, store: Store) {
        guard let request = ProcessInfo.processInfo.environment["MATHS_BAR_DROP"] else { return }
        let parts = request.components(separatedBy: "|")
        guard parts.count >= 3, let x = Double(parts[1]), let y = Double(parts[2]) else {
            Diagnostics.log("drop test: expected <file>|<x>|<y>[|<course id>]")
            return
        }
        if parts.count > 3 { store.resourceCourse = parts[3] }
        store.tab = .resources
        DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
            guard let content = window.contentView else { return }
            let pasteboard = NSPasteboard(name: NSPasteboard.Name("local.maths.bar.drop-test"))
            pasteboard.clearContents()
            pasteboard.writeObjects([URL(fileURLWithPath: parts[0]) as NSURL])
            let point = NSPoint(x: x, y: content.isFlipped ? y : content.bounds.height - y)
            let drag = Drag(pasteboard: pasteboard, location: content.convert(point, to: nil), window: window)
            // SwiftUI gives each drop target its own view. As in AppKit, the frontmost one that holds
            // the point gets the drop, unless its scroll view has clipped that part away.
            var depth = 0
            func search(_ view: NSView, _ level: Int) -> NSView? {
                guard !view.isHidden else { return nil }
                for sub in view.subviews.reversed() {
                    if let found = search(sub, level + 1) { return found }
                }
                guard !view.registeredDraggedTypes.isEmpty, view.convert(view.bounds, to: content).contains(point),
                      view.enclosingScrollView.map({ $0.convert($0.bounds, to: content).contains(point) }) ?? true
                else { return nil }
                depth = level
                return view
            }
            let target = search(content, 0)
            guard let target else {
                Diagnostics.log("drop test: nothing at that point accepts a drop")
                return
            }
            let entered = target.draggingEntered(drag)
            let updated = target.draggingUpdated(drag)
            let prepared = target.prepareForDragOperation(drag)
            let performed = prepared && target.performDragOperation(drag)
            target.concludeDragOperation(drag)
            Diagnostics.log(
                "drop test: depth \(depth) entered=\(entered.rawValue) updated=\(updated.rawValue) performed=\(performed)")
        }
    }
}
