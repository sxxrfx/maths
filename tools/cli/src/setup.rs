//! `maths setup`: open what a study day needs and put the windows side by side.
//!
//! The tutor thread opens first so macOS switches to the desktop T3 Code is on;
//! the browser window with the book and videos then opens on that same desktop.

use std::{
    collections::HashSet,
    env,
    fmt::Write as _,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use anyhow::{anyhow, bail, ensure, Context, Result};
use chrono::{Datelike, NaiveDate};
use clap::{Args, ValueEnum};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};

use crate::{commands::Output, db, model::Day, plan};

/// How long to wait for a window to appear after asking an app to open it.
const WINDOW_WAIT: Duration = Duration::from_secs(6);
const POLL: Duration = Duration::from_millis(250);
/// A reader app that has to start first takes longer to show the book than a browser a tab.
const READER_WAIT: Duration = Duration::from_secs(12);
/// Polls with no new window before a reader app is taken to have finished opening.
const STEADY_POLLS: usize = 8;
/// A new window can snap back to its own saved frame once, just after it opens.
const PLACE_ATTEMPTS: usize = 4;
const SETTLE: Duration = Duration::from_millis(400);
const T3_APP_PREFIX: &str = "T3 Code";
/// Two frames this close are the same: a window shadow is about this wide.
const TOLERANCE: f64 = 4.0;
/// The tutor keeps at least this much width when a window beside it needs more than half.
const MIN_TUTOR_WIDTH: f64 = 480.0;

/// Reads the screen, the default browser and a file's app, and hides apps; none of it needs a permission.
const DESKTOP_SCRIPT: &str = r"
ObjC.import('AppKit');
function run(argv) {
  var ws = $.NSWorkspace.sharedWorkspace;
  if (argv[0] === 'info') {
    var v = $.NSScreen.mainScreen.visibleFrame;
    var top = $.NSScreen.screens.objectAtIndex(0).frame.size.height;
    var out = { x: v.origin.x, y: top - v.origin.y - v.size.height, width: v.size.width, height: v.size.height };
    var app = argv[1]
      ? $.NSURL.fileURLWithPath(argv[1])
      : ws.URLForApplicationToOpenURL($.NSURL.URLWithString('https://example.com'));
    if (app && !app.isNil()) {
      out.browser = app.path.js;
      var bundle = $.NSBundle.bundleWithURL(app);
      if (bundle && !bundle.isNil() && !bundle.bundleIdentifier.isNil()) out.bundle = bundle.bundleIdentifier.js;
    }
    return JSON.stringify(out);
  }
  if (argv[0] === 'reader') {
    var reader = ws.URLForApplicationToOpenURL($.NSURL.fileURLWithPath(argv[1]));
    return reader && !reader.isNil() ? reader.path.js : '';
  }
  if (argv[0] === 'hide') {
    var keep = {};
    for (var i = 1; i < argv.length; i++) keep[argv[i]] = true;
    var apps = ws.runningApplications, asked = 0;
    for (var j = 0; j < apps.count; j++) {
      var a = apps.objectAtIndex(j);
      // The bridge reports the policy as text; 0 is an ordinary app with a Dock icon.
      if (Number(a.activationPolicy) !== 0 || a.isHidden || keep[String(a.processIdentifier)]) continue;
      // An app kept by path may have no window yet to take a process id from.
      var home = a.bundleURL;
      if (home && !home.isNil() && keep[home.path.js]) continue;
      a.hide;
      asked++;
    }
    return String(asked);
  }
  return '';
}
";

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Args)]
pub struct SetupArgs {
    /// Set up one subject only. Without it, everything planned for the day.
    subject: Option<String>,
    /// Day to set up, YYYY-MM-DD. Defaults to today, or the next study day on a rest day.
    #[arg(long)]
    day: Option<NaiveDate>,
    /// Print what would open and change nothing.
    #[arg(long)]
    dry_run: bool,
    /// Leave the windows where they open.
    #[arg(long)]
    no_arrange: bool,
    /// Leave other apps visible.
    #[arg(long)]
    keep_others: bool,
    /// Side of the screen the tutor thread takes; the browser takes the other.
    #[arg(long, value_enum, default_value_t = Side::Left)]
    tutor: Side,
    /// Put the opening message for the tutor on the clipboard.
    #[arg(long)]
    copy_prompt: bool,
    /// Do not open the tutor thread.
    #[arg(long)]
    no_thread: bool,
    /// Do not open the books.
    #[arg(long)]
    no_books: bool,
    /// Videos to open for each subject.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u8).range(0..=5))]
    videos: u8,
    /// Browser to use instead of the default one: an app name or the path to an app.
    #[arg(long)]
    browser: Option<String>,
}

#[derive(Debug, Serialize)]
struct Plan {
    day: String,
    weekday: String,
    is_today: bool,
    /// The subject whose tutor thread opens.
    focus: Option<String>,
    subjects: Vec<SubjectPlan>,
    prompt: Option<String>,
    /// Things the store does not know yet, each with the command that fixes it.
    missing: Vec<String>,
}

#[derive(Debug, Serialize)]
struct SubjectPlan {
    id: String,
    name: String,
    book: String,
    unit: Option<UnitPlan>,
    book_url: Option<String>,
    /// A book the browser cannot show, such as an EPUB: the file opens in its own app.
    book_app: Option<String>,
    thread: Option<String>,
    videos: Vec<VideoPlan>,
    done: bool,
}

#[derive(Debug, Serialize)]
struct UnitPlan {
    label: String,
    title: String,
    page: Option<i64>,
}

#[derive(Debug, Serialize)]
struct VideoPlan {
    id: i64,
    title: String,
    url: String,
}

#[derive(Debug, Serialize)]
struct Step {
    step: &'static str,
    ok: bool,
    detail: String,
}

impl Step {
    fn ok(step: &'static str, detail: impl Into<String>) -> Self {
        Self {
            step,
            ok: true,
            detail: detail.into(),
        }
    }

    fn failed(step: &'static str, error: &anyhow::Error) -> Self {
        Self {
            step,
            ok: false,
            detail: format!("{error:#}"),
        }
    }
}

pub fn run(conn: &Connection, args: &SetupArgs, today: NaiveDate) -> Result<Output> {
    let plan = build(conn, args, today)?;
    let steps = if args.dry_run {
        Vec::new()
    } else {
        perform(&plan, args)
    };
    let mut json = serde_json::to_value(&plan)?;
    json["dry_run"] = json!(args.dry_run);
    json["steps"] = serde_json::to_value(&steps)?;
    Ok(Output {
        text: to_text(&plan, args, &steps),
        json,
    })
}

fn build(conn: &Connection, args: &SetupArgs, today: NaiveDate) -> Result<Plan> {
    let day = match args.day {
        Some(day) => day,
        None if args.subject.is_some() => today,
        None => next_study_day(conn, today)?,
    };
    let scheduled = scheduled_subjects(conn, day)?;
    let wanted: Vec<(String, bool)> = match &args.subject {
        Some(id) => {
            db::subject_name(conn, id)?;
            let done = scheduled
                .iter()
                .any(|(subject, done)| subject == id && *done);
            vec![(id.clone(), done)]
        }
        None => scheduled,
    };

    let mut missing = Vec::new();
    let mut subjects = Vec::with_capacity(wanted.len());
    for (id, done) in wanted {
        subjects.push(subject_plan(conn, &id, done, args, &mut missing)?);
    }
    let focus = subjects
        .iter()
        .find(|subject| !subject.done)
        .or(subjects.first());
    let prompt = focus.map(prompt_for);
    if let Some(subject) = focus {
        if subject.thread.is_none() && !args.no_thread {
            missing.push(format!(
                "{}: no tutor thread. Set one with `maths subject thread {} <link>`",
                subject.name, subject.id
            ));
        }
    }
    Ok(Plan {
        day: day.to_string(),
        weekday: Day::from(day.weekday()).long_name().to_owned(),
        is_today: day == today,
        focus: focus.map(|subject| subject.id.clone()),
        prompt,
        subjects,
        missing,
    })
}

/// Today when it has a subject to study, otherwise the first later day that does.
fn next_study_day(conn: &Connection, today: NaiveDate) -> Result<NaiveDate> {
    for ahead in 0..=14 {
        let date = today + chrono::Duration::days(ahead);
        let blocks = plan::blocks(conn, date)?;
        if blocks.iter().any(|block| block.subject_id.is_some()) {
            return Ok(date);
        }
    }
    bail!("no study blocks in the next two weeks; add one with `maths schedule set`")
}

/// The day's subjects in block order, each with whether all its blocks are logged.
fn scheduled_subjects(conn: &Connection, day: NaiveDate) -> Result<Vec<(String, bool)>> {
    let mut subjects: Vec<(String, bool)> = Vec::new();
    for block in plan::blocks(conn, day)? {
        let Some(id) = block.subject_id else { continue };
        let done = plan::block_done(conn, day, block.block)?;
        match subjects.iter_mut().find(|(subject, _)| *subject == id) {
            Some((_, all_done)) => *all_done &= done,
            None => subjects.push((id, done)),
        }
    }
    Ok(subjects)
}

fn subject_plan(
    conn: &Connection,
    id: &str,
    done: bool,
    args: &SetupArgs,
    missing: &mut Vec<String>,
) -> Result<SubjectPlan> {
    let (name, book, book_file, thread): (String, String, Option<String>, Option<String>) = conn
        .query_row(
            "SELECT name, book, book_file, thread FROM subjects WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?;
    let unit = conn
        .query_row(
            "SELECT label, title, page FROM units WHERE subject_id = ?1 AND status != 'done'
             ORDER BY position LIMIT 1",
            [id],
            |row| {
                Ok(UnitPlan {
                    label: row.get(0)?,
                    title: row.get(1)?,
                    page: row.get(2)?,
                })
            },
        )
        .optional()?;

    let page = unit.as_ref().and_then(|unit| unit.page);
    let place = match book_file.as_deref() {
        _ if args.no_books => None,
        None => {
            missing.push(format!(
                "{name}: no book file. Set one with `maths subject book {id} <path or link>`"
            ));
            None
        }
        Some(file) => match book_location(file) {
            Ok(place) => Some(place),
            Err(error) => {
                missing.push(format!("{name}: {error:#}"));
                None
            }
        },
    };
    let (book_url, book_app) = match place {
        Some(Book::Tab(url)) => (
            Some(match page {
                Some(page) => format!("{url}#page={page}"),
                None => url,
            }),
            None,
        ),
        Some(Book::Reader(file)) => (None, Some(file)),
        None => (None, None),
    };
    if let (Some(unit), Some(_), None) = (&unit, &book_url, page) {
        missing.push(format!(
            "{name} {}: no page number, so the book opens at the start. Set one with `maths unit page {id} {} <page>`",
            unit.label, unit.label
        ));
    }

    let mut stmt = conn.prepare(
        "SELECT id, title, url FROM videos WHERE subject_id = ?1 AND status = 'todo'
         ORDER BY position LIMIT ?2",
    )?;
    let videos = stmt
        .query_map(params![id, args.videos], |row| {
            Ok(VideoPlan {
                id: row.get(0)?,
                title: row.get(1)?,
                url: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    Ok(SubjectPlan {
        id: id.to_owned(),
        name,
        book,
        unit,
        book_url,
        book_app,
        thread: thread.filter(|_| !args.no_thread),
        videos,
        done,
    })
}

fn prompt_for(subject: &SubjectPlan) -> String {
    match &subject.unit {
        Some(unit) => format!(
            "Tutor me on {}, section {}: {}.",
            subject.book, unit.label, unit.title
        ),
        None => format!("Tutor me on {}.", subject.book),
    }
}

/// Where a book opens.
#[derive(Debug, PartialEq, Eq)]
enum Book {
    /// A link for a browser tab: a web link or a PDF on disk.
    Tab(String),
    /// A file the browser cannot show, opened in the app macOS uses for it.
    Reader(String),
}

fn book_location(file: &str) -> Result<Book> {
    if file.starts_with("http://") || file.starts_with("https://") {
        return Ok(Book::Tab(file.to_owned()));
    }
    let path = Path::new(file);
    ensure!(path.is_absolute(), "book path is not absolute: {file}");
    ensure!(path.is_file(), "book file not found: {file}");
    let is_pdf = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));
    if !is_pdf {
        return Ok(Book::Reader(file.to_owned()));
    }
    let encoded: Vec<String> = file.split('/').map(percent_encode).collect();
    Ok(Book::Tab(format!("file://{}", encoded.join("/"))))
}

/// Turns the link T3 Code shows for a thread into one macOS can open.
pub fn thread_link(input: &str) -> Result<String> {
    let rest = [
        "t3-thread://v2/",
        "t3code://threads/",
        "https://app.t3.codes/threads/",
    ]
    .iter()
    .find_map(|prefix| input.trim().strip_prefix(prefix))
    .with_context(|| {
        format!(
            "not a T3 Code thread link: {input} (expected t3-thread://v2/<environment>/<thread>)"
        )
    })?;
    let (environment, thread) = rest
        .trim_end_matches('/')
        .split_once('/')
        .with_context(|| format!("thread link has no thread id: {input}"))?;
    ensure!(
        !environment.is_empty() && !thread.is_empty() && !thread.contains('/'),
        "thread link is not <environment>/<thread>: {input}"
    );
    Ok(format!(
        "t3code://threads/{}/{}",
        percent_encode(&percent_decode(environment)),
        percent_encode(&percent_decode(thread))
    ))
}

fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = bytes
            .get(index + 1..index + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[index], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                index += 3;
            }
            (byte, _) => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---- Opening and arranging -------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Rect {
    fn area(self) -> f64 {
        self.width * self.height
    }

    /// True when the two frames differ by less than a window shadow's width.
    fn matches(self, other: Rect) -> bool {
        [
            self.x - other.x,
            self.y - other.y,
            self.width - other.width,
            self.height - other.height,
        ]
        .iter()
        .all(|delta| delta.abs() <= TOLERANCE)
    }
}

impl std::fmt::Display for Rect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{},{} {}x{}", self.x, self.y, self.width, self.height)
    }
}

#[derive(Debug)]
struct Desktop {
    screen: Rect,
    browser: Option<Browser>,
}

#[derive(Debug)]
struct Browser {
    path: PathBuf,
    name: String,
    bundle: String,
}

#[derive(Debug, Clone)]
struct Window {
    app: String,
    pid: i64,
    id: i64,
    rect: Rect,
    here: bool,
    front: i64,
}

fn perform(plan: &Plan, args: &SetupArgs) -> Vec<Step> {
    let mut steps = Vec::new();
    let focus = plan
        .subjects
        .iter()
        .find(|subject| Some(&subject.id) == plan.focus.as_ref());
    let urls: Vec<&str> = plan
        .subjects
        .iter()
        .filter_map(|subject| subject.book_url.as_deref())
        .chain(
            plan.subjects
                .iter()
                .flat_map(|subject| subject.videos.iter().map(|video| video.url.as_str())),
        )
        .collect();

    let desktop = match desktop(args.browser.as_deref()) {
        Ok(desktop) => Some(desktop),
        Err(error) => {
            steps.push(Step::failed("desktop", &error));
            None
        }
    };
    let driver = tool("cua-driver");

    // The tutor first: activating T3 Code moves to the desktop its window is on.
    let mut tutor = None;
    if let Some(link) = focus.and_then(|subject| subject.thread.as_deref()) {
        match open(&[link]) {
            Ok(()) => {
                steps.push(Step::ok("tutor", "opened the thread in T3 Code"));
                if let Some(driver) = &driver {
                    tutor = wait_for(driver, |window| {
                        window.app.starts_with(T3_APP_PREFIX) && window.here
                    });
                }
            }
            Err(error) => steps.push(Step::failed("tutor", &error)),
        }
    }

    // The focus subject's book opens last, so it ends up in front.
    let files: Vec<&str> = plan
        .subjects
        .iter()
        .filter(|subject| Some(&subject.id) != plan.focus.as_ref())
        .chain(focus)
        .filter_map(|subject| subject.book_app.as_deref())
        .collect();
    let reader_last = focus.is_some_and(|subject| subject.book_app.is_some());
    let mut readers = Vec::new();
    if !reader_last {
        readers = open_readers(&files, driver.as_deref(), &mut steps);
    }

    let mut pages = None;
    if !urls.is_empty() {
        let browser = desktop
            .as_ref()
            .and_then(|desktop| desktop.browser.as_ref());
        let before: HashSet<i64> = match (&driver, browser) {
            (Some(driver), Some(browser)) => windows(driver)
                .unwrap_or_default()
                .into_iter()
                .filter(|window| window.app == browser.name)
                .map(|window| window.id)
                .collect(),
            _ => HashSet::new(),
        };
        match open_in_browser(browser, &urls) {
            Ok(how) => {
                steps.push(Step::ok("browser", format!("{} tabs, {how}", urls.len())));
                if let (Some(driver), Some(browser)) = (&driver, browser) {
                    pages = wait_for(driver, |window| {
                        window.app == browser.name && window.here && !before.contains(&window.id)
                    })
                    .or_else(|| {
                        front_window(driver, |window| window.app == browser.name && window.here)
                    });
                }
            }
            Err(error) => steps.push(Step::failed("browser", &error)),
        }
    }

    if reader_last {
        readers = open_readers(&files, driver.as_deref(), &mut steps);
    }
    let beside: Vec<(&Window, &str)> = pages
        .iter()
        .map(|window| (window, "browser"))
        .chain(
            readers
                .iter()
                .flat_map(|reader| reader.windows.iter().map(|window| (window, "book"))),
        )
        .collect();

    if !args.no_arrange {
        // Other windows of a book's app, such as the Books library, would stay where they
        // were and could cover the tutor: they go behind the book.
        let behind: Vec<Window> = match &driver {
            Some(driver) => windows(driver)
                .unwrap_or_default()
                .into_iter()
                .filter(|window| {
                    window.here
                        && readers.iter().any(|reader| {
                            reader.name == window.app
                                && !reader.windows.iter().any(|book| book.id == window.id)
                        })
                })
                .collect(),
            None => Vec::new(),
        };
        steps.push(match (&driver, &desktop) {
            (Some(driver), Some(desktop)) => {
                match arrange(driver, desktop.screen, args.tutor, tutor.as_ref(), &beside, &behind) {
                    Ok(detail) => Step::ok("arrange", detail),
                    Err(error) => Step::failed("arrange", &error),
                }
            }
            (None, _) => Step {
                step: "arrange",
                ok: false,
                detail: "cua-driver is not installed, so the windows stay where they opened"
                    .to_owned(),
            },
            (_, None) => Step {
                step: "arrange",
                ok: false,
                detail: "could not read the screen size".to_owned(),
            },
        });
    }

    if !args.keep_others {
        let keep: Vec<String> = tutor
            .iter()
            .chain(beside.iter().map(|(window, _)| *window))
            .map(|window| window.pid.to_string())
            .chain(readers.iter().map(|reader| reader.app.clone()))
            .collect();
        // With nothing of ours on screen, hiding would leave an empty desktop.
        if !keep.is_empty() {
            let mut script_args = vec!["hide"];
            script_args.extend(keep.iter().map(String::as_str));
            steps.push(match script(&script_args) {
                Ok(count) => Step::ok("hide", format!("hid {count} other apps")),
                Err(error) => Step::failed("hide", &error),
            });
        }
    }

    if let (true, Some(prompt)) = (args.copy_prompt, &plan.prompt) {
        steps.push(match copy(prompt) {
            Ok(()) => Step::ok(
                "prompt",
                "copied the opening message; paste it in the thread",
            ),
            Err(error) => Step::failed("prompt", &error),
        });
    }
    steps
}

/// A book open in its own app, with the windows that opened for it.
struct Reader {
    /// Path of the app, which keeps it from being hidden.
    app: String,
    /// The app's name, as the window list gives it.
    name: String,
    windows: Vec<Window>,
}

fn open_readers(files: &[&str], driver: Option<&Path>, steps: &mut Vec<Step>) -> Vec<Reader> {
    let mut readers = Vec::new();
    for file in files {
        let app = match script(&["reader", file]) {
            Ok(app) if !app.is_empty() => app,
            Ok(_) => {
                steps.push(Step::failed("book", &anyhow!("no app opens {file}")));
                continue;
            }
            Err(error) => {
                steps.push(Step::failed("book", &error));
                continue;
            }
        };
        let name = Path::new(&app)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        let before: HashSet<i64> = driver
            .and_then(|driver| windows(driver).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|window| window.app == name)
            .map(|window| window.id)
            .collect();
        if let Err(error) = open(&[file]) {
            steps.push(Step::failed("book", &error));
            continue;
        }
        let title = Path::new(file)
            .file_name()
            .map(|title| title.to_string_lossy().into_owned())
            .unwrap_or_default();
        steps.push(Step::ok("book", format!("{title}, in {name}")));
        let mut opened = Vec::new();
        if let Some(driver) = driver {
            let fresh =
                |window: &Window| window.app == name && window.here && !before.contains(&window.id);
            opened.extend(newest(driver, fresh).or_else(|| {
                // The book was open already, so the app only brought its window forward.
                front_window(driver, |window| window.app == name && window.here)
            }));
        }
        readers.push(Reader {
            app,
            name,
            windows: opened,
        });
    }
    readers
}

/// The tutor's frame and the frame of the windows beside it. `beside_width` is set when
/// one of those windows refuses to be as narrow as half the screen.
fn split(screen: Rect, tutor_side: Side, beside_width: Option<f64>) -> (Rect, Rect) {
    let half = (screen.width / 2.0).floor();
    let beside = beside_width.map(|width| {
        width
            .min(screen.width - MIN_TUTOR_WIDTH)
            .max(screen.width - half)
    });
    let left_width = match (beside, tutor_side) {
        (None, _) => half,
        (Some(width), Side::Left) => screen.width - width,
        (Some(width), Side::Right) => width,
    };
    let left = Rect {
        width: left_width,
        ..screen
    };
    let right = Rect {
        x: screen.x + left_width,
        width: screen.width - left_width,
        ..screen
    };
    match tutor_side {
        Side::Left => (left, right),
        Side::Right => (right, left),
    }
}

fn arrange(
    driver: &Path,
    screen: Rect,
    tutor_side: Side,
    tutor: Option<&Window>,
    beside: &[(&Window, &str)],
    behind: &[Window],
) -> Result<String> {
    ensure!(
        tutor.is_some() || !beside.is_empty(),
        "found no window to place on this desktop"
    );
    let paired = tutor.is_some() && !beside.is_empty();
    let (mut tutor_rect, mut pages_rect) = if paired {
        split(screen, tutor_side, None)
    } else {
        (screen, screen)
    };
    let place_beside = |rect: Rect| -> Result<Vec<Rect>> {
        beside
            .iter()
            .map(|(window, what)| {
                place(driver, window, rect).with_context(|| format!("placing the {what} window"))
            })
            .collect()
    };
    let mut ended = place_beside(pages_rect)?;
    let widest = ended.iter().map(|rect| rect.width).fold(0.0, f64::max);
    if paired && widest > pages_rect.width + TOLERANCE {
        // An app such as Books has a minimum width: the tutor takes what is left.
        (tutor_rect, pages_rect) = split(screen, tutor_side, Some(widest));
        ended = place_beside(pages_rect)?;
    }

    let mut frames = Vec::new();
    if let Some(window) = tutor {
        let now = place(driver, window, tutor_rect).context("placing the tutor window")?;
        frames.push(("tutor", tutor_rect, now));
    }
    frames.extend(
        beside
            .iter()
            .zip(ended)
            .map(|((_, what), now)| (*what, pages_rect, now)),
    );
    let stuck: Vec<String> = frames
        .iter()
        .filter(|(_, asked, now)| !now.matches(*asked))
        .map(|(what, _, now)| format!("the {what} window stayed at {now}"))
        .collect();
    ensure!(stuck.is_empty(), "{}", stuck.join("; "));
    let mut detail = frames
        .iter()
        .map(|(what, asked, _)| format!("{what} at {asked}"))
        .collect::<Vec<_>>()
        .join("; ");
    // Best effort: a window that will not move is only in the way, not a failure.
    let moved = behind
        .iter()
        .filter(|window| place_behind(driver, window, pages_rect, tutor_side))
        .count();
    if moved > 0 {
        let s = if moved == 1 { "" } else { "s" };
        let _ = write!(detail, "; {moved} more window{s} of the book's app behind it");
    }
    Ok(detail)
}

/// Puts a window into `rect`. One the app will not make that narrow keeps its edge on the
/// tutor's boundary and hangs off the screen on the other side, rather than over the tutor.
fn place_behind(driver: &Path, window: &Window, rect: Rect, tutor_side: Side) -> bool {
    let Ok(now) = place(driver, window, rect) else {
        return false;
    };
    if now.width <= rect.width + TOLERANCE || tutor_side == Side::Left {
        return true;
    }
    let x = rect.x + rect.width - now.width;
    place(driver, window, Rect { x, width: now.width, ..rect }).is_ok()
}

/// Sets a window's frame, again if the app moves it while it finishes opening, and
/// returns the frame the window ended at. An app can refuse a size below its minimum.
fn place(driver: &Path, window: &Window, rect: Rect) -> Result<Rect> {
    let request = json!({
        "pid": window.pid, "window_id": window.id,
        "x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height,
    })
    .to_string();
    let mut last: Option<Rect> = None;
    for _ in 0..PLACE_ATTEMPTS {
        output(Command::new(driver).args(["call", "set_window_frame", &request]))?;
        thread::sleep(SETTLE);
        let now = windows(driver)?
            .into_iter()
            .find(|candidate| candidate.id == window.id)
            .map(|candidate| candidate.rect)
            .context("the window closed")?;
        // The same wrong frame twice is the app's answer, not a window still opening.
        if now.matches(rect) || last.is_some_and(|before| before.matches(now)) {
            return Ok(now);
        }
        last = Some(now);
    }
    last.context("the window was never placed")
}

fn desktop(browser: Option<&str>) -> Result<Desktop> {
    let app = browser.map(|name| {
        if name.contains('/') {
            name.to_owned()
        } else {
            format!("/Applications/{}.app", name.trim_end_matches(".app"))
        }
    });
    if let Some(app) = &app {
        ensure!(Path::new(app).is_dir(), "no browser at {app}");
    }
    let mut script_args = vec!["info"];
    script_args.extend(app.as_deref());
    let info: Value = serde_json::from_str(&script(&script_args)?).context("reading the screen")?;
    let number = |key: &str| {
        info[key]
            .as_f64()
            .with_context(|| format!("no screen {key}"))
    };
    let browser = info["browser"].as_str().map(|path| {
        let path = PathBuf::from(path);
        Browser {
            name: path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default(),
            bundle: info["bundle"].as_str().unwrap_or_default().to_owned(),
            path,
        }
    });
    Ok(Desktop {
        screen: Rect {
            x: number("x")?,
            y: number("y")?,
            width: number("width")?,
            height: number("height")?,
        },
        browser,
    })
}

/// Opens the links as tabs of one new window where the browser allows it.
fn open_in_browser(browser: Option<&Browser>, urls: &[&str]) -> Result<&'static str> {
    let Some(browser) = browser else {
        open(urls)?;
        return Ok("in the default browser");
    };
    if browser.bundle == "com.ardia.browser" {
        if let Some(ardia) = tool("ardia") {
            let request = json!({ "urls": urls }).to_string();
            if output(Command::new(ardia).args(["call", "open_window", "--params", &request]))
                .is_ok()
            {
                return Ok("in a new browser window");
            }
        }
    }
    if is_chromium(&browser.path) {
        output(
            Command::new("/usr/bin/open")
                .arg("-na")
                .arg(&browser.path)
                .args(["--args", "--new-window"])
                .args(urls),
        )?;
        return Ok("in a new browser window");
    }
    output(
        Command::new("/usr/bin/open")
            .arg("-a")
            .arg(&browser.path)
            .args(urls),
    )?;
    Ok("in the browser's current window")
}

/// Chromium browsers ship `<Name> Framework.framework` and accept `--new-window`.
fn is_chromium(app: &Path) -> bool {
    std::fs::read_dir(app.join("Contents/Frameworks")).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.ends_with(" Framework.framework") && !name.starts_with("Electron")
        })
    })
}

fn open(urls: &[&str]) -> Result<()> {
    output(Command::new("/usr/bin/open").args(urls)).map(drop)
}

fn copy(text: &str) -> Result<()> {
    let mut child = Command::new("/usr/bin/pbcopy")
        .stdin(Stdio::piped())
        .spawn()
        .context("starting pbcopy")?;
    child
        .stdin
        .take()
        .context("pbcopy has no input")?
        .write_all(text.as_bytes())?;
    ensure!(child.wait()?.success(), "pbcopy failed");
    Ok(())
}

fn script(args: &[&str]) -> Result<String> {
    output(
        Command::new("/usr/bin/osascript")
            .args(["-l", "JavaScript", "-e", DESKTOP_SCRIPT])
            .args(args),
    )
}

/// Runs a command and returns its trimmed standard output, or its error text.
fn output(command: &mut Command) -> Result<String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let result = command
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("running {program}"))?;
    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        let stdout = String::from_utf8_lossy(&result.stdout);
        let message = if stderr.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        bail!("{program} failed: {}", message.trim());
    }
    Ok(String::from_utf8_lossy(&result.stdout).trim().to_owned())
}

/// Finds a helper on `PATH` or in the folders a menu bar app's `PATH` leaves out.
fn tool(name: &str) -> Option<PathBuf> {
    let home = env::var_os("HOME").map(PathBuf::from);
    let extra = [
        home.as_ref().map(|home| home.join(".local/bin")),
        Some(PathBuf::from("/opt/homebrew/bin")),
        Some(PathBuf::from("/usr/local/bin")),
    ];
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path)
        .chain(extra.into_iter().flatten())
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

fn windows(driver: &Path) -> Result<Vec<Window>> {
    let text = output(Command::new(driver).args(["call", "list_windows", "{}"]))?;
    let listing: Value = serde_json::from_str(&text).context("reading the window list")?;
    let windows = listing["windows"]
        .as_array()
        .context("the window list has no windows")?
        .iter()
        .filter_map(|window| {
            let bounds = &window["bounds"];
            let (width, height) = (bounds["width"].as_f64()?, bounds["height"].as_f64()?);
            // Skips menus, tooltips and the small helper windows apps keep around.
            if window["layer"].as_i64()? != 0 || width < 300.0 || height < 200.0 {
                return None;
            }
            Some(Window {
                app: window["app_name"].as_str()?.to_owned(),
                pid: window["pid"].as_i64()?,
                id: window["window_id"].as_i64()?,
                rect: Rect {
                    x: bounds["x"].as_f64()?,
                    y: bounds["y"].as_f64()?,
                    width,
                    height,
                },
                here: window["on_current_space"].as_bool().unwrap_or(false),
                front: window["z_index"].as_i64().unwrap_or(i64::MAX),
            })
        })
        .collect();
    Ok(windows)
}

/// Polls until a window matches, preferring the largest when several do.
fn wait_for(driver: &Path, matches: impl Fn(&Window) -> bool) -> Option<Window> {
    let deadline = Instant::now() + WINDOW_WAIT;
    loop {
        let found = windows(driver)
            .ok()?
            .into_iter()
            .filter(&matches)
            .max_by(|a, b| a.rect.area().total_cmp(&b.rect.area()));
        if found.is_some() || Instant::now() >= deadline {
            return found;
        }
        thread::sleep(POLL);
    }
}

/// Polls until windows match and no more arrive, then returns the one that opened last.
/// Books opens its library window first and the book after it.
fn newest(driver: &Path, matches: impl Fn(&Window) -> bool) -> Option<Window> {
    let deadline = Instant::now() + READER_WAIT;
    let mut seen: Vec<i64> = Vec::new();
    let mut steady = 0;
    loop {
        let mut found: Vec<Window> = windows(driver).ok()?.into_iter().filter(&matches).collect();
        found.sort_by_key(|window| window.id);
        let ids: Vec<i64> = found.iter().map(|window| window.id).collect();
        steady = if !ids.is_empty() && ids == seen {
            steady + 1
        } else {
            0
        };
        seen = ids;
        if steady >= STEADY_POLLS || Instant::now() >= deadline {
            return found.pop();
        }
        thread::sleep(POLL);
    }
}

fn front_window(driver: &Path, matches: impl Fn(&Window) -> bool) -> Option<Window> {
    windows(driver)
        .ok()?
        .into_iter()
        .filter(matches)
        .min_by_key(|window| window.front)
}

// ---- Text ------------------------------------------------------------------

fn to_text(plan: &Plan, args: &SetupArgs, steps: &[Step]) -> String {
    let mut lines = Vec::new();
    let when = if plan.is_today {
        format!("today, {}", plan.weekday)
    } else {
        format!("{} {} (no blocks before then)", plan.weekday, plan.day)
    };
    lines.push(if args.dry_run {
        format!("Would set up {when}")
    } else {
        format!("Set up {when}")
    });

    for subject in &plan.subjects {
        let unit = subject.unit.as_ref().map_or_else(
            || "all sections finished".to_owned(),
            |unit| format!("{} {}", unit.label, unit.title),
        );
        let mark = if subject.done {
            " (already logged)"
        } else {
            ""
        };
        lines.push(format!("\n{}: {unit}{mark}", subject.name));
        if Some(&subject.id) == plan.focus.as_ref() {
            lines.push(format!(
                "  tutor  {}",
                subject.thread.as_deref().unwrap_or(if args.no_thread {
                    "not opened"
                } else {
                    "no thread set"
                })
            ));
        }
        lines.push(match &subject.book_app {
            Some(file) => format!("  book   {file} (opens in its own app, where you left off)"),
            None => format!(
                "  book   {}",
                subject.book_url.as_deref().unwrap_or(if args.no_books {
                    "not opened"
                } else {
                    "no file set"
                })
            ),
        });
        for video in &subject.videos {
            lines.push(format!("  video  {} {}", video.title, video.url));
        }
    }

    if let Some(prompt) = &plan.prompt {
        lines.push(format!("\nOpening message: {prompt}"));
    }
    if args.dry_run {
        let arrange = if args.no_arrange {
            "windows stay where they open".to_owned()
        } else {
            let (tutor, pages) = match args.tutor {
                Side::Left => ("left", "right"),
                Side::Right => ("right", "left"),
            };
            format!("tutor on the {tutor} half, browser and books on the {pages} half")
        };
        let others = if args.keep_others {
            "other apps stay visible"
        } else {
            "other apps hidden"
        };
        lines.push(format!("Layout: {arrange}; {others}"));
    }
    for step in steps {
        let mark = if step.ok { "ok" } else { "FAILED" };
        lines.push(format!("{mark:<6} {:<8} {}", step.step, step.detail));
    }
    if !plan.missing.is_empty() {
        lines.push("\nNot set yet:".to_owned());
        lines.extend(plan.missing.iter().map(|note| format!("  {note}")));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_link_accepts_the_link_t3_code_shows() {
        let link = thread_link("t3-thread://v2/22fc-env/mcp:launch:abc").unwrap();
        assert_eq!(link, "t3code://threads/22fc-env/mcp%3Alaunch%3Aabc");
    }

    #[test]
    fn thread_link_does_not_encode_twice() {
        let link = thread_link("t3code://threads/env/mcp%3Alaunch%3Aabc/").unwrap();
        assert_eq!(link, "t3code://threads/env/mcp%3Alaunch%3Aabc");
    }

    #[test]
    fn thread_link_rejects_other_links() {
        assert!(thread_link("https://example.com/threads/a/b").is_err());
        assert!(thread_link("t3-thread://v2/only-environment").is_err());
    }

    #[test]
    fn book_location_keeps_web_links() {
        let link = "https://linear.axler.net/LADR4e.pdf";
        assert_eq!(book_location(link).unwrap(), Book::Tab(link.to_owned()));
    }

    #[test]
    fn book_location_sends_a_pdf_to_the_browser_and_other_files_to_their_app() {
        let folder = env::temp_dir().join(format!("maths-book-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let pdf = folder.join("A book (1).PDF");
        let epub = folder.join("A book.epub");
        std::fs::write(&pdf, b"").unwrap();
        std::fs::write(&epub, b"").unwrap();
        let Book::Tab(link) = book_location(pdf.to_str().unwrap()).unwrap() else {
            panic!("a PDF opens as a browser tab");
        };
        assert!(link.starts_with("file:///") && link.ends_with("A%20book%20%281%29.PDF"));
        assert_eq!(
            book_location(epub.to_str().unwrap()).unwrap(),
            Book::Reader(epub.to_str().unwrap().to_owned())
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn split_gives_a_wide_window_its_width_and_the_tutor_the_rest() {
        let screen = Rect {
            x: 0.0,
            y: 38.0,
            width: 1710.0,
            height: 1074.0,
        };
        let (tutor, pages) = split(screen, Side::Left, None);
        assert_eq!(
            (tutor.x, tutor.width, pages.x, pages.width),
            (0.0, 855.0, 855.0, 855.0)
        );
        let (tutor, pages) = split(screen, Side::Left, Some(1001.0));
        assert_eq!(
            (tutor.x, tutor.width, pages.x, pages.width),
            (0.0, 709.0, 709.0, 1001.0)
        );
        let (tutor, pages) = split(screen, Side::Right, Some(1001.0));
        assert_eq!(
            (tutor.x, tutor.width, pages.x, pages.width),
            (1001.0, 709.0, 0.0, 1001.0)
        );
        // A window that wants nearly the whole screen still leaves the tutor room.
        let (tutor, pages) = split(screen, Side::Left, Some(1600.0));
        assert_eq!((tutor.width, pages.width), (480.0, 1230.0));
    }

    #[test]
    fn book_location_rejects_a_missing_file() {
        assert!(book_location("/no/such/book (1).pdf").is_err());
        assert!(book_location("relative.pdf").is_err());
    }

    #[test]
    fn percent_encoding_round_trips_spaces_and_brackets() {
        let name = "Calculus (Michael Spivak) é.pdf";
        assert_eq!(percent_decode(&percent_encode(name)), name);
        assert!(!percent_encode(name).contains([' ', '(', ')']));
    }
}
