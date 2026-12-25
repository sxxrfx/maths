//! The app: the square in the menu bar, the panel it opens, and the answers it gives agents.

use std::{
    cell::{Cell, OnceCell, RefCell},
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchTime};
use maths::{
    args::Args,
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
    NSAffineTransformNSAppKitAdditions, NSApplication, NSApplicationActivationPolicy,
    NSApplicationDelegate, NSBezierPath, NSBitmapImageFileType, NSBitmapImageRep, NSColor,
    NSControlStateValueOff, NSControlStateValueOn, NSEventMask, NSEventType, NSGraphicsContext,
    NSImage, NSMenu, NSMenuItem, NSScreen, NSStatusBar, NSStatusItem, NSWorkspace,
};
use objc2_foundation::{
    NSAffineTransform, NSArray, NSDictionary, NSNotification, NSNotificationCenter, NSObject,
    NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSTimer, NSURL, NSUserDefaults,
};
use serde_json::{Value, json};

use crate::{
    apple::name,
    draw, system,
    view::{PageView, Panel},
};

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
    Login,
    Folder,
    Quit,
}

pub struct State {
    home: PathBuf,
    page: RefCell<Page>,
    /// The chapter or course that was picked on the page.
    picked: RefCell<Option<String>>,
    /// The last thing that went wrong, until the next press.
    notice: RefCell<Option<String>>,
    window: RefCell<Option<Window>>,
    status: OnceCell<Retained<NSStatusItem>>,
    choices: RefCell<Vec<Choice>>,
    menu_open: Cell<bool>,
    /// How tall the page is.
    height: Cell<f64>,
    hidden_at: Cell<Option<Instant>>,
    /// The reminder last handed to macOS, so that it is only handed over when it changes.
    reminder: RefCell<Option<system::Reminder>>,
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
            self.begin();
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
            DispatchQueue::main().exec_async(refresh);
        }
    }
);

impl App {
    pub fn install(mtm: MainThreadMarker) -> &'static NSApplication {
        let this = Self::alloc(mtm).set_ivars(State {
            home: store::home(),
            page: RefCell::new(Page::Today),
            picked: RefCell::default(),
            notice: RefCell::default(),
            window: RefCell::default(),
            status: OnceCell::new(),
            choices: RefCell::default(),
            menu_open: Cell::new(false),
            height: Cell::new(0.0),
            hidden_at: Cell::new(None),
            reminder: RefCell::default(),
        });
        // SAFETY: NSObject's own initializer.
        let app: Retained<Self> = unsafe { msg_send![super(this), init] };
        let shared = NSApplication::sharedApplication(mtm);
        shared.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        shared.setDelegate(Some(ProtocolObject::from_ref(&*app)));
        APP.with(|slot| _ = slot.set(app));
        Box::leak(Box::new(shared))
    }

    fn begin(&self) {
        let listener = match socket::listen(&self.ivars().home) {
            Ok(listener) => listener,
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        };
        // The thread ends with the process.
        thread::Builder::new()
            .name("socket".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                socket::serve(&listener, |words| {
                    let answer = Mutex::new(Value::Null);
                    DispatchQueue::main().exec_sync(|| {
                        let said = with(|app| app.answer(&words))
                            .unwrap_or_else(|| refuse("Maths is closing."));
                        let said = said.unwrap_or_else(
                            |error| json!({ "ok": false, "message": error.to_string() }),
                        );
                        *answer.lock().expect("nothing panics while holding it") = said;
                    });
                    answer
                        .into_inner()
                        .expect("nothing panics while holding it")
                });
            })
            .expect("a thread can start");

        // SAFETY: the app outlives the notification centre's use of it and answers `dayChanged:`.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                self,
                sel!(dayChanged:),
                Some(name(c"NSCalendarDayChangedNotification")),
                None,
            );
        }
        // Opened by hand, the panel is what they came for, so it goes before the rest. At login,
        // or for an agent, it waits.
        if std::env::var_os("MATHS_QUIET").is_none() && !system::opened_at_login() {
            self.show(true);
        }
        DispatchQueue::main().exec_async(|| _ = with(App::settle));
    }

    /// Puts the square in the menu bar.
    fn settle(&self) {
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
        _ = self.ivars().status.set(status);
        self.mark(&self.read());
    }

    // ---- The page ------------------------------------------------------------

    fn dark(&self) -> bool {
        let look = NSApplication::sharedApplication(self.mtm()).effectiveAppearance();
        let dark = name(c"NSAppearanceNameDarkAqua");
        let names = NSArray::from_slice(&[name(c"NSAppearanceNameAqua"), dark]);
        look.bestMatchFromAppearancesWithNames(&names)
            .is_some_and(|best| &*best == dark)
    }

    fn read(&self) -> Result<(Store, Today)> {
        let store = Store::open(&self.ivars().home)?;
        let today = Today::load(&store);
        Ok((store, today))
    }

    /// Lays the current page out.
    fn page(&self, read: Result<(Store, Today)>) -> (Vec<Item>, f64) {
        let state = self.ivars();
        let notice = state.notice.borrow();
        let picked = state.picked.borrow();
        let lay = |content: &Content| {
            page::lay_out(
                content,
                notice.as_deref(),
                picked.as_deref(),
                &draw::measure,
            )
        };
        let run = |words: &[&str]| {
            let words: Vec<String> = words.iter().map(ToString::to_string).collect();
            command::run(&state.home, &words, true).map(|output| output.json)
        };
        let page = state.page.borrow().clone();
        let result = read.and_then(|(store, today)| {
            // What a page is about may have been removed while it was open.
            Ok(match &page {
                Page::Today => None,
                Page::Subject(id) => today
                    .subjects
                    .iter()
                    .find(|subject| subject.id == *id)
                    .map(|subject| lay(&Content::Subject(&today, subject))),
                Page::Section(id, label) => match plan::place(&today.subjects, id, label) {
                    Some(place) => {
                        let exercises = &store.record.exercises;
                        Some(lay(&Content::Section(&today, place, exercises)))
                    }
                    None => None,
                },
                Page::Courses => {
                    let open = picked.as_ref().map(|id| run(&["course", id])).transpose()?;
                    Some(lay(&Content::Courses(&run(&["courses"])?, open.as_ref())))
                }
            }
            .unwrap_or_else(|| lay(&Content::Today(&today))))
        });
        result.unwrap_or_else(|error| match error {
            Error::Missing(_) => {
                let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
                lay(&Content::Missing(
                    Some(home.join("maths/data/maths.db")).filter(|old| old.is_file()),
                ))
            }
            error => {
                let copies = run(&["restore"])
                    .ok()
                    .and_then(|copies| serde_json::from_value(copies["copies"].clone()).ok());
                lay(&Content::Damaged(
                    error.to_string(),
                    copies.unwrap_or_default(),
                ))
            }
        })
    }

    fn refresh(&self) {
        let read = self.read();
        self.mark(&read);
        if self.ivars().window.borrow().is_some() {
            let (items, height) = self.page(read);
            self.fit(items, height);
        }
    }

    /// Fills the square in the menu bar and plans the reminder.
    fn mark(&self, read: &Result<(Store, Today)>) {
        if let Some(button) = self
            .ivars()
            .status
            .get()
            .and_then(|status| status.button(self.mtm()))
        {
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
        // Only from the menu bar on, so that nothing holds up the first page.
        if self.ivars().status.get().is_some()
            && let Ok((store, today)) = read
            && let reminder = system::Reminder::plan(&store.record, today)
            && *self.ivars().reminder.borrow() != reminder
        {
            system::remind(reminder.as_ref());
            self.ivars().reminder.replace(reminder);
        }
    }

    // ---- The panel -----------------------------------------------------------

    /// Opens the panel. Only a person's click gives it the keyboard; an agent's leaves it alone.
    fn show(&self, keyboard: bool) {
        if self.ivars().window.borrow().is_none() {
            let view = PageView::new(self.mtm());
            let panel = Panel::new(&view, self.mtm());
            let every = RcBlock::new(|_: std::ptr::NonNull<NSTimer>| refresh());
            // SAFETY: the timer runs on the main run loop, where the block belongs.
            let tick = unsafe {
                NSTimer::scheduledTimerWithTimeInterval_repeats_block(20.0, true, &every)
            };
            self.ivars()
                .window
                .replace(Some(Window { panel, view, tick }));
            self.refresh();
        }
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
        }
    }

    /// Gives the panel its page.
    fn fit(&self, items: Vec<Item>, height: f64) {
        if let Some(Window { panel, view, .. }) = &*self.ivars().window.borrow() {
            view.show(items, height, self.dark());
            panel.paint(&draw::colour(draw::colours(self.dark()).paper));
        }
        self.ivars().height.set(height);
        self.hang();
    }

    /// The middle of the square in the menu bar and its screen, once macOS has put it there.
    fn square(&self) -> Option<(f64, NSRect)> {
        let window = self.ivars().status.get()?.button(self.mtm())?.window()?;
        let (at, screen) = (window.frame(), window.screen()?);
        let top = screen.frame().origin.y + screen.frame().size.height;
        (at.origin.y + at.size.height > top - 4.0)
            .then(|| (at.origin.x + at.size.width / 2.0, screen.visibleFrame()))
    }

    /// Hangs the panel under the square, or where the square was the last time.
    fn hang(&self) {
        let place = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str("square");
        let kept = place.doubleForKey(&key);
        let square = self.square();
        if let Some((middle, _)) = square.filter(|(middle, _)| *middle != kept) {
            place.setDouble_forKey(middle, &key);
        }
        let first = || {
            NSScreen::mainScreen(self.mtm()).map(|screen| {
                (
                    if kept > 0.0 { kept } else { f64::MAX },
                    screen.visibleFrame(),
                )
            })
        };
        let (Some(window), Some((middle, screen))) =
            (&*self.ivars().window.borrow(), square.or_else(first))
        else {
            return;
        };
        let tall = self.ivars().height.get().min(screen.size.height - 16.0);
        let right = screen.origin.x + screen.size.width - WIDTH - 8.0;
        let x = (middle - WIDTH / 2.0).min(right).max(screen.origin.x + 8.0);
        let y = screen.origin.y + screen.size.height - 6.0 - tall;
        window.panel.setFrame_display(
            NSRect::new(NSPoint::new(x, y), NSSize::new(WIDTH, tall)),
            true,
        );
        window.panel.invalidateShadow();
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
                open(vec![launch::Target::Web(link.clone())], None, false);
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
            open(output.open, profile, both);
        }
        Ok(output.text)
    }

    fn choose(&self, choice: Choice) {
        let done = match choice {
            Choice::Run(words) => self.run(&words).map(drop),
            Choice::Login => system::toggle_login(),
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

    fn menu(&self) {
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
                Choice::Login,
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
            .get()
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
            setting("side-by-side", if beside { "no" } else { "off" }),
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

    fn answer(&self, words: &[String]) -> Result<Value> {
        let said = |text: &str| Ok(json!({ "ok": true, "message": text }));
        let mut args = Args::parse(words.get(1..).unwrap_or_default())?;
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
                said("Closed.")
            }
            "press" => {
                let name = args.rest().join(" ");
                args.finish()?;
                let act = find(&self.page(self.read()).0, &name)?;
                if act == Act::Menu {
                    return refuse(
                        "The menu needs a person. Its choices are `maths pace`, `maths ease` and `maths setting`.",
                    );
                }
                let text = self.act(&act)?;
                self.refresh();
                said(text.trim_end())
            }
            "screenshot" => {
                let file = args.need("where to save the picture")?;
                let dark = if args.flag("light") {
                    false
                } else {
                    args.flag("dark") || self.dark()
                };
                args.finish()?;
                let (items, height) = self.page(self.read());
                picture(&items, height, dark, Path::new(&file))?;
                said(&format!("Saved {file}"))
            }
            _ => Ok(self.state()),
        }
    }

    /// Everything the page says and offers, whether or not the panel is open.
    fn state(&self) -> Value {
        let (items, height) = self.page(self.read());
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
            "window": window.as_ref().map(|window| window.panel.windowNumber()),
            "page": match &*self.ivars().page.borrow() {
                Page::Today => "today".to_owned(),
                Page::Courses => "courses".to_owned(),
                Page::Subject(id) => id.clone(),
                Page::Section(id, label) => format!("{id}/{label}"),
            },
            "height": height,
            "text": named(false),
            "controls": named(true),
        })
    }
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

/// Opens links away from the main thread, since other apps may take their time.
fn open(targets: Vec<launch::Target>, profile: Option<String>, side_by_side: bool) {
    let screen = side_by_side
        .then(MainThreadMarker::new)
        .flatten()
        .and_then(NSScreen::mainScreen)
        .map(|screen| {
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
    thread::spawn(move || {
        let failed = targets
            .iter()
            .find_map(|target| target.open(profile.as_deref()).err());
        if let Some(error) = failed {
            let text = error.to_string();
            DispatchQueue::main().exec_async(move || {
                with(|app| app.ivars().notice.replace(Some(text)));
                refresh();
            });
        } else if let (Some(screen), true) = (screen, targets.len() == 2) {
            launch::side_by_side(screen);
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

/// Draws a page into a file without a window, twice as large as on paper so letters stay sharp.
fn picture(items: &[Item], height: f64, dark: bool, file: &Path) -> Result<()> {
    const SCALE: f64 = 2.0;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a page is far smaller than the limit"
    )]
    let (wide, tall) = ((WIDTH * SCALE) as isize, (height * SCALE) as isize);
    // SAFETY: no planes are given, so AppKit allocates them to match the numbers.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), std::ptr::null_mut(), wide, tall, 8, 4, true, false, name(c"NSDeviceRGBColorSpace"), 0, 0,
        )
    };
    let context = bitmap
        .as_ref()
        .and_then(|bitmap| NSGraphicsContext::graphicsContextWithBitmapImageRep(bitmap));
    let (Some(bitmap), Some(context)) = (bitmap, context) else {
        return refuse("macOS could not make the picture.");
    };
    // Text and shapes count from the top left, as they do in the panel.
    let context =
        NSGraphicsContext::graphicsContextWithCGContext_flipped(&context.CGContext(), true);
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    let turn = NSAffineTransform::new();
    turn.translateXBy_yBy(0.0, height * SCALE);
    turn.scaleXBy_yBy(SCALE, -SCALE);
    turn.concat();
    draw::page(
        items,
        draw::colours(dark),
        None,
        None,
        NSRect::new(NSPoint::ZERO, NSSize::new(WIDTH, height)),
    );
    NSGraphicsContext::restoreGraphicsState_class();
    // SAFETY: a PNG needs no properties.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    };
    match png {
        Some(png) => Ok(std::fs::write(file, png.to_vec())?),
        None => refuse("macOS could not make the picture."),
    }
}
