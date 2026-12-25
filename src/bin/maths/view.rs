//! The panel under the menu bar: one view that draws a page, finds clicks and keys in it, and
//! hands each named item to VoiceOver.

use std::cell::{Cell, RefCell};

use maths::page::{Act, Item, Shape, WIDTH};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::{Retained, Weak},
    runtime::AnyObject,
};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityElement, NSBackingStoreType, NSColor, NSEvent,
    NSEventModifierFlags, NSPanel, NSScrollView, NSTrackingArea, NSTrackingAreaOptions, NSView,
    NSWindowStyleMask,
};
use objc2_foundation::{NSArray, NSCopying, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};

use crate::{app, apple::name, draw};

#[derive(Default)]
pub struct Shown {
    items: RefCell<Vec<Item>>,
    voices: RefCell<Option<Retained<NSArray>>>,
    dark: Cell<bool>,
    hover: Cell<Option<usize>>,
    focus: Cell<Option<usize>>,
    pressed: Cell<Option<usize>>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Shown]
    pub struct PageView;

    unsafe impl NSObjectProtocol for PageView {}

    impl PageView {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn takes_keys(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn takes_first_click(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, dirty: NSRect) {
            let shown = self.ivars();
            draw::page(&shown.items.borrow(), draw::colours(shown.dark.get()), shown.hover.get(), shown.focus.get(), dirty);
            say_first_drawing();
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            app::refresh();
        }

        #[unsafe(method(mouseMoved:))]
        fn moved(&self, event: &NSEvent) {
            self.hover_at(event);
        }

        #[unsafe(method(mouseExited:))]
        fn left(&self, _event: &NSEvent) {
            if self.ivars().hover.take().is_some() {
                self.setNeedsDisplay(true);
            }
        }

        #[unsafe(method(mouseDown:))]
        fn down(&self, event: &NSEvent) {
            self.hover_at(event);
            self.ivars().focus.set(None);
            self.ivars().pressed.set(self.ivars().hover.get());
        }

        #[unsafe(method(mouseUp:))]
        fn up(&self, event: &NSEvent) {
            self.hover_at(event);
            let pressed = self.ivars().pressed.take();
            if pressed.is_some() && pressed == self.ivars().hover.get() {
                self.press(pressed);
            }
        }

        #[unsafe(method(keyDown:))]
        fn key(&self, event: &NSEvent) {
            const TAB: u16 = 48;
            const RETURN: u16 = 36;
            const ENTER: u16 = 76;
            const SPACE: u16 = 49;
            const ESCAPE: u16 = 53;
            const DOWN: u16 = 125;
            const UP: u16 = 126;
            match event.keyCode() {
                TAB if event.modifierFlags().contains(NSEventModifierFlags::Shift) => self.move_focus(false),
                TAB | DOWN => self.move_focus(true),
                UP => self.move_focus(false),
                RETURN | ENTER | SPACE => self.press(self.ivars().focus.get()),
                ESCAPE => app::hide(),
                // SAFETY: passes the event on exactly as it came.
                _ => unsafe { msg_send![super(self), keyDown: event] },
            }
        }

        // SAFETY (the four below): they return what NSAccessibility documents for a group.
        #[unsafe(method_id(accessibilityChildren))]
        fn children(&self) -> Option<Retained<NSArray>> {
            let shown = self.ivars();
            if shown.voices.borrow().is_none() {
                let mtm = self.mtm();
                let items = shown.items.borrow();
                let named = items.iter().enumerate().filter(|(_, item)| !item.name.is_empty());
                let voices: Vec<Retained<AnyObject>> =
                    named.map(|(index, item)| Voice::new(self, index, item, mtm).into()).collect();
                *shown.voices.borrow_mut() = Some(NSArray::from_retained_slice(&voices));
            }
            shown.voices.borrow().clone()
        }

        #[unsafe(method(isAccessibilityElement))]
        fn is_element(&self) -> bool {
            true
        }

        #[unsafe(method_id(accessibilityRole))]
        fn role(&self) -> Option<Retained<NSString>> {
            Some(name(c"NSAccessibilityGroupRole").copy())
        }

        #[unsafe(method_id(accessibilityLabel))]
        fn label(&self) -> Option<Retained<NSString>> {
            Some(NSString::from_str("Maths"))
        }
    }
);

impl PageView {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Shown::default());
        // SAFETY: NSView's own initializer, with a frame it accepts.
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let options = NSTrackingAreaOptions::MouseMoved
            | NSTrackingAreaOptions::MouseEnteredAndExited
            | NSTrackingAreaOptions::ActiveAlways
            | NSTrackingAreaOptions::InVisibleRect;
        // SAFETY: the view owns the area and answers the two messages it sends.
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                <NSTrackingArea as objc2::AnyThread>::alloc(),
                NSRect::ZERO,
                options,
                Some(&view),
                None,
            )
        };
        view.addTrackingArea(&area);
        view
    }

    /// Shows a page. The keyboard stays where it was if the same thing is still there.
    pub fn show(&self, items: Vec<Item>, height: f64, dark: bool) {
        let shown = self.ivars();
        let focused = shown.focus.get().and_then(|index| {
            shown
                .items
                .borrow()
                .get(index)
                .map(|item| item.name.clone())
        });
        shown.focus.set(focused.and_then(|name| {
            items
                .iter()
                .position(|item| item.act.is_some() && item.name == name)
        }));
        shown.hover.set(None);
        shown.pressed.set(None);
        *shown.items.borrow_mut() = items;
        *shown.voices.borrow_mut() = None;
        shown.dark.set(dark);
        self.setFrameSize(NSSize::new(WIDTH, height));
        self.setNeedsDisplay(true);
    }

    fn hover_at(&self, event: &NSEvent) {
        let at = self.convertPoint_fromView(event.locationInWindow(), None);
        // The last drawn is on top.
        let hover = self
            .ivars()
            .items
            .borrow()
            .iter()
            .rposition(|item| item.act.is_some() && item.at.holds(at.x, at.y));
        if self.ivars().hover.replace(hover) != hover {
            self.setNeedsDisplay(true);
        }
    }

    fn move_focus(&self, forward: bool) {
        let shown = self.ivars();
        let items = shown.items.borrow();
        // The map's squares are left out: the list under it leads to the same pages.
        let stops: Vec<usize> = (0..items.len())
            .filter(|&index| {
                items[index].act.is_some() && !matches!(items[index].shape, Shape::Cell(_))
            })
            .collect();
        if stops.is_empty() {
            return;
        }
        let at = shown
            .focus
            .get()
            .and_then(|focus| stops.iter().position(|&stop| stop == focus));
        let next = match (at, forward) {
            (None, true) => 0,
            (None, false) => stops.len() - 1,
            (Some(at), true) => (at + 1) % stops.len(),
            (Some(at), false) => (at + stops.len() - 1) % stops.len(),
        };
        shown.focus.set(Some(stops[next]));
        self.scrollRectToVisible(draw::rect(&items[stops[next]].at));
        self.setNeedsDisplay(true);
    }

    fn press(&self, index: Option<usize>) {
        let act: Option<Act> =
            index.and_then(|index| self.ivars().items.borrow().get(index)?.act.clone());
        if let Some(act) = act {
            app::press(&act);
        }
    }
}

pub struct VoiceOf {
    view: Weak<PageView>,
    index: usize,
}

define_class!(
    /// One named item, as VoiceOver and other accessibility clients see it.
    #[unsafe(super(NSAccessibilityElement))]
    #[thread_kind = MainThreadOnly]
    #[ivars = VoiceOf]
    pub struct Voice;

    unsafe impl NSObjectProtocol for Voice {}

    impl Voice {
        #[unsafe(method(accessibilityFrame))]
        fn frame(&self) -> NSRect {
            // Worked out when asked, since the page scrolls under it.
            let Some(view) = self.ivars().view.load() else { return NSRect::ZERO };
            let Some(at) = view.ivars().items.borrow().get(self.ivars().index).map(|item| draw::rect(&item.at)) else {
                return NSRect::ZERO;
            };
            match view.window() {
                Some(window) => window.convertRectToScreen(view.convertRect_toView(at, None)),
                None => NSRect::ZERO,
            }
        }

        #[unsafe(method(accessibilityPerformPress))]
        fn press(&self) -> bool {
            let view = self.ivars().view.load();
            if let Some(view) = &view {
                view.press(Some(self.ivars().index));
            }
            view.is_some()
        }
    }
);

impl Voice {
    fn new(view: &PageView, index: usize, item: &Item, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(VoiceOf {
            view: Weak::new(view),
            index,
        });
        // SAFETY: a plain initializer.
        unsafe {
            let voice: Retained<Self> = msg_send![super(this), init];
            let label = NSString::from_str(&item.name);
            if item.act.is_some() {
                voice.setAccessibilityRole(Some(name(c"NSAccessibilityButtonRole")));
                voice.setAccessibilityLabel(Some(&label));
            } else {
                voice.setAccessibilityRole(Some(name(c"NSAccessibilityStaticTextRole")));
                voice.setAccessibilityValue(Some(&label));
            }
            voice.setAccessibilityEnabled(true);
            voice.setAccessibilityParent(Some(view));
            voice
        }
    }
}

define_class!(
    /// A window without a title bar that can still take the keyboard, and closes when it loses it.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    pub struct Panel;

    unsafe impl NSObjectProtocol for Panel {}

    impl Panel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_be_key(&self) -> bool {
            true
        }

        #[unsafe(method(resignKeyWindow))]
        fn lost_keyboard(&self) {
            // SAFETY: AppKit's own handling first.
            let () = unsafe { msg_send![super(self), resignKeyWindow] };
            app::lost_keyboard();
        }
    }
);

impl Panel {
    pub fn new(view: &PageView, mtm: MainThreadMarker) -> Retained<Self> {
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        // SAFETY: NSPanel's own initializer; the panel is kept by us, so it must not free itself.
        let panel: Retained<Self> = unsafe {
            let panel: Retained<Self> = msg_send![
                super(Self::alloc(mtm).set_ivars(())),
                initWithContentRect: NSRect::new(NSPoint::ZERO, NSSize::new(WIDTH, 100.0)),
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: true
            ];
            panel.setReleasedWhenClosed(false);
            panel
        };
        panel.setTitle(&NSString::from_str("Maths"));
        panel.setLevel(objc2_app_kit::NSPopUpMenuWindowLevel);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(true);
        panel.setHidesOnDeactivate(false);

        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setDocumentView(Some(view));
        scroll.setWantsLayer(true);
        if let Some(layer) = scroll.layer() {
            // SAFETY: a plain setter that takes one CGFloat.
            let () = unsafe { msg_send![&*layer, setCornerRadius: 14.0_f64] };
            layer.setMasksToBounds(true);
        }
        panel.setContentView(Some(&scroll));
        panel.makeFirstResponder(Some(view));
        panel
    }
    /// The colour past the ends of the page, seen when scrolling runs over.
    pub fn paint(&self, paper: &NSColor) {
        if let Some(scroll) = self
            .contentView()
            .and_then(|view| view.downcast::<NSScrollView>().ok())
        {
            scroll.setBackgroundColor(paper);
        }
    }
}

/// With `MATHS_TIMING` set, prints when the page was first drawn, in milliseconds since 1970, so
/// the time from launch can be measured from outside.
fn say_first_drawing() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if std::env::var_os("MATHS_TIMING").is_some() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default();
            println!("{:.1}", now.as_secs_f64() * 1000.0);
        }
    });
}
