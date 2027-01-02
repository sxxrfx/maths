//! The window: one view that shows a page, finds clicks and keys in it, and hands each named item
//! to VoiceOver. The bar lies over it in a view of its own, and stays while the page scrolls.

use std::cell::{Cell, RefCell};

use maths::{
    launch,
    page::{Act, BAR, Item, LEAST, Laid, Shape, whole},
};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::{Retained, Weak},
    runtime::AnyObject,
};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityElement, NSBackingStoreType, NSColor, NSEvent,
    NSEventGestureAxis, NSEventModifierFlags, NSPanel, NSScrollView, NSScrollerStyle,
    NSTrackingArea, NSTrackingAreaOptions, NSView, NSWindowStyleMask,
};
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSArray, NSCopying, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use objc2_quartz_core::CALayer;
use serde_json::{Value, json};

use crate::{
    app,
    apple::name,
    covers,
    draw::{self, Sheet},
};

/// A page and its picture, in two parts.
pub struct Drawn {
    pub laid: Laid,
    /// The bar, with the first items.
    top: Sheet,
    /// The rest, which scrolls.
    pub sheet: Sheet,
}

impl Drawn {
    pub fn new(laid: Laid, dark: bool, scale: f64, moving: bool) -> Self {
        covers::read(&laid.items, scale);
        let (bar, rest) = laid.items.split_at(laid.bar);
        let tall = if bar.is_empty() { 0.0 } else { BAR };
        let size = |height| NSSize::new(laid.width, height);
        Self {
            top: Sheet::new(bar, size(tall), dark, scale, false),
            sheet: Sheet::new(rest, size(laid.height), dark, scale, moving),
            laid,
        }
    }

    /// The whole page as an image, however long it is.
    pub fn picture(&self) -> Retained<CGImage> {
        draw::whole_page(&self.sheet, &self.top)
    }

    /// Where an item is in the view, which shows the page from `top` on.
    fn place(&self, index: usize, top: f64) -> Option<NSRect> {
        let mut at = draw::rect(&self.laid.items.get(index)?.at);
        if index < self.laid.bar {
            at.origin.y += top;
        }
        Some(at)
    }

    /// The last item drawn at a point that answers the pointer.
    fn under(&self, at: NSPoint, top: f64) -> Option<usize> {
        let (items, bar) = (&self.laid.items, self.laid.bar);
        let over = at.y - top < self.top.size.height;
        let (from, to, y) = if over {
            (0, bar, at.y - top)
        } else {
            (bar, items.len(), at.y)
        };
        let under = |item: &Item| {
            let reacts = item.act.is_some() || matches!(item.shape, Shape::Cell(_));
            reacts && item.at.holds(at.x, y)
        };
        Some(from + items[from..to].iter().rposition(under)?)
    }

    fn touch(&self, hover: Option<usize>, focus: Option<usize>) {
        let (bar, rest) = self.laid.items.split_at(self.laid.bar);
        let first = |index: &usize| *index < bar.len();
        let later = |index: usize| index.checked_sub(bar.len());
        self.top
            .touch(bar, hover.filter(first), focus.filter(first));
        self.sheet
            .touch(rest, hover.and_then(later), focus.and_then(later));
    }
}

define_class!(
    /// The bar's picture. The view under it finds the clicks.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    pub struct BarView;

    unsafe impl NSObjectProtocol for BarView {}

    impl BarView {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool {
            true
        }

        #[unsafe(method_id(hitTest:))]
        fn hit(&self, _at: NSPoint) -> Option<Retained<NSView>> {
            None
        }

        #[unsafe(method(isAccessibilityElement))]
        fn is_element(&self) -> bool {
            false
        }
    }
);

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
            let on = self.ivars().hover.get();
            self.ivars().pressed.set(on);
            let high = self.convertPoint_fromView(event.locationInWindow(), None).y - self.top() < BAR;
            if let (None, true, Some(window)) = (on, high, self.window()) {
                window.performWindowDragWithEvent(event);
            }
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
            const BRACKET: u16 = 33;
            let held = event.modifierFlags();
            match event.keyCode() {
                BRACKET if held.contains(NSEventModifierFlags::Command) => app::press(&Act::Back),
                TAB if held.contains(NSEventModifierFlags::Shift) => self.move_focus(false),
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
                let items = page.iter().flat_map(|page| &page.laid.items);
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

impl BarView {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSView's own initializer, with a frame it accepts.
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        view.setLayer(Some(&CALayer::new()));
        view.setWantsLayer(true);
        view
    }
}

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
        self.with(|page| page.laid.items.get(index).map(|item| item.name.clone()))?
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

    /// How far the page is scrolled.
    pub fn top(&self) -> f64 {
        self.visibleRect().origin.y
    }

    /// Scrolls so that the page is shown from `top` on.
    pub fn scroll_to(&self, top: f64) {
        self.scrollPoint(NSPoint::new(0.0, top));
    }

    /// Scrolls no further than it takes to see the title of this name and the start of what is
    /// under it.
    pub fn reveal(&self, name: &str) {
        const UNDER: f64 = 150.0;
        let title = |item: &Item| item.name == name && matches!(item.shape, Shape::Text { .. });
        let at = self.with(|page| {
            let item = page.laid.items.iter().rfind(|item| title(item))?;
            let corner = NSPoint::new(item.at.x, item.at.y);
            Some(NSRect::new(corner, NSSize::new(item.at.w, UNDER)))
        });
        if let Some(at) = at.flatten() {
            self.scrollRectToVisible(at);
        }
    }

    /// Shows a page. The keyboard stays where it was if the same thing is still there.
    pub fn show(&self, page: Drawn, bar: &BarView) {
        let shown = self.ivars();
        shown.focus.set(self.focused().and_then(|name| {
            let here = |item: &Item| item.stops() && item.name == name;
            page.laid.items.iter().position(here)
        }));
        shown.hover.set(None);
        shown.pressed.set(None);
        // A short page still takes clicks and keys down to the window's foot.
        let room = self.enclosingScrollView();
        let room = room.map_or(0.0, |scroll| scroll.contentSize().height);
        let NSSize { width, height } = page.sheet.size;
        self.setFrameSize(NSSize::new(width, height.max(room)));
        bar.setFrameSize(page.top.size);
        if let Some(layer) = self.layer() {
            page.sheet.put_on(&layer);
        }
        if let Some(layer) = bar.layer() {
            page.top.put_on(&layer);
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
        self.with(|page| page.touch(shown.hover.get(), shown.focus.get()));
    }

    fn hover_at(&self, event: &NSEvent) {
        let at = self.convertPoint_fromView(event.locationInWindow(), None);
        let hover = self.with(|page| page.under(at, self.top())).flatten();
        if self.ivars().hover.replace(hover) != hover {
            self.touch();
        }
    }

    fn move_focus(&self, forward: bool) {
        let focus = self.ivars().focus.get();
        let next = self.with(|page| {
            let items = &page.laid.items;
            // A chart is one stop, on the part that is lit by itself.
            let stop = |index: &usize| match (whole(items, *index), &items[*index].shape) {
                (Some(whole), Shape::Cell(part)) => {
                    let Shape::Chart(chart) = &items[whole].shape else {
                        return false;
                    };
                    *part == chart.at && items[*index].stops()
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

    /// Goes to the next part of the chart the keyboard is on.
    fn move_part(&self, forward: bool) {
        let next = self.with(|page| {
            let items = &page.laid.items;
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
        const AROUND: f64 = 12.0;
        let Some(index) = index else { return };
        let place = self.with(|page| (page.place(index, self.top()), index < page.laid.bar));
        if let Some((Some(at), in_bar)) = place {
            self.ivars().focus.set(Some(index));
            if !in_bar {
                // Clear of the bar, which hides what is under it.
                let corner = NSPoint::new(at.origin.x, at.origin.y - BAR - AROUND);
                let size = NSSize::new(at.size.width, at.size.height + BAR + 2.0 * AROUND);
                self.scrollRectToVisible(NSRect::new(corner, size));
            }
            self.touch();
        }
    }

    /// Where the item with this name is, in the view.
    pub fn place_of(&self, name: &str) -> Option<NSRect> {
        self.with(|page| {
            let index = page.laid.items.iter().position(|item| item.name == name)?;
            page.place(index, self.top())
        })?
    }

    fn press(&self, index: Option<usize>) {
        let act: Option<Act> =
            index.and_then(|index| self.with(|page| page.laid.items.get(index)?.act.clone())?);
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
            let at = view.with(|page| page.place(self.ivars().index, view.top()));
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
    pub fn new(
        view: &PageView,
        bar: &BarView,
        size: NSSize,
        mtm: MainThreadMarker,
    ) -> Retained<Self> {
        // Without a title bar, its edges still make it larger and smaller.
        let style = NSWindowStyleMask::Borderless
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::NonactivatingPanel;
        // SAFETY: NSPanel's own initializer; the panel is kept by us, so it must not free itself.
        let panel: Retained<Self> = unsafe {
            let panel: Retained<Self> = msg_send![
                super(Self::alloc(mtm).set_ivars(())),
                initWithContentRect: NSRect::new(NSPoint::ZERO, size),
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
        panel.setContentMinSize(NSSize::new(LEAST.0, LEAST.1));

        let scroll = NSScrollView::new(mtm);
        scroll.setFrameSize(size);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        // One that lies over the page takes no width from it.
        scroll.setScrollerStyle(NSScrollerStyle::Overlay);
        scroll.setDocumentView(Some(view));
        scroll.addFloatingSubview_forAxis(bar, NSEventGestureAxis::Vertical);
        scroll.setWantsLayer(true);
        if let Some(layer) = scroll.layer() {
            layer.setCornerRadius(18.0);
            layer.setMasksToBounds(true);
        }
        panel.setContentView(Some(&scroll));
        panel.makeFirstResponder(Some(view));
        panel
    }

    /// The panel as it stands, with how far it is scrolled and what the keyboard is on.
    pub fn picture(&self) -> Option<Retained<CGImage>> {
        // SAFETY: the view around the content counts from the bottom, as an image does.
        let frame = unsafe { self.contentView()?.superview()? };
        let layer = frame.layer()?;
        Some(draw::picture(&layer, frame.bounds().size, 2.0, false))
    }

    /// The colour past the ends of the page, seen when scrolling runs over.
    pub fn past_the_ends(&self, paper: &NSColor) {
        let content = self.contentView();
        if let Some(scroll) = content.and_then(|content| content.downcast::<NSScrollView>().ok()) {
            scroll.setBackgroundColor(paper);
        }
    }
}
