//! The panel under the menu bar: one view that shows a page, finds clicks and keys in it, and
//! hands each named item to VoiceOver.

use std::cell::{Cell, RefCell};

use maths::{
    launch,
    page::{Act, Item, Shape, WIDTH, whole},
};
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
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSArray, NSCopying, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use objc2_quartz_core::CALayer;
use serde_json::{Value, json};

use crate::{
    app,
    apple::name,
    draw::{self, Sheet},
};

/// A page and its picture.
pub struct Drawn {
    pub items: Vec<Item>,
    pub sheet: Sheet,
}

impl Drawn {
    pub fn new((items, height): (Vec<Item>, f64), dark: bool, scale: f64, moving: bool) -> Self {
        let sheet = Sheet::new(&items, height, dark, scale, moving);
        Self { items, sheet }
    }
}

#[derive(Default)]
pub struct Shown {
    page: RefCell<Option<Drawn>>,
    voices: RefCell<Option<Retained<NSArray>>>,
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

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            app::look_changed();
        }

        #[unsafe(method(viewDidChangeBackingProperties))]
        fn screen_changed(&self) {
            app::look_changed();
        }

        #[unsafe(method(mouseMoved:))]
        fn moved(&self, event: &NSEvent) {
            self.hover_at(event);
        }

        #[unsafe(method(mouseExited:))]
        fn left(&self, _event: &NSEvent) {
            if self.ivars().hover.take().is_some() {
                self.touch();
            }
        }

        #[unsafe(method(mouseDown:))]
        fn down(&self, event: &NSEvent) {
            self.hover_at(event);
            if self.ivars().focus.take().is_some() {
                self.touch();
            }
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
            const LEFT: u16 = 123;
            const RIGHT: u16 = 124;
            match event.keyCode() {
                TAB if event.modifierFlags().contains(NSEventModifierFlags::Shift) => self.move_focus(false),
                TAB | DOWN => self.move_focus(true),
                UP => self.move_focus(false),
                LEFT => self.move_part(false),
                RIGHT => self.move_part(true),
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
                let page = shown.page.borrow();
                let items = page.iter().flat_map(|page| &page.items);
                let named = items.enumerate().filter(|(_, item)| !item.name.is_empty());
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
        // The view's own layer only holds the page's, so AppKit draws nothing of its own.
        view.setLayer(Some(&CALayer::new()));
        view.setWantsLayer(true);
        view
    }

    /// The page that is shown.
    pub fn with<T>(&self, work: impl FnOnce(&Drawn) -> T) -> Option<T> {
        self.ivars().page.borrow().as_ref().map(work)
    }

    /// What the keyboard is on.
    pub fn focused(&self) -> Option<String> {
        let index = self.ivars().focus.get()?;
        self.with(|page| page.items.get(index).map(|item| item.name.clone()))?
    }

    /// Every item as VoiceOver finds it: what it is, what it says, and its place in the window.
    pub fn heard(&self) -> Vec<Value> {
        let voice = |voice: &Voice| {
            let text = |text: Option<Retained<NSString>>| text.map(|text| text.to_string());
            let said = voice.accessibilityValue().map(|value| {
                // SAFETY: `description` returns a string for every object.
                let said: Retained<NSString> = unsafe { msg_send![&*value, description] };
                said.to_string()
            });
            let at = voice.accessibilityFrame().size;
            json!({
                "role": text(voice.accessibilityRole()),
                "name": text(voice.accessibilityLabel()).or(said),
                "size": [at.width, at.height],
            })
        };
        self.voices().iter().map(|one| voice(one)).collect()
    }

    /// Presses an item the way VoiceOver does.
    pub fn speak_to(&self, wanted: &str) -> bool {
        let named = |voice: &&Retained<Voice>| {
            let name = voice.accessibilityLabel();
            name.is_some_and(|name| name.to_string() == wanted)
        };
        let voices = self.voices();
        let voice = voices.iter().find(named);
        voice.is_some_and(|voice| voice.accessibilityPerformPress())
    }

    fn voices(&self) -> Vec<Retained<Voice>> {
        let all = self.accessibilityChildren();
        let all = all.iter().flat_map(|all| all.iter());
        all.filter_map(|one| one.downcast::<Voice>().ok()).collect()
    }

    /// Shows a page. The keyboard stays where it was if the same thing is still there.
    pub fn show(&self, page: Drawn) {
        let shown = self.ivars();
        shown.focus.set(self.focused().and_then(|name| {
            let here = |item: &Item| item.stops() && item.name == name;
            page.items.iter().position(here)
        }));
        shown.hover.set(None);
        shown.pressed.set(None);
        self.setFrameSize(NSSize::new(WIDTH, page.sheet.height));
        if let Some(layer) = self.layer() {
            page.sheet.put_on(&layer);
        }
        *shown.page.borrow_mut() = Some(page);
        *shown.voices.borrow_mut() = None;
        if shown.focus.get().is_some() {
            self.touch();
        }
    }

    /// Shows what the pointer and the keyboard are on now.
    fn touch(&self) {
        let shown = self.ivars();
        self.with(|page| {
            page.sheet
                .touch(&page.items, shown.hover.get(), shown.focus.get());
        });
    }

    fn hover_at(&self, event: &NSEvent) {
        let at = self.convertPoint_fromView(event.locationInWindow(), None);
        // The last drawn is on top.
        let under = |item: &Item| {
            let reacts = item.act.is_some() || matches!(item.shape, Shape::Cell(_));
            reacts && item.at.holds(at.x, at.y)
        };
        let hover = self.with(|page| page.items.iter().rposition(under));
        let hover = hover.flatten();
        if self.ivars().hover.replace(hover) != hover {
            self.touch();
        }
    }

    fn move_focus(&self, forward: bool) {
        let focus = self.ivars().focus.get();
        let next = self.with(|page| {
            let items = &page.items;
            // A map or chart is one stop, on the part that is lit by itself.
            let stop = |index: &usize| match (whole(items, *index), &items[*index].shape) {
                (Some(whole), Shape::Cell(part)) => {
                    let at = match &items[whole].shape {
                        Shape::Map(map) => map.at,
                        Shape::Chart(chart) => chart.at,
                        _ => return false,
                    };
                    *part == at && items[*index].stops()
                }
                _ => items[*index].stops(),
            };
            let stops: Vec<usize> = (0..items.len()).filter(stop).collect();
            let at = focus.and_then(|focus| {
                let own = |stop: usize| {
                    let group = whole(items, focus);
                    stop == focus || group.is_some() && whole(items, stop) == group
                };
                stops.iter().position(|&stop| own(stop))
            });
            let next = match (at, forward) {
                (None, true) => 0,
                (None, false) => stops.len().checked_sub(1)?,
                (Some(at), true) => (at + 1) % stops.len(),
                (Some(at), false) => (at + stops.len() - 1) % stops.len(),
            };
            stops.get(next).copied()
        });
        self.focus_on(next.flatten());
    }

    /// Goes to the next part of the map or chart the keyboard is on.
    fn move_part(&self, forward: bool) {
        let next = self.with(|page| {
            let items = &page.items;
            let focus = self.ivars().focus.get()?;
            let own = whole(items, focus)?;
            let part = |index: &usize| whole(items, *index) == Some(own) && items[*index].stops();
            if forward {
                (focus + 1..items.len()).find(part)
            } else {
                (0..focus).rev().find(part)
            }
        });
        self.focus_on(next.flatten());
    }

    fn focus_on(&self, index: Option<usize>) {
        let at = index.and_then(|index| {
            self.with(|page| page.items.get(index).map(|item| draw::rect(&item.at)))?
        });
        if let Some(at) = at {
            self.ivars().focus.set(index);
            self.scrollRectToVisible(at);
            self.touch();
        }
    }

    fn press(&self, index: Option<usize>) {
        let act: Option<Act> =
            index.and_then(|index| self.with(|page| page.items.get(index)?.act.clone())?);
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
            let at = view.with(|page| page.items.get(self.ivars().index).map(|item| draw::rect(&item.at)));
            let Some(at) = at.flatten() else { return NSRect::ZERO };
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
            // Not when it is tried out: the user may be typing.
            !launch::trying_out()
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
        panel.setLevel(objc2_app_kit::NSPopUpMenuWindowLevel);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(true);
        panel.setHidesOnDeactivate(false);
        panel.hold(view);
        panel
    }

    /// Puts something in the panel, with round corners.
    fn hold(&self, content: &NSView) {
        content.setWantsLayer(true);
        if let Some(layer) = content.layer() {
            // Round enough to run beside the corners of the tiles in it.
            layer.setCornerRadius(26.0);
            layer.setMasksToBounds(true);
        }
        self.setContentView(Some(content));
    }

    /// The panel as it stands, with how far it is scrolled and what the keyboard is on.
    pub fn picture(&self) -> Option<Retained<CGImage>> {
        // SAFETY: the view around the content counts from the bottom, as an image does.
        let frame = unsafe { self.contentView()?.superview()? };
        let layer = frame.layer()?;
        Some(draw::picture(&layer, frame.bounds().size, 2.0, false))
    }

    /// Lets a page that is taller than its place scroll, which most never are.
    pub fn scroll(&self, view: &PageView, tall: bool, paper: &NSColor) {
        let scroll = self
            .contentView()
            .and_then(|content| content.downcast::<NSScrollView>().ok());
        match (scroll, tall) {
            (None, true) => {
                let scroll = NSScrollView::new(self.mtm());
                scroll.setHasVerticalScroller(true);
                scroll.setAutohidesScrollers(true);
                scroll.setBackgroundColor(paper);
                view.removeFromSuperview();
                scroll.setDocumentView(Some(view));
                self.hold(&scroll);
            }
            // The colour past the ends of the page, seen when scrolling runs over.
            (Some(scroll), true) => scroll.setBackgroundColor(paper),
            (Some(scroll), false) => {
                scroll.setDocumentView(None);
                self.hold(view);
            }
            (None, false) => return,
        }
        self.makeFirstResponder(Some(view));
    }
}
