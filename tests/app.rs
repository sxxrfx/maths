//! What only the real app, macOS and a real disk can show. The rest is in `tests/core`.
//!
//! One app is opened for all features, where nobody sees it, and is given the same plan back
//! before each. `cargo test --test app -- charts videos` runs some of them, and
//! `--keep <folder>` saves a picture of the page as each one leaves it.

use std::{
    any::Any,
    env, fs,
    io::{BufRead, BufReader, Write},
    os::unix::fs::PermissionsExt,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    process::{Child, Command, ExitCode, Stdio},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use maths::{
    books, command, import,
    record::Record,
    socket,
    store::{self, Store},
};
use serde_json::{Value, json};

const DAY: &str = "2026-12-25";
const PLAN: &str = include_str!("plan/record.txt");
const REST: &str = include_str!("plan/rest.json");

const TAB: &str = "key 48";
const BACK_TAB: &str = "key 48 shift";
const RETURN: &str = "key 36";
const ESCAPE: &str = "key 53";
const LEFT: &str = "key 123";
const DOWN: &str = "key 125";

/// For what another program does. It is there long before, unless something is broken.
const PATIENCE: Duration = Duration::from_secs(20);

type Work = fn(&Trial);

/// Each has its page in `.claude/skills/verify-maths/features`.
const FEATURES: [(&str, Work); 30] = [
    ("agents", agents),
    ("all-courses", all_courses),
    ("answers-for-programs", answers_for_programs),
    ("books", books_and_their_pages),
    ("calendar", calendar),
    ("change-anything", change_anything),
    ("charts", charts),
    ("checks", checks),
    ("copies", copies),
    ("course-page", course_page),
    ("do-another-first", do_another_first),
    ("exercises", exercises),
    ("import", bring_in),
    ("keys-and-voiceover", keys_and_voiceover),
    ("light-dark-and-tall", light_dark_and_tall),
    ("live-update", live_update),
    ("next-section", next_section),
    ("open-at-login", open_at_login),
    ("pictures", pictures),
    ("record-and-undo", record_and_undo),
    ("section-page", section_page),
    ("skills", skills),
    ("start-and-finish", start_and_finish),
    ("study-days", study_days),
    ("videos", videos),
    ("window", window),
    ("menu-bar", menu_bar),
    // The app has to start for these, each time in another way.
    ("open-and-close", open_and_close),
    ("first-open", first_open),
    ("reminder", reminder),
];

/// What needs a disk or a second program, and no app.
const REST_OF_IT: [(&str, Work); 7] = [
    ("disk: only this user can read the data", only_this_user),
    ("disk: many writers at once", many_writers),
    ("disk: killed while saving", killed_while_saving),
    ("disk: the first builds' file", first_builds),
    ("disk: the old app's file", old_app),
    ("command: a reader that went away", gone_reader),
    ("command: an app that ends or hangs up", half_an_app),
];

/// A study folder, and the app that is open on it, if one is.
struct Trial {
    home: PathBuf,
}

impl Trial {
    /// The invented plan, with a tutor's thread and a book that is there.
    fn new(home: PathBuf) -> Self {
        store::private_folder(&home).unwrap();
        fs::write(home.join("A Book of Numbers.pdf"), "%PDF-1.4\n").unwrap();
        let trial = Self { home };
        trial.put_back();
        trial
    }

    fn put_back(&self) {
        let mut record = Record::lines(PLAN).unwrap();
        books::keep(&mut record, &serde_json::from_str(REST).unwrap()).unwrap();
        fs::write(self.home.join("maths.record"), record.write()).unwrap();
        for file in ["opened", "reminder"] {
            let _ = fs::remove_file(self.home.join(file));
        }
        for folder in ["backups", "pictures"] {
            let _ = fs::remove_dir_all(self.home.join(folder));
        }
        let book = self.home.join("A Book of Numbers.pdf");
        self.run(&["set", "subject", "num", &format!("file={}", book.display())])
            .unwrap();
    }

    /// Runs a command here, which takes no program, and has the app look, as the command line does.
    fn run(&self, words: &[&str]) -> store::Result<Value> {
        let words: Vec<String> = words.iter().map(ToString::to_string).collect();
        let output = command::run(&self.home, &words, true)?;
        socket::ask(&self.home, &["refresh".into()])?;
        Ok(output.json)
    }

    #[track_caller]
    fn ok(&self, line: &str) -> Value {
        self.run(&words(line))
            .unwrap_or_else(|error| panic!("{line}: {error}"))
    }

    fn command(&self, words: &[&str]) -> Command {
        let mut command = Command::new(maths());
        command.args(words).env("MATHS_HOME", &self.home);
        command.stdin(Stdio::null());
        command
    }

    /// Runs the command line as a program: whether it went well, and what it said.
    fn typed(&self, line: &str) -> (bool, String) {
        let done = self.command(&words(line)).output().unwrap();
        let said = [done.stdout, done.stderr].concat();
        let code = done.status.code();
        assert!(matches!(code, Some(0 | 1)), "{line} ended with {code:?}");
        (code == Some(0), String::from_utf8(said).unwrap())
    }

    /// Asks the open app.
    #[track_caller]
    fn ask(&self, line: &str) -> Value {
        let words: Vec<String> = words(line).iter().map(ToString::to_string).collect();
        socket::ask(&self.home, &words)
            .unwrap()
            .unwrap_or_else(|| panic!("{line}: the app is gone"))
    }

    #[track_caller]
    fn app(&self, line: &str) -> Value {
        let answer = self.ask(line);
        assert_ne!(answer["ok"], false, "{line}: {answer}");
        answer
    }

    fn input(&self, line: &str) -> Value {
        self.app(&format!("input {line}"))
    }

    fn state(&self) -> Value {
        self.app("state")
    }

    /// Presses a control by its whole name, as VoiceOver does.
    #[track_caller]
    fn press(&self, name: &str) {
        let done = self.ask(&format!("input voice \"{name}\""));
        assert_eq!(done["ok"], true, "{name}: {done}, on {:?}", self.controls());
    }

    /// The controls of the page.
    fn controls(&self) -> Vec<String> {
        strings(&self.state()["controls"])
    }

    /// The only control whose name starts like this.
    #[track_caller]
    fn control(&self, start: &str) -> String {
        let all = self.controls();
        let found: Vec<_> = all.iter().filter(|name| name.starts_with(start)).collect();
        assert_eq!(found.len(), 1, "{start} in {all:?}");
        found[0].clone()
    }

    fn says(&self) -> String {
        let state = self.state();
        [strings(&state["text"]), strings(&state["controls"])]
            .concat()
            .join("\n")
    }

    /// The page says all of these.
    #[track_caller]
    fn shows(&self, texts: &[&str]) {
        let said = self.says();
        for text in texts {
            assert!(said.contains(text), "no {text:?} in:\n{said}");
        }
    }

    #[track_caller]
    fn on(&self, page: &str) {
        assert_eq!(self.state()["page"], page);
    }

    #[track_caller]
    fn focus(&self, name: &str) {
        assert_eq!(self.state()["focus"], name);
    }

    /// What would have been opened, each on a line.
    fn opened(&self) -> Vec<String> {
        let opened = fs::read_to_string(self.home.join("opened")).unwrap_or_default();
        opened.lines().map(Into::into).collect()
    }

    /// The page in its window, as it is on the screen.
    fn picture(&self) -> Vec<u8> {
        let file = self.home.join("page.png");
        self.app(&format!("screenshot \"{}\" --window", file.display()));
        fs::read(file).unwrap()
    }

    /// Whether an app is there. It is not asked anything, since that would keep it open.
    fn open(&self) -> bool {
        std::os::unix::net::UnixStream::connect(self.home.join("app.sock")).is_ok()
    }

    /// Opens the app the way a double click does, and waits for its page.
    fn launch(&self, more: &[(&str, &Path)]) -> App {
        let mut app = Command::new(program());
        app.env("MATHS_HOME", &self.home).envs(more.iter().copied());
        let app = App(quiet(&mut app).spawn().unwrap());
        until("the app is running", || self.open());
        app
    }
}

/// An app that was started here. It is ended with the test, however that goes.
struct App(Child);

impl App {
    fn ended(&mut self) -> bool {
        self.0.try_wait().unwrap().is_some()
    }

    #[track_caller]
    fn ends(&mut self) {
        let began = Instant::now();
        while !self.ended() {
            assert!(began.elapsed() < PATIENCE, "it is still running");
            thread::sleep(Duration::from_millis(3));
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn quiet(command: &mut Command) -> &mut Command {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}

/// Waits for something that another program does.
#[track_caller]
fn until(what: &str, true_now: impl Fn() -> bool) {
    let began = Instant::now();
    while !true_now() {
        assert!(began.elapsed() < PATIENCE, "never: {what}");
        thread::sleep(Duration::from_millis(3));
    }
}

/// The words of a line. Those between quotes are one.
fn words(line: &str) -> Vec<&str> {
    let parts = line.split('"').enumerate();
    parts
        .flat_map(|(at, part)| match at % 2 {
            1 => vec![part],
            _ => part.split_whitespace().collect(),
        })
        .collect()
}

fn strings(list: &Value) -> Vec<String> {
    let list = list.as_array().into_iter().flatten();
    list.filter_map(|text| Some(text.as_str()?.to_owned()))
        .collect()
}

// ---- The features ------------------------------------------------------------

fn agents(t: &Trial) {
    t.app("hide");
    t.app("press Courses");
    let state = t.state();
    assert_eq!(
        (&state["open"], &state["page"]),
        (&json!(false), &json!("courses"))
    );
    assert_eq!(t.ask("press \"Nothing like this\"")["ok"], false);
    assert_eq!(
        t.ask("press Settings")["ok"],
        false,
        "the menu is not opened unseen"
    );
    assert_eq!(t.ask("show nowhere")["ok"], false);

    // Through the command line, in another folder than the app is in.
    let shown = t.typed("show num/1.1");
    assert_eq!(shown, (true, "Shown.\n".into()));
    assert_eq!(t.state()["open"], true);
    let file = t.home.join("drawn.png");
    let drawn = t
        .command(&["screenshot", "drawn.png", "--dark"])
        .current_dir(&t.home)
        .output();
    assert!(drawn.unwrap().status.success() && file.exists());
    t.app("hide");
    assert_eq!(t.state()["open"], false);

    // The driver is told which app and which window. This one says what it was told.
    let tools = t.home.join("tools");
    fs::create_dir_all(&tools).unwrap();
    let driver = tools.join("cua-driver");
    fs::write(
        &driver,
        "#!/bin/sh\nprintf '{\"tool\":\"%s\",\"told\":%s}' \"$2\" \"$3\"\n",
    )
    .unwrap();
    fs::set_permissions(&driver, fs::Permissions::from_mode(0o755)).unwrap();
    let drive = |words: &[&str]| {
        let done = t.command(words).env("PATH", &tools).output().unwrap();
        (
            done.status.success(),
            serde_json::from_slice(&done.stdout).unwrap_or(Value::Null),
        )
    };
    let pid = t.state()["pid"].clone();
    let (done, told) = drive(&["drive", "click", r#"{"x":1}"#]);
    let right = json!({ "x": 1, "pid": pid, "session": "maths" });
    assert_eq!(
        (done, &told["tool"], &told["told"]),
        (true, &json!("click"), &right)
    );
    assert!(
        !drive(&["drive", "get_window_state"]).0,
        "there is no window"
    );
    assert!(!drive(&["drive", "click", "not JSON"]).0);
    t.app("show");
    let (_, told) = drive(&["drive", "get_window_state"]);
    assert_eq!(told["told"]["window_id"], t.state()["window"]);

    let socket = fs::metadata(t.home.join("app.sock")).unwrap();
    assert_eq!(socket.permissions().mode() & 0o777, 0o600);
    let ports = Command::new("/usr/sbin/lsof")
        .args(["-nP", "-a", "-i", "-p", &pid.to_string()])
        .output();
    assert_eq!(ports.unwrap().stdout, b"", "it listens on the network");
}

fn all_courses(t: &Trial) {
    t.press("Courses");
    t.on("courses");
    t.shows(&["of 5 sections done", "1 h 10 min", "2. Undergraduate core"]);
    t.press("Something later");
    t.on("later");
    t.press("Back");
    t.press("Numbers");
    t.on("num");
}

fn answers_for_programs(t: &Trial) {
    let (done, said) = t.typed("today --json");
    let said: Value = serde_json::from_str(&said).unwrap();
    assert_eq!((done, &said["next"]["title"]), (true, &json!("Points")));
    let (done, said) = t.typed("subject nobody --json");
    let said: Value = serde_json::from_str(&said).unwrap();
    assert_eq!((done, &said["ok"]), (false, &json!(false)));
    for wrong in [
        "nonsense",
        "today extra",
        "open num video",
        "open geo tutor",
        "menu Nothing",
    ] {
        assert!(!t.typed(wrong).0, "{wrong}");
    }
    assert!(t.typed("open num book 2.1").0);
    assert!(t.opened()[0].ends_with("A%20Book%20of%20Numbers.pdf#page=20"));
    // Words that begin with a line are only words behind `--note`.
    for note in ["-h", "--help", "--json"] {
        assert!(
            t.command(&["log", "geo", "10", "--again", "--note", note])
                .output()
                .unwrap()
                .status
                .success()
        );
        assert_eq!(t.ok("subject geo")["log"][0]["note"], note);
    }
    assert!(t.typed("--help").1.contains("maths start"));
}

fn change_anything(t: &Trial) {
    t.ok("add subject id=top name=Topology \"book=Munkres, Topology\" role=main");
    t.ok("add section subject=top label=12 \"title=Open sets\" page=75");
    t.app("show top");
    t.shows(&["Topology", "Open sets"]);
    t.ok("set section top/12 \"title=Sets that are open\"");
    t.shows(&["Sets that are open"]);
    let program = t.typed("set subject top file=file:///System/Applications/Calculator.app");
    assert!(
        !program.0 && program.1.contains("is not a book"),
        "{}",
        program.1
    );
    t.ok("remove section top/12");
    assert!(!t.says().contains("Sets that are open"));
}

fn charts(t: &Trial) {
    for (day, minutes) in [("12-15", 40), ("12-23", 95), ("12-24", 75)] {
        t.ok(&format!("log num {minutes} --day 2026-{day}"));
    }
    t.app("show num");
    t.shows(&[
        "4 h 20 min",
        "50 min, 7 to 13 Dec",
        "1 of 2 exercises solved unaided",
    ]);
    // The chart is one stop for the keyboard, on its highest column.
    t.input(BACK_TAB);
    for _ in 0..100 {
        if t.state()["focus"].as_str().unwrap().contains(" Dec") {
            break;
        }
        t.input(BACK_TAB);
    }
    t.focus("2 h 50 min, 21 to 27 Dec");
    t.input(LEFT);
    t.focus("40 min, 14 to 20 Dec");
    t.input(BACK_TAB);
    assert!(!t.state()["focus"].as_str().unwrap().contains(" Dec"));
    t.app("show courses");
    t.shows(&["4 h 40 min", "1 h 35 min, Wednesday 23 Dec"]);
}

fn checks(t: &Trial) {
    t.ok("log num 50 --finish --day 2026-12-21");
    t.ok("first num");
    let title = "Check: 1 Whole numbers";
    t.shows(&[title]);
    t.press("Start");
    t.shows(&["Passed", "Not passed"]);
    t.press("Passed");
    let kept = t.ok("subject num")["checks"].clone();
    assert_eq!(kept[0]["status"], "passed", "{kept}");
}

fn copies(t: &Trial) {
    t.ok("log geo 40 --finish");
    let data = t.home.join("maths.record");
    let whole = fs::read(&data).unwrap();
    fs::write(&data, &whole[..whole.len() / 2]).unwrap();
    assert!(!t.typed("today").0);
    t.app("hide");
    t.app("show");
    t.press(&t.control("Put back"));
    t.shows(&["Points"]);
    let files = fs::read_dir(t.home.join("backups")).unwrap();
    let kept = files.filter(|file| {
        fs::read(file.as_ref().unwrap().path()).unwrap() == whole[..whole.len() / 2]
    });
    assert_eq!(kept.count(), 1, "the damaged file is kept");
}

fn course_page(t: &Trial) {
    t.app("show num");
    t.shows(&["of 3 sections done", "1 Whole numbers, chapter"]);
    t.press("2 Fractions, chapter");
    t.on("chapter:num/2 Fractions");
    t.press("2.1 Halves, ½, Numbers");
    t.on("num/2.1");
    t.press("Back");
    t.press("Back");
    t.press("Open the Numbers tutor");
    assert_eq!(t.opened(), ["t3code://threads/env/num"]);
}

/// The way from a day to a page of a book, as the user described it.
fn calendar(t: &Trial) {
    t.press("Calendar");
    t.on(DAY);
    t.shows(&["December 2026", "Friday 25 December"]);
    t.press(&t.control("Monday 28 December, "));
    t.on("2026-12-28");
    t.press(&t.control("A Points"));
    t.on("geo/A");
    t.press("Back");
    t.on("2026-12-28");
    // From day to day is one page that turns, so one step leads out of it.
    t.press("Day after");
    t.on("2026-12-29");
    // In a small window the day is below its month, and comes into sight when it is pressed.
    t.input("size 820 500");
    assert_eq!(t.input("")["top"], 0.0);
    t.press(&t.control("Monday 28 December, "));
    assert!(t.input("")["top"].as_f64() > Some(100.0));
    t.input("size 1120 720");
    t.press("Month before");
    t.shows(&["November 2026"]);
    t.press("Back");
    t.on("today");
    t.app("show 2026-12-09");
    t.shows(&["1 h 10 min", "studied", "Review"]);
    t.press("Numbers");
    t.on("num");
    t.press("A Book of Numbers by Author One");
    t.on("book:num");
    t.shows(&["2nd edition", "Clear", "Uni A"]);
    t.press("1 Whole numbers, chapter");
    t.on("chapter:num/1 Whole numbers");
    t.shows(&["5 to 19"]);
}

fn books_and_their_pages(t: &Trial) {
    t.press("Books");
    t.on("books");
    t.press("A Book of Numbers by Author One");
    t.shows(&["You are on page 9, in"]);
    t.press("Open at page 9");
    assert!(t.opened()[0].ends_with("A%20Book%20of%20Numbers.pdf#page=9"));
    // One that says which of its pages is the first with a number. Some say that nothing stands
    // before the number, and some do not say it.
    for before in ["", "/P()"] {
        let labels = format!("0<</S/r>>4<</S/D{before}>>11<</S/D/P(A-)>>");
        let book = t.home.join("labels.pdf");
        fs::write(&book, pdf(12, &labels)).unwrap();
        let (done, said) = t.typed(&format!("set subject num file={}", book.display()));
        assert!(done, "{said}");
        t.shows(&["You are on page 5, in"]);
        t.press("Open at page 5");
        assert!(t.opened().last().unwrap().ends_with("labels.pdf#page=9"));
    }
    // Only a PDF can be opened at a page, so nothing else is offered so.
    let epub = t.home.join("numbers.epub");
    fs::write(&epub, "").unwrap();
    t.ok(&format!("set subject num file={}", epub.display()));
    t.press("Open the book");
}

/// A PDF of empty pages that says how they are numbered.
fn pdf(pages: usize, labels: &str) -> String {
    let kids: Vec<String> = (0..pages).map(|page| format!("{} 0 R", page + 3)).collect();
    let mut parts = vec![
        format!("<</Type/Catalog/Pages 2 0 R/PageLabels<</Nums[{labels}]>>>>"),
        format!("<</Type/Pages/Count {pages}/Kids[{}]>>", kids.join(" ")),
    ];
    parts.resize(
        pages + 2,
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 9 9]>>".into(),
    );
    let (mut file, mut places) = ("%PDF-1.4\n".to_owned(), String::new());
    for (index, part) in parts.iter().enumerate() {
        places += &format!("{:010} 00000 n \n", file.len());
        file += &format!("{} 0 obj{part}endobj\n", index + 1);
    }
    let (size, start) = (parts.len() + 1, file.len());
    format!(
        "{file}xref\n0 {size}\n0000000000 65535 f \n{places}trailer<</Size {size}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF\n"
    )
}

/// Pictures come while the page is open, and stay on the disk.
fn pictures(t: &Trial) {
    let plain = t.picture();
    let cover = t.home.join("cover.png");
    t.app(&format!("screenshot \"{}\"", cover.display()));
    let link = format!("file://{}", cover.display());
    t.ok(&format!("set subject geo cover={link}"));
    let copy = maths::pictures::file(&t.home, &link);
    until("the picture is here", || copy.exists());
    until("the page shows it", || t.picture() != plain);
    assert_eq!(fs::read(copy).unwrap(), fs::read(cover).unwrap());
    // One that cannot be had is drawn, and is not asked for again and again.
    let gone = format!("file://{}/nothing.png", t.home.display());
    t.ok(&format!("set subject geo cover={gone}"));
    let left = maths::pictures::file(&t.home, &gone).with_extension("none");
    until("it is left alone", || left.exists());
    assert!(t.picture() == plain);
}

fn window(t: &Trial) {
    let size = |line: &str| {
        t.input(line);
        let mut controls = t.controls();
        // The other courses' books stand on the shelf only where there is room for them.
        controls.retain(|name| !name.contains(" by "));
        // What comes next moves before the contents in a narrow one.
        controls.sort_unstable();
        // Their names are on the shelf and in the list below it.
        controls.dedup();
        controls
    };
    // On a small screen it opens smaller than this.
    t.input("size 1120 720");
    let wide = t.picture();
    let named = size("size 500 600");
    assert!(t.picture() != wide, "the page is laid out again");
    // A smaller window says the same.
    assert_eq!(size("size 1120 720"), named);
    assert!(t.picture() == wide);
    // The bar stays while the page scrolls, and its controls with it.
    t.input("size 500 480");
    assert!(t.input("wheel 300")["top"].as_f64() > Some(100.0));
    let top = t.input("")["top"].as_f64().unwrap();
    t.input(&format!("click 180 {}", top + 27.0));
    t.on("courses");
    assert_eq!(t.input("")["top"], 0.0);
    // Back leads to where the reader was.
    t.input("key 33 command");
    t.on("today");
    assert_eq!(t.input("")["top"], top);
    t.input("size 1120 720");
}

fn do_another_first(t: &Trial) {
    t.app("show num");
    t.press("Do this next");
    t.app("show today");
    t.shows(&["Adding", "A Points, Géométrie"]);
    let (_, order) = t.typed("order");
    assert!(order.contains("From here:  num:tutor geo num"), "{order}");
}

fn exercises(t: &Trial) {
    t.app("show num/1.2");
    t.ok("exercise add num 1.2 1 2 3 --difficulty routine");
    t.shows(&["Exercise 3, routine, to do"]);
    t.press("Exercise 3, routine, to do");
    t.on("num/1.2/3");
    t.press("Solved with a hint");
    t.press("Back");
    t.shows(&["Exercise 3, routine, solved with a hint"]);
    t.ok("exercise mark num 1.2 1 2 unaided");
    t.ok("exercise mark num 1.2 3 hint");
    t.shows(&[
        "Exercise 2, routine, solved unaided",
        "Exercise 3, routine, solved with a hint",
    ]);
}

fn bring_in(t: &Trial) {
    let old = t.home.join("old.db");
    sqlite(&old, include_str!("plan/old.sql"));
    let bytes = fs::read(&old).unwrap();
    let line = format!("import \"{}\"", old.display());
    assert!(
        !t.typed(&line).0,
        "data that is here is never overwritten unasked"
    );
    t.ok("log geo 40");
    let mine = fs::read(t.home.join("maths.record")).unwrap();
    let kept = t.ok(&format!("{line} --replace"))["kept"].clone();
    assert_eq!(fs::read(kept.as_str().unwrap()).unwrap(), mine);
    assert_eq!(fs::read(&old).unwrap(), bytes, "the old file is only read");
    t.shows(&["Points"]);
    let same = Store::open(&t.home).unwrap().record;
    assert_eq!(
        same.text().lines().collect::<Vec<_>>(),
        PLAN.lines().collect::<Vec<_>>()
    );
    let rest: serde_json::Map<String, Value> = serde_json::from_str(REST).unwrap();
    assert_eq!(books::rest(&same).unwrap(), rest);
}

fn keys_and_voiceover(t: &Trial) {
    for page in [
        "today", "calendar", "courses", "num", "num/1.2", "books", "book:num", "videos",
    ] {
        t.app(&format!("show {page}"));
        for voice in t.input("")["voices"].as_array().unwrap() {
            let named = voice["name"]
                .as_str()
                .is_some_and(|name| !name.trim().is_empty());
            let big = voice["size"]
                .as_array()
                .unwrap()
                .iter()
                .all(|side| side.as_f64() > Some(0.0));
            assert!(named && big && voice["role"].is_string(), "{page}: {voice}");
        }
    }
    t.app("show today");
    let plain = t.picture();
    // The pointer and the keyboard each show where they are.
    t.input("move 160 27");
    let pointed = t.picture();
    t.input("move 1 1");
    assert!(pointed != plain && t.picture() == plain);
    t.input(TAB);
    assert!(t.picture() != plain);
    for _ in 0..20 {
        if t.state()["focus"] == "Start" {
            break;
        }
        t.input(TAB);
    }
    t.focus("Start");
    t.input(RETURN);
    t.shows(&["Finish"]);
    t.input(ESCAPE);
    until("Escape closes the page", || t.state()["open"] == false);
}

fn light_dark_and_tall(t: &Trial) {
    let [light, dark] = ["light", "dark"].map(|look| {
        let file = t.home.join(look);
        t.app(&format!("screenshot \"{}\" --{look}", file.display()));
        fs::read(file).unwrap()
    });
    assert!(light != dark && light.starts_with(b"\x89PNG") && dark.starts_with(b"\x89PNG"));
    let mut store = Store::open(&t.home).unwrap();
    for n in 0..60 {
        let cells = [
            ("subject", "num".into()),
            ("label", format!("3.{n}")),
            ("title", format!("Section {n}")),
            ("chapter", "3 Long".into()),
        ];
        store.record.insert("section", &cells).unwrap();
        let ids = store.record.sections.iter().map(|section| section.id);
        store.record.sections.last_mut().unwrap().id = maths::record::next(ids);
    }
    fs::write(t.home.join("maths.record"), store.record.write()).unwrap();
    t.app("show num");
    t.shows(&["3.59"]);
    assert!(t.state()["height"].as_f64() > Some(1100.0));
    let top = |line: &str| t.input(line)["top"].as_f64().unwrap();
    assert_eq!(top(""), 0.0);
    let turned = top("wheel 400");
    assert!(turned > 100.0, "the wheel scrolls it: {turned}");
    // The keyboard goes round, and the page with it.
    assert!(top(BACK_TAB) > turned, "to the last control");
    // The bar comes before the page's first control, and hides none of them.
    for _ in 0..8 {
        t.input(DOWN);
    }
    assert!(top("") < turned, "and on to the first");
}

fn live_update(t: &Trial) {
    let before = t.picture();
    assert!(t.typed("log geo 45 --finish").0);
    t.shows(&["Adding"]);
    assert!(t.picture() != before, "the open page was drawn again");
}

fn next_section(t: &Trial) {
    t.ok("set section num/1.2 needs=1.1");
    t.ok("set section num/2.1 needs=1.2");
    t.ok("first num");
    t.shows(&["Numbers", "Adding", "1.1 Counting", "2.1 Halves, ½"]);
    t.app("show num/1.2");
    t.shows(&["Builds on", "Leads to"]);
    t.press(&t.control("1.1 Counting"));
    t.on("num/1.1");
    t.press("Back");
    t.on("num/1.2");
}

fn open_at_login(t: &Trial) {
    assert!(
        t.app("menu")["message"]
            .as_str()
            .unwrap()
            .contains("Open at Login")
    );
    let before = t.app("login")["message"].clone();
    assert!(before.as_str().unwrap().starts_with("Maths "));
    // An app that is tried out changes nothing on this Mac.
    let refused = t.ask("login on");
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("Only the finished app"),
        "{refused}"
    );
    assert_eq!(t.app("login")["message"], before);
}

fn record_and_undo(t: &Trial) {
    let before = t.says();
    t.ok("log geo 40 --finish");
    assert_ne!(t.says(), before);
    t.press(&t.control("Undo"));
    t.shows(&["Points"]);
    assert!(t.ok("subject geo")["log"].as_array().unwrap().is_empty());
}

fn section_page(t: &Trial) {
    t.app("show num/1.2");
    t.shows(&["1.2 Adding, Numbers", "9 to 19"]);
    let before = t.says();
    t.ok("unit done num 1.2");
    assert_ne!(t.says(), before);
    t.ok("unit todo num 1.2");
    assert_eq!(t.says(), before);
}

fn skills(t: &Trial) {
    t.app("show num");
    t.ok("skill set num \"Carrying the one\" 4");
    t.shows(&["Carrying the one"]);
}

fn start_and_finish(t: &Trial) {
    t.ok("first num");
    t.press("Start");
    t.shows(&["Finish"]);
    let opened = t.opened();
    assert_eq!(opened.len(), 2, "{opened:?}");
    assert!(opened.contains(&"t3code://threads/env/num".into()));
    let book = |link: &String| {
        link.starts_with("file:///") && link.ends_with("A%20Book%20of%20Numbers.pdf#page=9")
    };
    assert!(opened.iter().any(book), "{opened:?}");
    t.press(&t.control("Finish"));
    t.shows(&["Halves, ½"]);
    assert_eq!(t.ok("subject num 1.2")["done"], true);
    t.ok("undo");

    // With the book gone the tutor opens, and it says what is missing.
    let book = t.home.join("A Book of Numbers.pdf");
    fs::rename(&book, t.home.join("away")).unwrap();
    let (done, said) = t.typed("start num");
    fs::rename(t.home.join("away"), &book).unwrap();
    assert!(done && said.contains("set subject num file="), "{said}");
    assert_eq!(t.opened()[2..], ["t3code://threads/env/num"]);
    t.ok("discard");

    // One press on the wrong button does not cost the session.
    t.ok("start num --minutes 30 --quiet");
    t.press("Discard this session");
    t.shows(&["Discarded 30 min of"]);
    t.press("Go on with the discarded session");
    t.shows(&["Finish"]);
    assert_eq!(t.ok("today")["running"]["minutes"], 30);
    t.ok("discard");

    for set in ["off", "on"] {
        t.app("menu \"Book and Tutor Side by Side\"");
        assert_eq!(t.typed("setting side-by-side").1.trim(), set);
    }
}

fn study_days(t: &Trial) {
    t.app("menu \"Study Days/Friday\"");
    assert_eq!(t.ok("pace")["blocks"], json!([3, 0, 1, 0, 3, 0, 0]));
    t.app("menu \"Blocks a Day/2\"");
    assert_eq!(t.ok("pace")["blocks"], json!([2, 0, 2, 0, 2, 0, 0]));
    t.app("menu \"Ease In, One More Block Each Week\"");
    assert_eq!(t.ok("pace")["ease"], Value::Null);
}

fn videos(t: &Trial) {
    t.ok("add video subject=num section=1.2 title=Halving url=https://example.org/halving");
    t.app("show num/1.2");
    t.press("Halving");
    t.press("Watch");
    assert_eq!(t.opened(), ["https://example.org/halving"]);
    t.press("Mark as watched");
    t.press("Videos");
    t.shows(&["Halving, watched"]);
}

fn menu_bar(t: &Trial) {
    assert_eq!(t.state()["kept"], false);
    t.app("menu \"Keep in the Menu Bar\"");
    assert_eq!(t.state()["kept"], true);
    assert!(t.typed("setting menu-bar").1.trim().ends_with("on"));
    t.ok("setting menu-bar off");
    assert_eq!(
        t.state()["kept"],
        false,
        "switched off, the square goes at once"
    );
}

// ---- Starting and ending -----------------------------------------------------

fn open_and_close(t: &Trial) {
    // Opened by hand it shows its page, and when that closes nothing of it is left. It is not
    // asked anything, because a question would keep it.
    let mut app = t.launch(&[]);
    until("the page is there", || {
        t.ask(&format!("input {ESCAPE}"))["ok"] == true
    });
    app.ends();

    let mut app = t.launch(&[]);
    until("the page is there", || t.state()["open"] == true);
    t.on("today");
    t.shows(&["Points"]);
    // A second app on the same data leaves the first alone.
    let mut second = Command::new(program());
    second.env("MATHS_HOME", &t.home);
    assert!(!quiet(&mut second).status().unwrap().success());
    assert!(t.typed("quit").0);
    assert!(!t.open(), "quit has ended it when it returns");
    app.ends();
    assert!(!t.typed("quit").0, "there is nothing to quit");

    // An app that was killed leaves its socket behind, which is in nobody's way.
    let mut app = t.launch(&[]);
    app.0.kill().unwrap();
    app.0.wait().unwrap();
    assert!(t.home.join("app.sock").exists());
    t.ok("setting menu-bar on");
    let mut kept = t.launch(&[]);
    until("the page is there", || {
        t.ask(&format!("input {ESCAPE}"))["ok"] == true
    });
    // Again nothing but this, which finds no page. A question would keep it without the square.
    until("the page is closed", || t.ask("input")["ok"] == false);
    assert!(!kept.ended(), "with the square it goes on without its page");
    let state = t.state();
    assert_eq!(
        (&state["open"], &state["kept"]),
        (&json!(false), &json!(true))
    );
    assert!(t.typed("app").1.contains("Already open"));

    // Nor is it in the way of an app on another folder, which macOS would take for the same one.
    let other = Trial::new(t.home.join("other"));
    assert!(other.typed("state").0, "it opens beside the first");
    other.app("quit");
    t.app("quit");
}

fn first_open(t: &Trial) {
    fs::remove_file(t.home.join("maths.record")).unwrap();
    let person = t.home.join("person");
    fs::create_dir_all(person.join("maths/data")).unwrap();
    let old = person.join("maths/data/maths.db");
    sqlite(&old, include_str!("plan/old.sql"));
    let before = fs::read(&old).unwrap();
    let mut app = t.launch(&[("HOME", &person)]);
    t.press(&t.control("Copy"));
    t.shows(&["Géométrie", "Points"]);
    assert_eq!(fs::read(&old).unwrap(), before);
    assert_eq!(
        Store::open(&t.home).unwrap().record.text().lines().count(),
        PLAN.lines().count()
    );
    t.app("quit");
    app.ends();
}

fn reminder(t: &Trial) {
    let told = t.home.join("told");
    let words_told = || fs::read_to_string(t.home.join("reminder")).unwrap_or_default();
    let becomes = |right: &dyn Fn(&str) -> bool| until("macOS is told", || right(&words_told()));
    // With the app closed, the command has macOS told.
    assert!(t.typed("setting remind 08:30").0);
    becomes(&|words| words.starts_with("8:30 [2, 4] Géométrie") && words.contains("Points"));
    assert!(t.typed("first num").0);
    becomes(&|words| words.contains("Adding"));
    assert!(t.typed("pace 0 0 2 0 0 0 0").0);
    becomes(&|words| words.starts_with("8:30 [4] "));
    assert!(t.typed("setting remind off").0);
    becomes(&str::is_empty);

    // With the app open, the menu does.
    let app = t.launch(&[]);
    t.ok("pace 3 0 1 0 0 0 0");
    t.app("menu \"Remind Me at 08:30 on Study Days\"");
    becomes(&|words| words.starts_with("8:30 [2, 4] Numbers") && words.contains("Adding"));
    t.app("quit");
    drop(app);

    // What macOS gets, from a stand-in: the real one would ask the user.
    let library = stand_in();
    let hand_over = |refused: bool| {
        let _ = fs::remove_file(&told);
        let mut again = Command::new(program());
        again
            .arg("remind")
            .env("MATHS_HOME", &t.home)
            .env_remove("MATHS_OPEN");
        again
            .env("DYLD_INSERT_LIBRARIES", &library)
            .env("REMINDER_LOG", &told);
        if refused {
            again.env("REMINDER_REFUSED", "1");
        }
        quiet(&mut again).status().unwrap();
        let said = fs::read_to_string(&told).unwrap_or_default();
        let set = said.lines().filter(|line| line.starts_with("study-"));
        set.map(Into::into).collect::<Vec<String>>()
    };
    assert!(hand_over(false).is_empty(), "the same is not told twice");
    fs::remove_file(t.home.join("reminder")).unwrap();
    let set = hand_over(false);
    assert_eq!(set.len(), 2, "{set:?}");
    for (line, day) in set.iter().zip(["weekday 2", "weekday 4"]) {
        assert!(
            line.contains(&format!("{day} at 08:30, every week yes, says \"Numbers: ")),
            "{line}"
        );
    }
    fs::write(t.home.join("reminder"), "another").unwrap();
    assert!(
        hand_over(true).is_empty(),
        "when the user says no, nothing is set"
    );
}

// ---- The disk and the command line -------------------------------------------

fn only_this_user(t: &Trial) {
    // What a killed command left behind is not in the way, nor open to others.
    let left = t.home.join("maths.new");
    fs::write(&left, "half").unwrap();
    fs::set_permissions(&left, fs::Permissions::from_mode(0o644)).unwrap();
    t.ok("log geo 10");
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&t.home.join("backups")), 0o700);
    let copies = fs::read_dir(t.home.join("backups")).unwrap();
    let copies: Vec<PathBuf> = copies.map(|copy| copy.unwrap().path()).collect();
    assert!(!copies.is_empty());
    for file in copies.iter().chain([&t.home.join("maths.record")]) {
        assert_eq!(mode(file), 0o600, "{}", file.display());
    }
    // A folder that was not there yet.
    let old = t.home.join("old.db");
    sqlite(&old, include_str!("plan/old.sql"));
    let new = Trial {
        home: t.home.join("new/folder"),
    };
    new.run(&["import", old.to_str().unwrap()]).unwrap();
    assert_eq!(mode(&new.home), 0o700);
}

fn many_writers(t: &Trial) {
    let log = || {
        t.command(&["log", "geo", "10", "--again"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    };
    let children: Vec<Child> = (0..8).map(|_| log()).collect();
    // Writers in this program are kept apart as well.
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..10 {
                    t.ok("log geo 10 --again");
                }
            });
        }
    });
    for mut child in children {
        assert!(child.wait().unwrap().success());
    }
    assert_eq!(t.ok("today")["blocks"]["minutes"], 480);
}

fn killed_while_saving(t: &Trial) {
    let sessions = || {
        let record = Store::open(&t.home).unwrap().record;
        record.check().unwrap();
        record.sessions.len()
    };
    let save = || {
        let mut log = t.command(&["log", "geo", "10", "--again"]);
        log.stdout(Stdio::null()).spawn().unwrap()
    };
    let (mut saved, mut killed) = (sessions(), 0);
    let mut whole = Duration::MAX;
    for round in 0.. {
        assert!(round < 200, "only {killed} runs were killed");
        if killed == 10 {
            break;
        }
        let began = Instant::now();
        let mut child = save();
        // Another moment each time, more of them near the end, where it writes. How long a whole
        // one takes changes with what else this Mac does.
        if whole < Duration::MAX && round % 8 != 0 {
            thread::sleep(whole * (8 + round % 8) / 16);
            let _ = child.kill();
        }
        let done = child.wait().unwrap().success();
        if done {
            whole = whole.min(began.elapsed());
        }
        killed += usize::from(!done);
        let now = sessions();
        assert!(
            now == saved + 1 || (!done && now == saved),
            "a session that was reported saved is missing"
        );
        saved = now;
    }
}

fn first_builds(t: &Trial) {
    fs::remove_file(t.home.join("maths.record")).unwrap();
    let first = t.home.join("maths.db");
    sqlite(&first, include_str!("plan/first.sql"));
    let copy = fs::read(&first).unwrap();
    // Commands at the same moment bring it over once.
    let children = [(); 4].map(|()| t.command(&[]).stdout(Stdio::null()).spawn().unwrap());
    for mut child in children {
        assert!(child.wait().unwrap().success());
    }
    assert!(!first.exists());
    let today = t.ok("today");
    assert_eq!(
        (
            &today["next"]["subject"],
            &today["next"]["exercises"]["unaided"]
        ),
        (&json!("geo"), &json!(1))
    );
    assert_eq!(t.ok("course num")["books"][0]["title"], "Numbers");
    assert_eq!(t.ok("subject num")["log"][0]["note"], "a\tb");
    t.ok("undo");
    assert_eq!(t.ok("subject num")["sections"][0]["done"], false);
    // A daily copy from then can still be put back.
    fs::write(t.home.join("backups/2026-12-01.db"), copy).unwrap();
    t.ok("restore 2026-12-01");
    assert_eq!(t.ok("subject num")["sections"][0]["done"], true);
}

fn old_app(t: &Trial) {
    let record = t.home.join("maths.record");
    fs::remove_file(&record).unwrap();
    let junk = t.home.join("junk.db");
    fs::write(
        &junk,
        "not a database, only some text that is long enough to look at",
    )
    .unwrap();
    let other = t.home.join("other.db");
    sqlite(&other, "CREATE TABLE units (id);");
    for file in [&junk, &other, &"/nowhere/maths.db".into()] {
        assert!(import::import(file).is_err(), "{}", file.display());
        assert!(t.run(&["import", file.to_str().unwrap()]).is_err());
    }
    assert!(!record.exists());

    // The old app is open, and what it wrote last is in a file of its own.
    let old = t.home.join("old.db");
    sqlite(&old, include_str!("plan/old.sql"));
    let mut app = Command::new(SQLITE)
        .arg(&old)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut says = BufReader::new(app.stdout.take().unwrap());
    let mut typed = app.stdin.take().unwrap();
    writeln!(typed, "PRAGMA journal_mode = WAL; UPDATE subjects SET name = 'Open' WHERE id = 'num'; SELECT 'ready';").unwrap();
    let mut line = String::new();
    while !line.contains("ready") {
        assert_ne!(says.read_line(&mut line).unwrap(), 0, "{line}");
    }
    let name = |old: &Path| import::import(old).unwrap().0.subjects[0].name.clone();
    assert!(fs::metadata(t.home.join("old.db-wal")).unwrap().len() > 0);
    assert_eq!(name(&old), "Open");
    drop(typed);
    app.wait().unwrap();
    assert_eq!(name(&old), "Open");
}

fn gone_reader(t: &Trial) {
    for (words, code) in [(&["courses"][..], 0), (&["no-such-thing"], 1)] {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let mut command = t.command(words);
        let ended = command
            .stdout(writer.try_clone().unwrap())
            .stderr(writer)
            .status()
            .unwrap();
        assert_eq!(ended.code(), Some(code), "{words:?}: {ended}");
    }
}

fn half_an_app(t: &Trial) {
    let listener = socket::listen(&t.home).unwrap();
    let times = 200;
    let state = ["state".to_owned()];
    let answers: Vec<_> = thread::scope(|scope| {
        scope.spawn(|| listener.incoming().take(times).for_each(drop));
        // It hangs up at another moment each time.
        (0..times).map(|_| socket::ask(&t.home, &state)).collect()
    });
    for answer in answers {
        assert_eq!(answer.unwrap(), None);
    }
    // One that says it is ending has ended only when it hangs up.
    let ended = AtomicBool::new(false);
    thread::scope(|scope| {
        scope.spawn(|| {
            let (mut stream, _) = listener.accept().unwrap();
            writeln!(stream, "{}", json!({ "ok": true, socket::CLOSING: true })).unwrap();
            thread::sleep(Duration::from_millis(30));
            ended.store(true, Ordering::SeqCst);
        });
        socket::ask(&t.home, &["quit".into()]).unwrap();
        assert!(ended.load(Ordering::SeqCst), "quit came back too early");
    });
    drop(listener);
    assert_eq!(socket::ask(&t.home, &state).unwrap(), None);
}

// ---- Running them ------------------------------------------------------------

const SQLITE: &str = "/usr/bin/sqlite3";

fn sqlite(file: &Path, text: &str) {
    let mut made = Command::new(SQLITE)
        .arg("-bail")
        .arg(file)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    made.stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    assert!(made.wait().unwrap().success());
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("app")
}

/// The app that is tried out, and its command line.
fn program() -> PathBuf {
    folder().join("Trial.app/Contents/MacOS/Maths")
}

fn maths() -> PathBuf {
    folder().join("Trial.app/Contents/Helpers/maths")
}

/// The library that answers in place of macOS's notification centre.
fn stand_in() -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/app/reminder.m");
    let library = folder().join("reminder.dylib");
    let made = |file: &Path| fs::metadata(file).and_then(|file| file.modified()).ok();
    if made(&library) < made(&source) {
        let mut clang = Command::new("/usr/bin/clang");
        clang.args([
            "-dynamiclib",
            "-fobjc-arc",
            "-framework",
            "Foundation",
            "-framework",
            "UserNotifications",
            "-o",
        ]);
        assert!(clang.arg(&library).arg(&source).status().unwrap().success());
    }
    library
}

/// Says how one went. A failure has already said where.
fn prove(name: &str, work: impl FnOnce(), failed: &AtomicUsize) {
    let began = Instant::now();
    let done: Result<(), Box<dyn Any + Send>> = catch_unwind(AssertUnwindSafe(work));
    failed.fetch_add(usize::from(done.is_err()), Ordering::SeqCst);
    let mark = if done.is_ok() { "✓" } else { "✗" };
    println!("{mark} {name} ({} ms)", began.elapsed().as_millis());
}

fn main() -> ExitCode {
    let mut given: Vec<String> = env::args().skip(1).collect();
    let keep = given.iter().position(|word| word == "--keep").map(|at| {
        let folder = PathBuf::from(given.drain(at..at + 2).nth(1).unwrap());
        fs::create_dir_all(&folder).unwrap();
        std::path::absolute(folder).unwrap()
    });
    let wanted =
        |name: &&(&str, Work)| given.is_empty() || given.iter().any(|word| name.0.contains(word));

    // SAFETY: nothing else runs yet that could read them.
    unsafe {
        env::set_var("MATHS_OPEN", "off");
        env::set_var("MATHS_TODAY", DAY);
        env::remove_var("MATHS_QUIET");
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for page in fs::read_dir(root.join(".claude/skills/verify-maths/features")).unwrap() {
        let page = page.unwrap().path();
        let name = page.file_stem().unwrap().to_str().unwrap();
        let tried = FEATURES.iter().any(|(feature, _)| *feature == name);
        assert!(tried || name == "README", "nothing here tries {name}");
    }
    let _ = fs::create_dir_all(folder());
    let mut bundle = Command::new(root.join("app/build.sh"));
    bundle
        .arg(env!("CARGO_BIN_EXE_maths"))
        .arg(folder().join("Trial.app"));
    assert!(
        quiet(&mut bundle).status().unwrap().success(),
        "app/build.sh"
    );

    // The app's socket needs a short path.
    let trials = env::temp_dir().join(format!("maths-{}", std::process::id()));
    let trial = |name: &str| Trial::new(trials.join(name));
    let failed = AtomicUsize::new(0);
    let (one, own) = FEATURES.split_at(27);
    thread::scope(|scope| {
        for (name, work) in own.iter().filter(wanted) {
            scope.spawn(|| prove(name, || work(&trial(name)), &failed));
        }
        scope.spawn(|| {
            for (at, (name, work)) in REST_OF_IT.iter().enumerate().filter(|(_, one)| wanted(one)) {
                prove(name, || work(&trial(&at.to_string())), &failed);
            }
        });
        let shared = trial("one");
        let began = Instant::now();
        for (name, work) in one.iter().filter(wanted) {
            let fresh = || {
                if !shared.open() {
                    // As an agent does: macOS opens the app, without its page.
                    let opened = shared.typed("state --json");
                    let state: Value = serde_json::from_str(&opened.1).unwrap();
                    assert_eq!(
                        (&state["open"], &state["page"]),
                        (&json!(false), &json!("today"))
                    );
                    println!("  opened in {} ms", began.elapsed().as_millis());
                }
                shared.put_back();
                shared.app("hide");
                shared.app("show today");
                work(&shared);
                if let Some(keep) = &keep {
                    shared.app("show");
                    shared.app(&format!("screenshot \"{}/{name}.png\"", keep.display()));
                }
            };
            prove(name, fresh, &failed);
        }
        let _ = socket::ask(&shared.home, &["quit".into()]);
    });
    let _ = fs::remove_dir_all(&trials);
    match failed.into_inner() {
        0 => ExitCode::SUCCESS,
        failed => {
            println!("{failed} failed");
            ExitCode::FAILURE
        }
    }
}
