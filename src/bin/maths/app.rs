//! The app: the window, the square in the menu bar for those who keep it there, and the answers
//! it gives agents. Unless it is kept, it ends when its panel closes.

use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::HashSet,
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
    command,
    day::Day,
    launch,
    page::{self, Act, Content, Item, LEAST, Laid, Outcome, Page, Shape, USUAL},
    pictures,
    plan::{self, Clock},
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
    cli, covers, draw, pdf, system,
    view::{BarView, Drawn, PageView, Panel},
};

/// How long the app waits for an agent's next question before it ends.
const PATIENCE: Duration = Duration::from_secs(600);

/// Far to the left of every screen. There macOS draws a panel for `maths drive`, and nobody sees it.
const NOWHERE: f64 = -30_000.0;

/// What the window's size is kept under.
const WIDE: &str = "width";
const TALL: &str = "height";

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
    bar: Retained<BarView>,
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

/// Where a page is to be scrolled to.
enum Scroll {
    To(f64),
    /// No further than it takes to see this day, which may stand below its month.
    Day(Day),
}

pub struct State {
    home: PathBuf,
    page: RefCell<Page>,
    /// The pages before this one, and how far each was scrolled.
    before: RefCell<Vec<(Page, f64)>>,
    /// Where the page is to be scrolled to when it is drawn next.
    scroll: Cell<Option<Scroll>>,
    /// Pictures that are on their way.
    fetching: RefCell<HashSet<String>>,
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
    /// Sessions so far, as far as the open panel knows.
    sessions: Cell<Option<usize>>,
    /// What became of the last session while the panel was open, shown until the next begins.
    outcome: RefCell<Outcome>,
    /// The session that was under way at the last look.
    clock: RefCell<Option<Clock>>,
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

        #[unsafe(method(resized:))]
        fn resized(&self, _note: Option<&NSNotification>) {
            self.refresh();
        }

        #[unsafe(method(sizeChosen:))]
        fn size_chosen(&self, _note: Option<&NSNotification>) {
            if let Some(Window { panel, .. }) = &*self.ivars().window.borrow() {
                let size = panel.frame().size;
                let place = NSUserDefaults::standardUserDefaults();
                place.setDouble_forKey(size.width, &NSString::from_str(WIDE));
                place.setDouble_forKey(size.height, &NSString::from_str(TALL));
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
            let page = lay_out(
                home,
                &Page::Today,
                &Outcome::Open,
                false,
                None,
                kept_size().width,
                &read,
            );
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
            before: RefCell::default(),
            scroll: Cell::new(None),
            fetching: RefCell::default(),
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
            outcome: RefCell::default(),
            clock: RefCell::default(),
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
                if app.ivars().window.borrow().is_some() {
                    app.fetch(&app.page(&read).items);
                }
                app.look_into_books();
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

    /// Lays the current page out, as wide as the window is or would be.
    fn page(&self, read: &Result<(Store, Today)>) -> Laid {
        let window = self.ivars().window.borrow();
        let open = window.as_ref().map(|window| window.panel.frame().size);
        drop(window);
        self.page_as_wide_as(open.unwrap_or_else(|| self.size()).width, read)
    }

    fn page_as_wide_as(&self, width: f64, read: &Result<(Store, Today)>) -> Laid {
        let state = self.ivars();
        lay_out(
            &state.home,
            &state.page.borrow(),
            &state.outcome.borrow(),
            !state.before.borrow().is_empty(),
            state.notice.borrow().as_deref(),
            width,
            read,
        )
    }

    fn refresh(&self) {
        self.draw(false);
    }

    /// Draws the page if it is not what the window shows, or if its pictures are new.
    fn draw(&self, pictures: bool) {
        let read = read(&self.ivars().home);
        self.mark(&read);
        if self.ivars().window.borrow().is_none() {
            return;
        }
        let result = self.watch(&read) && *self.ivars().page.borrow() == Page::Today;
        let laid = self.page(&read);
        let look = self.look();
        let same = |page: &Drawn| {
            page.laid == laid && (page.sheet.dark, page.sheet.scale) == look && !pictures
        };
        let window = self.ivars().window.borrow();
        let same = window.as_ref().and_then(|window| window.view.with(same));
        drop(window);
        // The clock asks every few seconds, and mostly nothing is new.
        if same != Some(true) {
            let moving = (self.first_time(&laid.items) || result) && !system::still();
            self.fetch(&laid.items);
            self.fit(Drawn::new(laid, look.0, look.1, moving));
        }
        if let Some(scroll) = self.ivars().scroll.take()
            && let Some(window) = &*self.ivars().window.borrow()
        {
            match scroll {
                Scroll::To(top) => window.view.scroll_to(top),
                Scroll::Day(day) => window.view.reveal(&day.long()),
            }
        }
    }

    /// Finds out which page of a book has the first number on it, where nobody has looked yet.
    fn look_into_books(&self) {
        let home = self.ivars().home.clone();
        thread::spawn(move || {
            if matches!(pdf::look(&home), Ok(true)) {
                DispatchQueue::main().exec_async(refresh);
            }
        });
    }

    /// Has the pictures of a page fetched that are not on the disk yet. The page shows drawn ones
    /// until they come.
    fn fetch(&self, items: &[Item]) {
        const AT_ONCE: usize = 12;
        let state = self.ivars();
        let link = |item: &Item| match &item.shape {
            Shape::Picture(picture) => picture.link.clone(),
            _ => None,
        };
        // One that is tried out asks nobody on the net, unless that is what is tried.
        let asks = !launch::trying_out() || std::env::var_os("MATHS_ONLINE").is_some();
        let mut links = pictures::missing(&state.home, items.iter().filter_map(link));
        let mut fetching = state.fetching.borrow_mut();
        links.retain(|link| (asks || link.starts_with("file:")) && fetching.insert(link.clone()));
        if links.is_empty() {
            return;
        }
        // The app stays until they are here, as it does for books that are being opened.
        state.opening.set(state.opening.get() + 1);
        let home = state.home.clone();
        thread::spawn(move || {
            for links in links.chunks(AT_ONCE) {
                // Without a net the drawn ones stay.
                let came = pictures::fetch(&home, links).unwrap_or(0);
                let links = links.to_vec();
                DispatchQueue::main().exec_async(move || {
                    _ = with(|app| {
                        let mut fetching = app.ivars().fetching.borrow_mut();
                        fetching.retain(|link| !links.contains(link));
                        drop(fetching);
                        if came > 0 {
                            app.draw(true);
                        }
                    });
                });
            }
            DispatchQueue::main().exec_async(|| {
                _ = with(|app| {
                    let opening = &app.ivars().opening;
                    opening.set(opening.get() - 1);
                    app.rest();
                });
            });
        });
    }

    /// Whether a session ended since the last look.
    fn watch(&self, read: &Result<(Store, Today)>) -> bool {
        let state = self.ivars();
        let Ok((_, today)) = read else { return false };
        let sessions = today.sittings.len();
        let before = state.sessions.replace(Some(sessions));
        let result = before.is_some_and(|before| sessions > before);
        let undone = before.is_some_and(|before| sessions < before);
        let gone = state.clock.replace(today.clock.clone());
        if result {
            state.outcome.replace(Outcome::Recorded);
        } else if undone || today.clock.is_some() {
            state.outcome.take();
        } else if let Some(clock) = gone
            && let Some(minutes) = clock.lost(today.now)
        {
            let discarded = Outcome::Discarded(clock.subject, minutes);
            state.outcome.replace(discarded);
        }
        result
    }

    /// Whether this page has charts that nobody has seen yet.
    fn first_time(&self, items: &[Item]) -> bool {
        let page = self.ivars().page.borrow();
        let mut seen = self.ivars().seen.borrow_mut();
        let chart = |item: &Item| matches!(item.shape, Shape::Chart(_));
        let first = items.iter().any(chart) && !seen.contains(&page);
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
            let page = self.page(&read);
            self.fetch(&page.items);
            self.open_panel(Drawn::new(page, look.0, look.1, false));
        }
        self.to_front(keyboard);
    }

    fn open_panel(&self, page: Drawn) {
        let (view, bar) = (PageView::new(self.mtm()), BarView::new(self.mtm()));
        let size = self.size();
        let panel = Panel::new(&view, &bar, size, self.mtm());
        let as_wide = page.laid.width == size.width;
        let every = RcBlock::new(|_: NonNull<NSTimer>| refresh());
        // SAFETY: the timer runs on the main run loop, where the block belongs.
        let tick =
            unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(20.0, true, &every) };
        // SAFETY: the app outlives the window and answers both.
        unsafe {
            let centre = NSNotificationCenter::defaultCenter();
            let hear = |what, name| {
                centre.addObserver_selector_name_object(self, what, Some(name), Some(&panel));
            };
            hear(sel!(resized:), name(c"NSWindowDidResizeNotification"));
            hear(
                sel!(sizeChosen:),
                name(c"NSWindowDidEndLiveResizeNotification"),
            );
        }
        self.ivars().window.replace(Some(Window {
            panel,
            view,
            bar,
            tick,
        }));
        self.hang();
        self.fit(page);
        // The first page is made before it is known how wide the screen is.
        if !as_wide {
            self.refresh();
        }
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
            self.ivars().before.take();
            self.ivars().scroll.take();
            covers::forget();
            self.ivars().notice.take();
            self.ivars().sessions.take();
            self.ivars().outcome.take();
            self.ivars().clock.take();
            // Whatever closed it may still have something to do.
            DispatchQueue::main().exec_async(|| _ = with(App::rest));
        }
    }

    /// Gives the panel its page.
    fn fit(&self, page: Drawn) {
        if let Some(Window {
            panel, view, bar, ..
        }) = &*self.ivars().window.borrow()
        {
            let paper = colours(page::Ground::Paper, page.sheet.dark).back;
            panel.past_the_ends(&system::colour(paper));
            view.show(page, bar);
        }
    }

    /// How large the window is when it opens: as it was left, but never larger than its screen.
    fn size(&self) -> NSSize {
        let (_, screen) = self.room();
        let kept = kept_size();
        NSSize::new(
            kept.width.min(screen.size.width - 16.0).max(LEAST.0),
            kept.height.min(screen.size.height - 16.0).max(LEAST.1),
        )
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

    /// Where the panel's middle goes, and the part of the screen it has. It hangs under the square,
    /// or where the square was the last time. Without one it is in the middle of the screen.
    fn room(&self) -> (Option<f64>, NSRect) {
        let place = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str("square");
        let kept = place.doubleForKey(&key);
        if let Some((middle, screen)) = self.square() {
            if middle != kept {
                place.setDouble_forKey(middle, &key);
            }
            return (Some(middle), screen);
        }
        let screen = NSScreen::mainScreen(self.mtm());
        let screen = screen.map_or(NSRect::ZERO, |screen| screen.visibleFrame());
        let has = self.ivars().status.borrow().is_some();
        ((has && kept > 0.0).then_some(kept), screen)
    }

    fn hang(&self) {
        let window = self.ivars().window.borrow();
        let Some(Window { panel, .. }) = &*window else {
            return;
        };
        let (square, screen) = self.room();
        let NSSize { width, height } = panel.frame().size;
        let (left, foot) = (screen.origin.x, screen.origin.y);
        let (right, top) = (left + screen.size.width, foot + screen.size.height);
        let middle = square.unwrap_or(f64::midpoint(left, right));
        let mut x = (middle - width / 2.0)
            .min(right - width - 8.0)
            .max(left + 8.0)
            .round();
        if launch::trying_out() {
            x = NOWHERE;
        }
        let y = match square {
            Some(_) => top - 6.0 - height,
            None => (foot + (screen.size.height - height) / 2.0).round(),
        };
        panel.setFrameOrigin(NSPoint::new(x, y));
    }

    // ---- What a press does ---------------------------------------------------

    fn act(&self, act: &Act) -> Result<String> {
        match act {
            Act::Run(words) => self.run(words),
            Act::Go(page) => {
                let state = self.ivars();
                let left = state.page.replace(page.clone());
                // From one day to another is not a way from page to page: the calendar stays
                // where it is, and Back leaves it.
                if let (Page::Day(_), Page::Day(day)) = (&left, page) {
                    state.scroll.set(Some(Scroll::Day(*day)));
                    return Ok("Opened.".into());
                }
                if left != *page {
                    let window = state.window.borrow();
                    let top = window.as_ref().map_or(0.0, |window| window.view.top());
                    state.before.borrow_mut().push((left, top));
                }
                state.scroll.set(Some(Scroll::To(0.0)));
                Ok("Opened.".into())
            }
            Act::Back => {
                let before = self.ivars().before.borrow_mut().pop();
                let Some((page, top)) = before else {
                    return Ok("There is no page before this one.".into());
                };
                self.ivars().page.replace(page);
                self.ivars().scroll.set(Some(Scroll::To(top)));
                Ok("Back.".into())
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
            let under = view.place_of("Settings").unwrap_or(NSRect::ZERO);
            let foot = under.origin.y + under.size.height + 6.0;
            menu.popUpMenuPositioningItem_atLocation_inView(
                None,
                NSPoint::new(under.origin.x, foot),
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
                let wanted = args.rest().join(" ");
                let wanted = if wanted.is_empty() { "today" } else { &wanted };
                let page = match read(&self.ivars().home) {
                    Ok((store, today)) => {
                        let page = Page::read(wanted, today.date);
                        let page = page.filter(|page| page::has(&store.record, &today, page));
                        let Some(page) = page else {
                            return refuse(format!(
                                "There is no page {wanted}. Show today, calendar, courses, books, videos, a course such as la, a section such as la/1A, or a day such as {}.",
                                today.date
                            ));
                        };
                        page
                    }
                    // Without data the first page says what can be done.
                    Err(_) if wanted == "today" => Page::Today,
                    Err(error) => return Err(error),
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
                let act = find(&self.page(&read(&self.ivars().home)).items, &name)?;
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
                let width = args.number("width")?;
                args.finish()?;
                let read = read(&self.ivars().home);
                #[expect(clippy::cast_precision_loss, reason = "a screen is not that wide")]
                let page = match width {
                    Some(width) => self.page_as_wide_as((width as f64).max(LEAST.0), &read),
                    None => self.page(&read),
                };
                save(
                    &Drawn::new(page, dark, 2.0, false).picture(),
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
        let Laid { items, height, .. } = self.page(&read(&self.ivars().home));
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
            "page": self.ivars().page.borrow().to_string(),
            "height": height,
            "focus": window.as_ref().and_then(|window| window.view.focused()),
            "text": named(false),
            "controls": named(true),
        })
    }
}

/// Types, points or listens on a page that is tried out, which never has the keyboard or the
/// pointer: `key <code> [shift|command]`, `click <x> <y>`, `move <x> <y>`, `wheel <points>`,
/// `size <width> <height>` and `voice <name>`. Each reaches the page the way macOS brings it. Says what VoiceOver finds.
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
        ("size", Some(width), Some(height)) => {
            panel.setContentSize(NSSize::new(width, height));
            true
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
            let flags = match words.get(1).map(String::as_str) {
                Some("shift") => NSEventModifierFlags::Shift,
                Some("command") => NSEventModifierFlags::Command,
                _ => NSEventModifierFlags::empty(),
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

/// The size the window was left with.
fn kept_size() -> NSSize {
    // One that is tried out always opens the same.
    let place = (!launch::trying_out()).then(NSUserDefaults::standardUserDefaults);
    let kept = |key: &str, usual: f64| {
        let kept = place
            .as_ref()
            .map(|place| place.doubleForKey(&NSString::from_str(key)));
        kept.filter(|kept| *kept > 0.0).unwrap_or(usual)
    };
    NSSize::new(kept(WIDE, USUAL.0), kept(TALL, USUAL.1))
}

fn lay_out(
    home: &PathBuf,
    page: &Page,
    outcome: &Outcome,
    back: bool,
    notice: Option<&str>,
    width: f64,
    read: &Result<(Store, Today)>,
) -> Laid {
    let lay = |content: &Content| page::lay_out(content, notice, width, &draw::measure);
    match read {
        Ok((store, today)) => lay(&Content::Plan {
            record: &store.record,
            today,
            page,
            outcome,
            back,
        }),
        Err(Error::Missing(_)) => {
            let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
            let old = home.join("maths/data/maths.db");
            lay(&Content::Missing(Some(old).filter(|old| old.is_file())))
        }
        Err(error) => {
            let copies = command::run(home, &["restore".to_owned()], true).ok();
            let copies = copies
                .and_then(|copies| serde_json::from_value(copies.json["copies"].clone()).ok());
            lay(&Content::Damaged(
                error.to_string(),
                copies.unwrap_or_default(),
            ))
        }
    }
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
