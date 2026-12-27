//! The app: the panel, the square in the menu bar for those who keep it there, and the answers
//! it gives agents. Unless it is kept, it ends when its panel closes.

use std::{
    cell::{Cell, OnceCell, RefCell},
    os::unix::net::UnixListener,
    path::{Path, PathBuf},
    ptr::{self, NonNull},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchTime};
use maths::{
    args::Args,
    colours::colours,
    command, launch,
    page::{self, Act, Content, Item, Page, WIDTH},
    plan,
    record::Record,
    socket,
    store::{self, Error, Result, Store, refuse},
    today::Today,
};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBezierPath,
    NSBitmapImageFileType, NSBitmapImageRep, NSColor, NSControlStateValueOff,
    NSControlStateValueOn, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSImage,
    NSMenu, NSMenuItem, NSScreen, NSStatusBar, NSStatusBarButton, NSStatusItem, NSWorkspace,
};
use objc2_core_graphics::CGImage;
use objc2_foundation::{
    NSArray, NSDictionary, NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol,
    NSPoint, NSRect, NSSize, NSString, NSTimer, NSURL, NSUserDefaults,
};
use objc2_quartz_core::CATransaction;
use serde_json::{Value, json};

use crate::{
    apple::{self, name},
    cli, draw, system,
    view::{Drawn, PageView, Panel},
};

/// How long the app waits for an agent's next question before it ends.
const PATIENCE: Duration = Duration::from_secs(600);

/// Far to the left of every screen. There macOS draws a panel for `maths drive`, and nobody sees it.
const NOWHERE: f64 = -30_000.0;

thread_local! {
    static APP: OnceCell<Retained<App>> = const { OnceCell::new() };
}

/// Runs `work` with the app. Every caller is on the main thread, which is where the app lives.
fn with<T>(work: impl FnOnce(&App) -> T) -> Option<T> {
    APP.with(|app| app.get().map(|app| work(app)))
}

pub fn refresh() {
    with(App::refresh);
}

pub fn show() {
    with(|app| app.show(true));
}

/// Draws the page again if it was drawn for another screen, or for day when it is night.
pub fn look_changed() {
    with(App::look_again);
}

pub fn hide() {
    with(App::hide);
}

pub fn lost_keyboard() {
    with(|app| {
        // A menu of our own takes the keyboard for a moment.
        if !app.ivars().menu_open.get() {
            app.hide();
        }
    });
}

pub fn press(act: &Act) {
    with(|app| {
        let notice = app.act(act).err().map(|error| error.to_string());
        app.ivars().notice.replace(notice);
        app.refresh();
    });
}

struct Window {
    panel: Retained<Panel>,
    view: Retained<PageView>,
    /// Keeps the running clock right while the panel is open.
    tick: Retained<NSTimer>,
}

/// What a line of the menu does.
#[derive(Clone)]
enum Choice {
    Run(Vec<String>),
    Login(bool),
    Folder,
    Quit,
}

/// The square in the menu bar. An app that is tried out only thinks it has one: the user's menu bar
/// is not for that.
struct Square(Option<Retained<NSStatusItem>>);

impl Square {
    fn button(&self, mtm: MainThreadMarker) -> Option<Retained<NSStatusBarButton>> {
        self.0.as_ref()?.button(mtm)
    }
}

pub struct State {
    home: PathBuf,
    page: RefCell<Page>,
    /// The chapter or course that was picked on the page.
    picked: RefCell<Option<String>>,
    /// The last thing that went wrong, until the next press.
    notice: RefCell<Option<String>>,
    window: RefCell<Option<Window>>,
    /// The first page, until it can be shown.
    first: RefCell<Option<Drawn>>,
    /// The square in the menu bar, for those who keep it there.
    status: RefCell<Option<Square>>,
    choices: RefCell<Vec<Choice>>,
    menu_open: Cell<bool>,
    hidden_at: Cell<Option<Instant>>,
    /// The reminder macOS was last asked for, so that it is asked once for each.
    reminder: RefCell<Option<String>>,
    /// Books and threads that are still being opened.
    opening: Cell<usize>,
    /// When an agent last asked something.
    asked: Cell<Option<Instant>>,
    /// Sessions today, as far as the open panel knows.
    sessions: Cell<Option<i64>>,
    /// A session ended while the panel was open, and its result is shown until the next begins.
    ended: Cell<bool>,
    /// Pages whose charts have appeared before; they are simply there from then on.
    seen: RefCell<Vec<Page>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = State]
    pub struct App;

    unsafe impl NSObjectProtocol for App {}

    unsafe impl NSApplicationDelegate for App {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launched(&self, _note: &NSNotification) {
            self.settle();
        }

        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopened(&self, _app: &NSApplication, _visible: bool) -> bool {
            self.show(true);
            false
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn ending(&self, _note: &NSNotification) {
            socket::close(&self.ivars().home);
        }
    }

    impl App {
        #[unsafe(method(clicked:))]
        fn clicked(&self, _sender: Option<&AnyObject>) {
            let event = NSApplication::sharedApplication(self.mtm()).currentEvent();
            if event.is_some_and(|event| event.r#type() == NSEventType::RightMouseDown) {
                self.menu();
                return;
            }
            // The click that closes an open panel takes its keyboard first, and must not reopen it.
            let just_hidden = self.ivars().hidden_at.get().is_some_and(|at| at.elapsed() < Duration::from_millis(250));
            if self.ivars().window.borrow().is_some() {
                self.hide();
            } else if !just_hidden {
                self.show(true);
            }
        }

        #[unsafe(method(chosen:))]
        fn chosen(&self, item: &NSMenuItem) {
            let choice = usize::try_from(item.tag()).ok().and_then(|tag| self.ivars().choices.borrow().get(tag).cloned());
            if let Some(choice) = choice {
                self.choose(choice);
            }
        }

        /// macOS gives the square its place a moment after it is made, and moves it for others.
        #[unsafe(method(squareMoved:))]
        fn square_moved(&self, _note: Option<&NSNotification>) {
            self.hang();
        }

        #[unsafe(method(dayChanged:))]
        fn day_changed(&self, _note: Option<&NSNotification>) {
            // Arrives on another thread.
            DispatchQueue::main().exec_async(|| {
                // Whoever allowed reminders after the question had waited too long gets them now.
                _ = with(|app| app.ivars().reminder.take());
                refresh();
            });
        }
    }
);

/// What another thread gets ready while macOS starts the app.
struct First {
    listener: Result<UnixListener>,
    page: Option<Drawn>,
    kept: bool,
}

impl First {
    fn new(home: &PathBuf, quiet: bool) -> Self {
        let listener = socket::listen(home);
        let read = read(home);
        let kept = read.as_ref().is_ok_and(|(store, _)| kept(&store.record));
        let page = (!quiet && listener.is_ok()).then(|| {
            apple::load(apple::APP_KIT);
            let page = lay_out(home, &Page::Today, false, None, None, &read);
            // Both are looked at again once the app can say what is true.
            Drawn::new(page, system::dark(), 2.0, false)
        });
        Self {
            listener,
            page,
            kept,
        }
    }
}

/// Whether the square stays in the menu bar, and the app with it.
fn kept(record: &Record) -> bool {
    record.setting("menu-bar").is_some()
}

impl App {
    /// Opens the app and returns when it ends.
    pub fn open_and_run(mtm: MainThreadMarker) {
        // For an agent, the panel waits until it is asked for.
        let quiet = std::env::var_os("MATHS_QUIET").is_some();
        let home = store::home();
        let first = {
            let home = home.clone();
            thread::spawn(move || First::new(&home, quiet))
        };
        // Half of a start is waiting for the window server to answer. Asked before AppKit is there
        // to ask, it answers sooner.
        thread::spawn(apple::greet_the_screen);
        apple::load(apple::APP_KIT);
        let shared = NSApplication::sharedApplication(mtm);
        let this = Self::alloc(mtm).set_ivars(State {
            home,
            page: RefCell::new(Page::Today),
            picked: RefCell::default(),
            notice: RefCell::default(),
            window: RefCell::default(),
            first: RefCell::default(),
            status: RefCell::default(),
            choices: RefCell::default(),
            menu_open: Cell::new(false),
            hidden_at: Cell::new(None),
            reminder: RefCell::default(),
            opening: Cell::new(0),
            asked: Cell::new(None),
            sessions: Cell::new(None),
            ended: Cell::new(false),
            seen: RefCell::default(),
        });
        // SAFETY: NSObject's own initializer.
        let app: Retained<Self> = unsafe { msg_send![super(this), init] };
        shared.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        shared.setDelegate(Some(ProtocolObject::from_ref(&*app)));
        APP.with(|slot| _ = slot.set(app.clone()));

        let first = first
            .join()
            .expect("the first page is made without a panic");
        match first.listener {
            Ok(listener) => listen(listener),
            Err(error) => {
                cli::complain(&error);
                std::process::exit(1);
            }
        }
        if quiet {
            app.wait_for_more();
        }
        app.ivars().first.replace(first.page);
        // macOS can say whether it opened the app at login only later, and only those who keep
        // the square want nothing but the square then.
        if !first.kept {
            app.show_first();
        }
        shared.run();
    }

    /// Shows the page that was made while the app started, if it was opened by hand.
    fn show_first(&self) {
        if let Some(page) = self.ivars().first.take() {
            self.open_panel(page);
            self.to_front(false);
        }
    }

    /// The rest of the start, for which nobody has to wait.
    fn settle(&self) {
        // SAFETY: the app outlives the notification centre's use of it and answers `dayChanged:`.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                self,
                sel!(dayChanged:),
                Some(name(c"NSCalendarDayChangedNotification")),
                None,
            );
        }
        if !system::opened_at_login() {
            self.show_first();
        }
        self.ivars().first.take();
        if let Some(window) = &*self.ivars().window.borrow() {
            window.panel.setTitle(&NSString::from_str("Maths"));
        }
        if self.ivars().window.borrow().is_some() {
            // The panel takes the keyboard only now, when macOS has made the app ready for it.
            self.to_front(true);
            self.look_again();
        }
        DispatchQueue::main().exec_async(|| {
            _ = with(|app| {
                let read = read(&app.ivars().home);
                app.mark(&read);
                app.watch(&read);
            });
        });
    }

    /// Puts the square in the menu bar.
    fn put_square(&self) {
        if launch::trying_out() {
            self.ivars().status.replace(Some(Square(None)));
            return;
        }
        let status = NSStatusBar::systemStatusBar()
            .statusItemWithLength(objc2_app_kit::NSSquareStatusItemLength);
        if let Some(button) = status.button(self.mtm()) {
            // SAFETY: the app outlives the button and answers `clicked:`.
            unsafe {
                button.setTarget(Some(self));
                button.setAction(Some(sel!(clicked:)));
            }
            button.sendActionOn(NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown);
            // SAFETY: the app outlives the window and answers `squareMoved:`.
            unsafe {
                NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                    self,
                    sel!(squareMoved:),
                    Some(name(c"NSWindowDidMoveNotification")),
                    button.window().as_deref().map(AsRef::as_ref),
                );
            }
        }
        self.ivars().status.replace(Some(Square(Some(status))));
    }

    // ---- When it ends --------------------------------------------------------

    /// Ends the app once nothing needs it. With its panel closed it has nothing to do: macOS
    /// keeps the reminder, and the next opening reads the data again.
    fn rest(&self) {
        let state = self.ivars();
        let waits = state.asked.get().is_some_and(|at| at.elapsed() < PATIENCE);
        let needed = state.window.borrow().is_some()
            || state.status.borrow().is_some()
            || state.opening.get() > 0
            || waits;
        if !needed {
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
    }

    /// An agent that asked something may ask more.
    fn wait_for_more(&self) {
        self.ivars().asked.set(Some(Instant::now()));
        let then = DispatchTime::NOW.time(PATIENCE.as_nanos().try_into().unwrap_or(i64::MAX));
        let _ = DispatchQueue::main().after(then, || _ = with(App::rest));
    }

    // ---- The page ------------------------------------------------------------

    /// Whether it is night, and how many pixels a point has.
    fn look(&self) -> (bool, f64) {
        let look = NSApplication::sharedApplication(self.mtm()).effectiveAppearance();
        let dark = name(c"NSAppearanceNameDarkAqua");
        let names = NSArray::from_slice(&[name(c"NSAppearanceNameAqua"), dark]);
        let best = look.bestMatchFromAppearancesWithNames(&names);
        let window = self.ivars().window.borrow();
        let scale = window
            .as_ref()
            .map(|window| window.panel.backingScaleFactor());
        (
            best.is_some_and(|best| &*best == dark),
            scale.unwrap_or(2.0),
        )
    }

    fn look_again(&self) {
        let look = self.look();
        let window = self.ivars().window.borrow();
        let drawn = window.as_ref().and_then(|window| {
            let page = |page: &Drawn| (page.sheet.dark, page.sheet.scale);
            window.view.with(page)
        });
        drop(window);
        if drawn.is_some_and(|drawn| drawn != look) {
            self.refresh();
        }
    }

    /// Lays the current page out.
    fn page(&self, read: &Result<(Store, Today)>) -> (Vec<Item>, f64) {
        let state = self.ivars();
        lay_out(
            &state.home,
            &state.page.borrow(),
            state.ended.get(),
            state.picked.borrow().as_deref(),
            state.notice.borrow().as_deref(),
            read,
        )
    }

    fn refresh(&self) {
        let read = read(&self.ivars().home);
        self.mark(&read);
        if self.ivars().window.borrow().is_none() {
            return;
        }
        let result = self.watch(&read) && *self.ivars().page.borrow() == Page::Today;
        let (items, height) = self.page(&read);
        let look = self.look();
        let same =
            |page: &Drawn| page.items == items && (page.sheet.dark, page.sheet.scale) == look;
        let window = self.ivars().window.borrow();
        let same = window.as_ref().and_then(|window| window.view.with(same));
        drop(window);
        // The clock asks every few seconds, and mostly nothing is new.
        if same != Some(true) {
            let moving = (self.first_time() || result) && !system::still();
            self.fit(Drawn::new((items, height), look.0, look.1, moving));
        }
    }

    /// Whether a session ended since the last look.
    fn watch(&self, read: &Result<(Store, Today)>) -> bool {
        let state = self.ivars();
        let Ok((_, today)) = read else { return false };
        let before = state.sessions.replace(Some(today.done));
        let result = before.is_some_and(|before| today.done > before);
        let undone = before.is_some_and(|before| today.done < before);
        if result || undone || today.clock.is_some() {
            state.ended.set(result);
        }
        result
    }

    /// Whether this page has charts that nobody has seen yet.
    fn first_time(&self) -> bool {
        let page = self.ivars().page.borrow();
        let mut seen = self.ivars().seen.borrow_mut();
        let first = matches!(*page, Page::Subject(_) | Page::Courses) && !seen.contains(&page);
        if first {
            seen.push(page.clone());
        }
        first
    }

    /// Keeps the square in the menu bar, and the reminder with macOS, as the data says.
    fn mark(&self, read: &Result<(Store, Today)>) {
        let state = self.ivars();
        if let Ok((store, today)) = read {
            let has = state.status.borrow().is_some();
            if kept(&store.record) != has {
                if has {
                    let status = state.status.take();
                    if let Some(Square(Some(status))) = status {
                        NSStatusBar::systemStatusBar().removeStatusItem(&status);
                    }
                    self.rest();
                } else {
                    self.put_square();
                }
            }
            self.keep_reminder(store, today);
        }
        let status = state.status.borrow();
        let Some(button) = status.as_ref().and_then(|status| status.button(self.mtm())) else {
            return;
        };
        let (share, name) = match read {
            Ok((_, today)) if today.target > 0 => {
                #[expect(clippy::cast_precision_loss, reason = "a day has a handful of blocks")]
                let share = (today.done as f64 / today.target as f64).min(1.0);
                (
                    share,
                    format!("Maths, {} of {} blocks done", today.done, today.target),
                )
            }
            Ok(_) => (0.0, "Maths, free day".into()),
            Err(_) => (0.0, "Maths".into()),
        };
        button.setImage(Some(&icon(share)));
        button.setToolTip(Some(&NSString::from_str(&name)));
        // SAFETY: a plain setter every view has.
        unsafe { msg_send![&*button, setAccessibilityLabel: &*NSString::from_str(&name)] }
    }

    fn keep_reminder(&self, store: &Store, today: &Today) {
        let state = self.ivars();
        let reminder = system::Reminder::plan(&store.record, today);
        // Without the square the app is hardly ever open when a reminder is clicked, and macOS
        // opens it then.
        if reminder.is_some() && state.status.borrow().is_some() {
            system::hear_clicks();
        }
        let words = reminder.map_or_else(String::new, |reminder| reminder.words());
        if state.reminder.borrow().as_ref() == Some(&words) {
            return;
        }
        let asking = system::ask_again(&state.home, &words);
        state.reminder.replace(Some(words));
        let Some(mut asking) = asking else { return };
        thread::spawn(move || {
            if asking.wait().is_ok_and(|status| !status.success()) {
                DispatchQueue::main().exec_async(|| {
                    _ = with(|app| {
                        let state = app.ivars();
                        if state.window.borrow().is_some() {
                            state.notice.replace(Some(system::REFUSED.into()));
                            app.refresh();
                        }
                    })
                });
            }
        });
    }

    // ---- The panel -----------------------------------------------------------

    /// Opens the panel. Only a person's click gives it the keyboard; an agent's leaves it alone.
    fn show(&self, keyboard: bool) {
        if self.ivars().window.borrow().is_none() {
            let read = read(&self.ivars().home);
            self.mark(&read);
            self.watch(&read);
            let look = self.look();
            self.open_panel(Drawn::new(self.page(&read), look.0, look.1, false));
        }
        self.to_front(keyboard);
    }

    fn open_panel(&self, page: Drawn) {
        let view = PageView::new(self.mtm());
        let panel = Panel::new(&view, self.mtm());
        let every = RcBlock::new(|_: NonNull<NSTimer>| refresh());
        // SAFETY: the timer runs on the main run loop, where the block belongs.
        let tick =
            unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(20.0, true, &every) };
        self.ivars()
            .window
            .replace(Some(Window { panel, view, tick }));
        self.fit(page);
    }

    fn to_front(&self, keyboard: bool) {
        if let Some(window) = &*self.ivars().window.borrow() {
            if launch::trying_out() {
                window.panel.setLevel(objc2_app_kit::NSNormalWindowLevel);
                window.panel.orderBack(None);
            } else if keyboard {
                window.panel.makeKeyAndOrderFront(None);
            } else {
                window.panel.orderFrontRegardless();
            }
        }
        // Now, and not when the app next has nothing to do.
        CATransaction::flush();
        say_first_drawing();
    }

    /// Closes the panel and frees it; the next one opens on today.
    fn hide(&self) {
        let window = self.ivars().window.borrow_mut().take();
        if let Some(window) = window {
            window.tick.invalidate();
            window.panel.orderOut(None);
            self.ivars().hidden_at.set(Some(Instant::now()));
            self.ivars().page.replace(Page::Today);
            self.ivars().picked.take();
            self.ivars().notice.take();
            self.ivars().sessions.take();
            self.ivars().ended.take();
            // Whatever closed it may still have something to do.
            DispatchQueue::main().exec_async(|| _ = with(App::rest));
        }
    }

    /// Gives the panel its page.
    fn fit(&self, page: Drawn) {
        if let Some(Window { panel, view, .. }) = &*self.ivars().window.borrow() {
            let paper = colours(page::Ground::Paper, page.sheet.dark).back;
            let paper = system::colour(paper);
            let tall = page.sheet.height > self.room().1;
            view.show(page);
            panel.scroll(view, tall, &paper);
        }
        self.hang();
    }

    /// The middle of the square in the menu bar and its screen, once macOS has put it there.
    fn square(&self) -> Option<(f64, NSRect)> {
        let status = self.ivars().status.borrow();
        let window = status.as_ref()?.button(self.mtm())?.window()?;
        let (at, screen) = (window.frame(), window.screen()?);
        let top = screen.frame().origin.y + screen.frame().size.height;
        (at.origin.y + at.size.height > top - 4.0)
            .then(|| (at.origin.x + at.size.width / 2.0, screen.visibleFrame()))
    }

    /// Where the panel's middle goes, how tall it can be, and the part of the screen it has.
    /// It hangs under the square, or where the square was the last time, or else in the corner.
    fn room(&self) -> (f64, f64, NSRect) {
        let place = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str("square");
        let kept = place.doubleForKey(&key);
        let square = self.square();
        if let Some((middle, _)) = square.filter(|(middle, _)| *middle != kept) {
            place.setDouble_forKey(middle, &key);
        }
        let (middle, screen) = square.unwrap_or_else(|| {
            let screen = NSScreen::mainScreen(self.mtm());
            let screen = screen.map_or(NSRect::ZERO, |screen| screen.visibleFrame());
            let has = self.ivars().status.borrow().is_some();
            (if has && kept > 0.0 { kept } else { f64::MAX }, screen)
        });
        (middle, screen.size.height - 16.0, screen)
    }

    fn hang(&self) {
        let window = self.ivars().window.borrow();
        let Some(Window { panel, view, .. }) = &*window else {
            return;
        };
        let (middle, most, screen) = self.room();
        let tall = view
            .with(|page| page.sheet.height)
            .unwrap_or(most)
            .min(most);
        let right = screen.origin.x + screen.size.width - WIDTH - 8.0;
        let mut x = (middle - WIDTH / 2.0).min(right).max(screen.origin.x + 8.0);
        if launch::trying_out() {
            x = NOWHERE;
        }
        let y = screen.origin.y + screen.size.height - 6.0 - tall;
        let at = NSRect::new(NSPoint::new(x, y), NSSize::new(WIDTH, tall));
        if panel.frame() != at {
            panel.setFrame_display(at, false);
            panel.invalidateShadow();
        }
    }

    // ---- What a press does ---------------------------------------------------

    fn act(&self, act: &Act) -> Result<String> {
        match act {
            Act::Run(words) => self.run(words),
            Act::Go(page) => {
                self.ivars().page.replace(page.clone());
                self.ivars().picked.take();
                Ok("Opened.".into())
            }
            Act::Pick(name) => {
                // Picking the same one again puts it away.
                let mut picked = self.ivars().picked.borrow_mut();
                *picked = Some(name.clone()).filter(|name| picked.as_ref() != Some(name));
                Ok("Done.".into())
            }
            Act::Web(link) => {
                self.open(vec![launch::Target::Web(link.clone())], None, false);
                Ok(format!("Opening {link}"))
            }
            Act::Menu => {
                self.menu();
                Ok("Done.".into())
            }
        }
    }

    fn run(&self, words: &[String]) -> Result<String> {
        let output = command::run(&self.ivars().home, words, false)?;
        if !output.open.is_empty() {
            let record = Store::open(&self.ivars().home)?.record;
            let both = words[0] == "start" && record.setting("side-by-side") != Some("off");
            let profile = record.setting("browser-profile").map(Into::into);
            self.open(output.open, profile, both);
        }
        Ok(output.text)
    }

    /// Opens links away from the main thread, since other apps may take their time.
    fn open(&self, targets: Vec<launch::Target>, profile: Option<String>, side_by_side: bool) {
        let screen = NSScreen::mainScreen(self.mtm()).filter(|_| side_by_side);
        let screen = screen.map(|screen| {
            // From AppKit's bottom left to the top left that other tools count from.
            let (whole, free) = (screen.frame(), screen.visibleFrame());
            let y = whole.size.height - free.origin.y - free.size.height;
            launch::Area {
                x: free.origin.x,
                y,
                width: free.size.width,
                height: free.size.height,
            }
        });
        let opening = &self.ivars().opening;
        opening.set(opening.get() + 1);
        thread::spawn(move || {
            let failed = launch::open(&targets, profile.as_deref());
            if let (None, Some(screen), 2) = (&failed, screen, targets.len()) {
                launch::side_by_side(screen);
            }
            DispatchQueue::main().exec_async(move || _ = with(|app| app.opened(failed)));
        });
    }

    fn opened(&self, failed: Option<String>) {
        let state = self.ivars();
        state.opening.set(state.opening.get() - 1);
        if failed.is_some() {
            state.notice.replace(failed);
            // The panel closed when the other app came forward, and what went wrong would end
            // with the app.
            if state.status.borrow().is_none() && state.asked.get().is_none() {
                self.show(false);
            }
            self.refresh();
        }
        self.rest();
    }

    fn choose(&self, choice: Choice) {
        let done = match choice {
            Choice::Run(words) => self.run(&words).map(drop),
            Choice::Login(on) => system::open_at_login(on),
            Choice::Folder if launch::trying_out() => Ok(()),
            Choice::Folder => {
                let folder = NSURL::fileURLWithPath(&NSString::from_str(
                    &self.ivars().home.to_string_lossy(),
                ));
                NSWorkspace::sharedWorkspace().openURL(&folder);
                Ok(())
            }
            Choice::Quit => {
                NSApplication::sharedApplication(self.mtm()).terminate(None);
                Ok(())
            }
        };
        self.ivars()
            .notice
            .replace(done.err().map(|error| error.to_string()));
        self.refresh();
    }

    // ---- The menu ------------------------------------------------------------

    /// The menu with everything it offers, which nobody sees yet.
    fn build_menu(&self) -> Retained<NSMenu> {
        let mut choices = Vec::new();
        let menu = NSMenu::new(self.mtm());
        // Without data there is nothing to set.
        if let Ok(store) = Store::open(&self.ivars().home) {
            self.settings(&menu, &store.record, &mut choices);
        }
        if let Some(on) = system::login() {
            self.line(
                &menu,
                "Open at Login",
                Some(on),
                Choice::Login(!on),
                &mut choices,
            );
        }
        self.line(
            &menu,
            "Show Study Data in Finder",
            None,
            Choice::Folder,
            &mut choices,
        );
        menu.addItem(&NSMenuItem::separatorItem(self.mtm()));
        self.line(&menu, "Quit Maths", None, Choice::Quit, &mut choices);
        self.ivars().choices.replace(choices);
        menu
    }

    fn menu(&self) {
        // An open menu is drawn above everything, also above what the user is doing.
        if launch::trying_out() {
            return;
        }
        let menu = self.build_menu();
        self.ivars().menu_open.set(true);
        let window = self
            .ivars()
            .window
            .borrow()
            .as_ref()
            .map(|window| window.view.clone());
        if let Some(view) = window {
            menu.popUpMenuPositioningItem_atLocation_inView(
                None,
                NSPoint::new(WIDTH - 180.0, 48.0),
                Some(&view),
            );
        } else if let Some(button) = self
            .ivars()
            .status
            .borrow()
            .as_ref()
            .and_then(|status| status.button(self.mtm()))
        {
            menu.popUpMenuPositioningItem_atLocation_inView(
                None,
                NSPoint::new(0.0, 26.0),
                Some(&button),
            );
        }
        self.ivars().menu_open.set(false);
    }

    fn settings(&self, menu: &NSMenu, record: &Record, choices: &mut Vec<Choice>) {
        let run = |words: Vec<String>| Choice::Run(words);
        let pace = plan::pace(record);
        let most = pace.iter().copied().max().unwrap_or(3).max(1);
        let pace_words = |pace: [i64; 7]| {
            std::iter::once("pace".to_owned())
                .chain(pace.iter().map(ToString::to_string))
                .collect::<Vec<_>>()
        };

        let days = self.submenu(menu, "Study Days");
        for (day, name) in [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ]
        .into_iter()
        .enumerate()
        {
            let mut changed = pace;
            changed[day] = if pace[day] > 0 { 0 } else { most };
            self.line(
                &days,
                name,
                Some(pace[day] > 0),
                run(pace_words(changed)),
                choices,
            );
        }
        let blocks = self.submenu(menu, "Blocks a Day");
        for count in 1..=5 {
            let changed = pace.map(|blocks| if blocks > 0 { count } else { 0 });
            self.line(
                &blocks,
                &count.to_string(),
                Some(count == most),
                run(pace_words(changed)),
                choices,
            );
        }
        if record.setting("ease").is_some() {
            self.line(
                menu,
                "Ease In, One More Block Each Week",
                Some(true),
                run(vec!["ease".into(), "off".into()]),
                choices,
            );
        }
        menu.addItem(&NSMenuItem::separatorItem(self.mtm()));
        let setting =
            |key: &str, value: &str| run(vec!["setting".into(), key.into(), value.into()]);
        let reminded = record.setting("remind");
        let title = format!(
            "Remind Me at {} on Study Days",
            reminded.unwrap_or(system::REMIND_AT)
        );
        self.line(
            menu,
            &title,
            Some(reminded.is_some()),
            setting(
                "remind",
                if reminded.is_some() {
                    "off"
                } else {
                    system::REMIND_AT
                },
            ),
            choices,
        );
        let beside = record.setting("side-by-side") != Some("off");
        self.line(
            menu,
            "Book and Tutor Side by Side",
            Some(beside),
            setting("side-by-side", if beside { "off" } else { "on" }),
            choices,
        );
        let kept = kept(record);
        self.line(
            menu,
            "Keep in the Menu Bar",
            Some(kept),
            setting("menu-bar", if kept { "off" } else { "on" }),
            choices,
        );
    }

    fn submenu(&self, menu: &NSMenu, title: &str) -> Retained<NSMenu> {
        let item = NSMenuItem::new(self.mtm());
        item.setTitle(&NSString::from_str(title));
        let inner = NSMenu::new(self.mtm());
        item.setSubmenu(Some(&inner));
        menu.addItem(&item);
        inner
    }

    fn line(
        &self,
        menu: &NSMenu,
        title: &str,
        on: Option<bool>,
        choice: Choice,
        choices: &mut Vec<Choice>,
    ) {
        let item = NSMenuItem::new(self.mtm());
        item.setTitle(&NSString::from_str(title));
        // SAFETY: the app outlives the menu and answers `chosen:`.
        unsafe {
            item.setTarget(Some(self));
            item.setAction(Some(sel!(chosen:)));
        }
        item.setState(if on == Some(true) {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        });
        item.setTag(choices.len().try_into().unwrap_or(-1));
        menu.addItem(&item);
        choices.push(choice);
    }

    // ---- Agents --------------------------------------------------------------

    /// What the menu offers, or one of its choices taken, without showing it.
    fn choose_unseen(&self, wanted: &str) -> Result<Value> {
        let menu = self.build_menu();
        let mut lines = Vec::new();
        for item in menu.itemArray() {
            match item.submenu() {
                Some(inner) => {
                    let title = item.title();
                    let inside = inner.itemArray().into_iter();
                    lines.extend(inside.map(|item| (format!("{title}/{}", item.title()), item)));
                }
                None if item.isSeparatorItem() => {}
                None => lines.push((item.title().to_string(), item)),
            }
        }
        if wanted.is_empty() {
            let on = |item: &NSMenuItem| item.state() == NSControlStateValueOn;
            let said = lines
                .iter()
                .map(|(title, item)| format!("{} {title}\n", if on(item) { "✓" } else { " " }));
            let said: String = said.collect();
            let listed = lines.iter();
            let listed: Vec<Value> = listed
                .map(|(title, item)| json!({ "name": title, "on": on(item) }))
                .collect();
            return Ok(json!({ "ok": true, "message": said.trim_end(), "choices": listed }));
        }
        let Some((title, item)) = lines.iter().find(|(title, _)| title == wanted) else {
            return refuse(format!(
                "The menu does not offer {wanted}. `maths menu` lists it."
            ));
        };
        if title == "Quit Maths" {
            return refuse("`maths quit` does that.");
        }
        if let Some(action) = item.action() {
            // As macOS does when a person picks it.
            let shared = NSApplication::sharedApplication(self.mtm());
            // SAFETY: `line` gave it a target that answers this action.
            unsafe { shared.sendAction_to_from(action, item.target().as_deref(), Some(item)) };
        }
        match &*self.ivars().notice.borrow() {
            Some(wrong) => refuse(wrong.clone()),
            None => Ok(json!({ "ok": true, "message": format!("Chose {title}.") })),
        }
    }

    fn answer(&self, words: &[String]) -> Result<Value> {
        let said = |text: &str| Ok(json!({ "ok": true, "message": text }));
        let mut args = Args::parse(words.get(1..).unwrap_or_default())?;
        if !matches!(words.first().map(String::as_str), Some("refresh" | "input")) {
            self.wait_for_more();
        }
        match words.first().map_or("state", String::as_str) {
            "refresh" => {
                self.refresh();
                said("Done.")
            }
            "show" => {
                let page = match args.take().as_deref() {
                    None | Some("today") => Page::Today,
                    Some("courses") => Page::Courses,
                    Some(name) => {
                        let subjects = plan::subjects(&Store::open(&self.ivars().home)?.record);
                        match name.split_once('/') {
                            Some((id, label)) if plan::place(&subjects, id, label).is_some() => {
                                Page::Section(id.into(), label.into())
                            }
                            None if subjects.iter().any(|subject| subject.id == name) => {
                                Page::Subject(name.into())
                            }
                            _ => {
                                return refuse(format!(
                                    "There is no page {name}. Show today, courses, a subject or a section such as la/1A."
                                ));
                            }
                        }
                    }
                };
                args.finish()?;
                self.show(false);
                self.act(&Act::Go(page))?;
                self.refresh();
                said("Shown.")
            }
            "hide" => {
                self.hide();
                said("Hidden.")
            }
            "quit" => {
                // After the answer is on its way.
                let soon = DispatchTime::NOW.time(100_000_000);
                let _ = DispatchQueue::main().after(soon, || {
                    if let Some(mtm) = MainThreadMarker::new() {
                        NSApplication::sharedApplication(mtm).terminate(None);
                    }
                });
                Ok(json!({ "ok": true, "message": "Closed.", socket::CLOSING: true }))
            }
            "login" => {
                let on = match args.take().as_deref() {
                    None => None,
                    Some("on") => Some(true),
                    Some("off") => Some(false),
                    Some(_) => return refuse("Say on or off."),
                };
                args.finish()?;
                if let Some(on) = on {
                    system::open_at_login(on)?;
                }
                said(match system::login() {
                    Some(true) => "Maths opens at login.",
                    _ => "Maths does not open at login.",
                })
            }
            "menu" => {
                let wanted = args.rest().join(" ");
                args.finish()?;
                self.choose_unseen(&wanted)
            }
            "press" => {
                let name = args.rest().join(" ");
                args.finish()?;
                let act = find(&self.page(&read(&self.ivars().home)).0, &name)?;
                if act == Act::Menu {
                    return refuse(
                        "`maths menu` lists the menu's choices, and `maths menu \"<choice>\"` takes one.",
                    );
                }
                let text = self.act(&act)?;
                self.refresh();
                said(text.trim_end())
            }
            "screenshot" => {
                let file = args.need("where to save the picture")?;
                if args.flag("window") {
                    args.finish()?;
                    let window = self.ivars().window.borrow();
                    let Some(image) = window.as_ref().and_then(|window| window.panel.picture())
                    else {
                        return refuse("The page is closed. Open it with `maths show`.");
                    };
                    save(&image, Path::new(&file))?;
                    return said(&format!("Saved {file}"));
                }
                let dark = if args.flag("light") {
                    false
                } else {
                    args.flag("dark") || self.look().0
                };
                args.finish()?;
                let page = self.page(&read(&self.ivars().home));
                save(
                    &Drawn::new(page, dark, 2.0, false).sheet.picture(),
                    Path::new(&file),
                )?;
                said(&format!("Saved {file}"))
            }
            "input" if launch::trying_out() => {
                let both = |window: &Window| (window.panel.clone(), window.view.clone());
                // What the input does may open or close the panel.
                let open = self.ivars().window.borrow().as_ref().map(both);
                match open {
                    Some((panel, view)) => take_input(&panel, &view, &mut args),
                    None => refuse("The page is closed. Open it with `maths show`."),
                }
            }
            _ => Ok(self.state()),
        }
    }

    /// Everything the page says and offers, whether or not the panel is open.
    fn state(&self) -> Value {
        let (items, height) = self.page(&read(&self.ivars().home));
        let window = self.ivars().window.borrow();
        let named = |pressable: bool| -> Vec<&str> {
            let wanted = items
                .iter()
                .filter(|item| !item.name.is_empty() && item.act.is_some() == pressable);
            wanted.map(|item| item.name.as_str()).collect()
        };
        json!({
            "ok": true,
            "pid": std::process::id(),
            "open": window.is_some(),
            "kept": self.ivars().status.borrow().is_some(),
            "window": window.as_ref().map(|window| window.panel.windowNumber()),
            "page": match &*self.ivars().page.borrow() {
                Page::Today => "today".to_owned(),
                Page::Courses => "courses".to_owned(),
                Page::Subject(id) => id.clone(),
                Page::Section(id, label) => format!("{id}/{label}"),
            },
            "height": height,
            "focus": window.as_ref().and_then(|window| window.view.focused()),
            "text": named(false),
            "controls": named(true),
        })
    }
}

/// Types, points or listens on a page that is tried out, which never has the keyboard or the
/// pointer: `key <code> [shift]`, `click <x> <y>`, `move <x> <y>`, `wheel <points>` and
/// `voice <name>`. Each reaches the page the way macOS brings it. Says what VoiceOver finds.
fn take_input(panel: &Panel, view: &PageView, args: &mut Args) -> Result<Value> {
    let kind = args.take().unwrap_or_default();
    let words = args.rest();
    let number = |at: usize| words.get(at).and_then(|word| word.parse::<f64>().ok());
    let mouse = |kind, x, y| -> Option<Retained<NSEvent>> {
        let at = view.convertPoint_toView(NSPoint::new(x, y), None);
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, at, NSEventModifierFlags::empty(), 0.0, panel.windowNumber(), None, 0, 1, 1.0,
        )
    };
    let done = match (kind.as_str(), number(0), number(1)) {
        ("", ..) => true,
        ("click", Some(x), Some(y)) => {
            let down = mouse(NSEventType::LeftMouseDown, x, y);
            let up = mouse(NSEventType::LeftMouseUp, x, y);
            let both = down.into_iter().chain(up);
            both.inspect(|event| panel.sendEvent(event)).count() == 2
        }
        ("move", Some(x), Some(y)) => {
            let event = mouse(NSEventType::MouseMoved, x, y);
            event.inspect(|event| view.mouseMoved(event)).is_some()
        }
        ("wheel", Some(points), _) => {
            #[expect(clippy::cast_possible_truncation, reason = "a wheel turns a little")]
            let turn = -points as i32;
            const POINTS: u32 = 0;
            // SAFETY: made from nothing, for one wheel, and the event is ours.
            let event = unsafe {
                apple::owned(apple::CGEventCreateScrollWheelEvent2(
                    ptr::null(),
                    POINTS,
                    1,
                    turn,
                    0,
                    0,
                ))
            };
            let event = NSEvent::eventWithCGEvent(&event);
            event.inspect(|event| view.scrollWheel(event)).is_some()
        }
        ("key", Some(_), _) => {
            let shift = words.get(1).is_some_and(|word| word == "shift");
            let flags = if shift {
                NSEventModifierFlags::Shift
            } else {
                NSEventModifierFlags::empty()
            };
            let none = NSString::new();
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                NSEventType::KeyDown, NSPoint::ZERO, flags, 0.0, panel.windowNumber(), None, &none, &none, false, words[0].parse().unwrap_or(0),
            );
            event.inspect(|event| panel.sendEvent(event)).is_some()
        }
        ("voice", ..) => view.speak_to(&words.join(" ")),
        _ => false,
    };
    if !done {
        return refuse(format!("Nothing took {kind} {}.", words.join(" ")));
    }
    Ok(json!({ "ok": true, "voices": view.heard(), "top": view.visibleRect().origin.y }))
}

/// The control with this name, or the only one whose name has it.
fn find(items: &[Item], name: &str) -> Result<Act> {
    let controls: Vec<(&str, &Act)> = items
        .iter()
        .filter_map(|item| Some((item.name.as_str(), item.act.as_ref()?)))
        .collect();
    if let Some((_, act)) = controls.iter().find(|(control, _)| *control == name) {
        return Ok((*act).clone());
    }
    let wanted = name.to_lowercase();
    let near: Vec<_> = controls
        .iter()
        .filter(|(control, _)| control.to_lowercase().contains(&wanted))
        .collect();
    match near[..] {
        [(_, act)] => Ok((*act).clone()),
        [] => refuse(format!(
            "Nothing here is called \"{name}\". `maths state` lists the controls."
        )),
        _ => {
            let names: Vec<&str> = near.iter().map(|(control, _)| *control).collect();
            refuse(format!(
                "\"{name}\" could be any of these:\n  {}",
                names.join("\n  ")
            ))
        }
    }
}

fn read(home: &PathBuf) -> Result<(Store, Today)> {
    let store = Store::open(home)?;
    let today = Today::load(&store);
    Ok((store, today))
}

fn lay_out(
    home: &PathBuf,
    page: &Page,
    ended: bool,
    picked: Option<&str>,
    notice: Option<&str>,
    read: &Result<(Store, Today)>,
) -> (Vec<Item>, f64) {
    let lay = |content: &Content| page::lay_out(content, notice, picked, &draw::measure);
    let run = |words: &[&str]| {
        let words: Vec<String> = words.iter().map(ToString::to_string).collect();
        command::run(home, &words, true).map(|output| output.json)
    };
    let (store, today) = match read {
        Ok(read) => read,
        Err(Error::Missing(_)) => {
            let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
            let old = Some(home.join("maths/data/maths.db")).filter(|old| old.is_file());
            return lay(&Content::Missing(old));
        }
        Err(error) => {
            let copies = run(&["restore"]).ok();
            let copies =
                copies.and_then(|copies| serde_json::from_value(copies["copies"].clone()).ok());
            return lay(&Content::Damaged(
                error.to_string(),
                copies.unwrap_or_default(),
            ));
        }
    };
    // What a page is about may have been removed while it was open.
    let found = match page {
        Page::Today if ended => Some(lay(&Content::Ended(today))),
        Page::Today => None,
        Page::Subject(id) => {
            let subject = today.subjects.iter().find(|subject| subject.id == *id);
            subject.map(|subject| lay(&Content::Subject(today, subject)))
        }
        Page::Section(id, label) => plan::place(&today.subjects, id, label)
            .map(|place| lay(&Content::Section(today, place, &store.record.exercises))),
        Page::Courses => {
            let open = picked.and_then(|id| run(&["course", id]).ok());
            let courses = run(&["courses"]).ok();
            courses.map(|courses| lay(&Content::Courses(today, &courses, open.as_ref())))
        }
    };
    found.unwrap_or_else(|| lay(&Content::Today(today)))
}

/// Answers agents from now on. The thread ends with the process.
fn listen(listener: UnixListener) {
    let answer = |words: Vec<String>| {
        let answer = Mutex::new(Value::Null);
        DispatchQueue::main().exec_sync(|| {
            let said =
                with(|app| app.answer(&words)).unwrap_or_else(|| refuse("Maths is closing."));
            let said =
                said.unwrap_or_else(|error| json!({ "ok": false, "message": error.to_string() }));
            *answer.lock().expect("nothing panics while holding it") = said;
        });
        answer
            .into_inner()
            .expect("nothing panics while holding it")
    };
    thread::Builder::new()
        .name("socket".into())
        .stack_size(256 * 1024)
        .spawn(move || socket::serve(&listener, answer))
        .expect("a thread can start");
}

/// With `MATHS_TIMING` set, prints when the first page was handed to the screen, in
/// milliseconds since 1970, so the time from launch can be measured from outside.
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

// ---- Pictures ----------------------------------------------------------------

/// The square for the menu bar: an outline that fills from the bottom as the day's blocks are done.
fn icon(share: f64) -> Retained<NSImage> {
    let block = RcBlock::new(move |_: NSRect| {
        NSColor::blackColor().set();
        let outline = NSBezierPath::bezierPathWithRect(NSRect::new(
            NSPoint::new(3.75, 3.75),
            NSSize::new(10.5, 10.5),
        ));
        outline.setLineWidth(1.5);
        outline.stroke();
        NSBezierPath::fillRect(NSRect::new(
            NSPoint::new(3.0, 3.0),
            NSSize::new(12.0, 12.0 * share),
        ));
        true.into()
    });
    let image =
        NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(18.0, 18.0), false, &block);
    // The menu bar colours it to match the other icons.
    image.setTemplate(true);
    image
}

/// Saves a picture as a PNG.
fn save(image: &CGImage, file: &Path) -> Result<()> {
    let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), image);
    // SAFETY: a PNG needs no properties.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    };
    match png {
        Some(png) => Ok(std::fs::write(file, png.to_vec())?),
        None => refuse("macOS could not make the picture."),
    }
}
