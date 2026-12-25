//! `maths setup`: open what a study day needs and place the windows.
//!
//! By default each window fills its own desktop: the tutor thread on Desktop 1, the browser
//! with the videos on Desktop 2 and the book on Desktop 3. macOS lets no app move another
//! app's window to a desktop, so setup switches to each desktop with its Mission Control
//! shortcut and opens the window there. The side-by-side layouts instead put the tutor on
//! one half of the desktop T3 Code is on and the browser and books on the other.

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
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{commands::Output, db, model::Day, plan};

/// How long to wait for a window to appear after asking an app to open it.
const WINDOW_WAIT: Duration = Duration::from_secs(6);
/// How long a desktop takes to come up after its shortcut.
const SWITCH_WAIT: Duration = Duration::from_secs(2);
/// How long Ardia takes to start and answer on its control socket.
const LAUNCH_WAIT: Duration = Duration::from_secs(15);
const ARDIA_BUNDLE: &str = "com.ardia.browser";
/// The store setting that remembers the browser windows the last set up opened.
const WINDOWS_KEY: &str = "setup.windows";
/// Desktop numbers in the desktops layout.
const TUTOR_DESKTOP: usize = 1;
const VIDEO_DESKTOP: usize = 2;
const BOOK_DESKTOP: usize = 3;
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

/// Reads the screen, the desktops, the default browser and a file's app, and hides apps;
/// none of it needs a permission.
const DESKTOP_SCRIPT: &str = r"
ObjC.import('AppKit');
ObjC.import('CoreGraphics');
// Key codes of the digit keys, which the desktop shortcuts use unless the user changed them.
var DIGITS = { 18: '1', 19: '2', 20: '3', 21: '4', 23: '5', 22: '6', 26: '7', 28: '8', 25: '9', 29: '0' };
function run(argv) {
  var ws = $.NSWorkspace.sharedWorkspace;
  if (argv[0] === 'spaces') {
    ObjC.bindFunction('CGSMainConnectionID', ['int', []]);
    ObjC.bindFunction('CGSCopyManagedDisplaySpaces', ['id', ['int']]);
    ObjC.bindFunction('CGSCopyActiveMenuBarDisplayIdentifier', ['id', ['int']]);
    var cid = $.CGSMainConnectionID();
    var main = ObjC.unwrap($.CGSCopyActiveMenuBarDisplayIdentifier(cid));
    var displays = ObjC.deepUnwrap($.CGSCopyManagedDisplaySpaces(cid)) || [];
    var display = displays.filter(function (d) { return d['Display Identifier'] === main; })[0] || displays[0];
    if (!display) return JSON.stringify({ desktops: [], current: null, keys: [] });
    // Type 0 is a desktop; a full-screen app has a space of its own type.
    var desktops = display.Spaces
      .filter(function (s) { return s.type === 0; })
      .map(function (s) { return s.ManagedSpaceID; });
    var hot = ObjC.deepUnwrap(
      $.NSUserDefaults.alloc.initWithSuiteName('com.apple.symbolichotkeys').objectForKey('AppleSymbolicHotKeys')) || {};
    // Switch to Desktop n is symbolic hot key 117 + n; off unless the user turned it on.
    var keys = desktops.map(function (_, i) {
      var entry = hot[String(118 + i)];
      if (!entry || !entry.enabled || !entry.value) return null;
      var p = entry.value.parameters;
      var key = p[0] !== 65535 ? String.fromCharCode(p[0]).toLowerCase() : DIGITS[p[1]];
      if (!key) return null;
      var mods = [];
      if (p[2] & 0x40000) mods.push('ctrl');
      if (p[2] & 0x80000) mods.push('option');
      if (p[2] & 0x20000) mods.push('shift');
      if (p[2] & 0x100000) mods.push('cmd');
      return mods.length ? mods.concat([key]) : null;
    });
    return JSON.stringify({ desktops: desktops, current: display['Current Space'].ManagedSpaceID, keys: keys });
  }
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

/// Where the windows go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// Each window fills its own desktop: the tutor on 1, the videos on 2 and the book on 3.
    Desktops,
    /// The tutor on the left half of one desktop, the browser and books on the right half.
    Left,
    /// The tutor on the right half, the browser and books on the left half.
    Right,
    /// Every window stays where it opens.
    None,
}

/// The half of the screen the tutor takes in a side-by-side layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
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
    /// Where the windows go.
    #[arg(long, value_enum, default_value_t = Layout::Desktops)]
    layout: Layout,
    /// Ardia profile the browser windows open in, by name or id. Defaults to the first profile.
    #[arg(long)]
    profile: Option<String>,
    /// Leave other apps visible.
    #[arg(long)]
    keep_others: bool,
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
    let mut plan = build(conn, args, today)?;
    let desktop = desktop(args.browser.as_deref());
    let browser = desktop
        .as_ref()
        .ok()
        .and_then(|desktop| desktop.browser.as_ref());
    let ardia = browser
        .filter(|browser| browser.bundle == ARDIA_BUNDLE)
        .and_then(|_| tool("ardia"));
    // Only a running Ardia answers; a dry run never starts it.
    let profiles = ardia
        .as_deref()
        .and_then(|ardia| ardia_profiles(ardia).ok())
        .unwrap_or_default();
    if let (false, Err(error)) = (
        profiles.is_empty(),
        pick_profile(&profiles, args.profile.as_deref()),
    ) {
        plan.missing.push(format!(
            "{error:#}. Choose one with `maths app set setup-profile <name>`"
        ));
    }
    let mut session = Session {
        plan: &plan,
        args,
        desktop: desktop.as_ref().ok(),
        driver: tool("cua-driver"),
        profiles,
        ardia,
        spaces: read_spaces().ok(),
        steps: Vec::new(),
        keep: Vec::new(),
        opened: remembered(conn),
    };
    if !args.dry_run {
        if let Err(error) = &desktop {
            session.steps.push(Step::failed("desktop", error));
        }
        session.perform();
        // Bookkeeping only: losing it costs the next set up a new window, nothing more.
        let _ = remember(conn, &session.opened);
    }
    let mut json = serde_json::to_value(&plan)?;
    json["dry_run"] = json!(args.dry_run);
    json["layout"] = json!(args.layout);
    json["desktops"] = json!(session.spaces.as_ref().map(|spaces| spaces.desktops.len()));
    json["browser"] = json!(browser.map(|browser| browser.name.as_str()));
    json["profile"] = json!(session.profile().map(|profile| profile.name.as_str()));
    json["profiles"] = json!(session
        .profiles
        .iter()
        .map(|profile| profile.name.as_str())
        .collect::<Vec<_>>());
    json["steps"] = serde_json::to_value(&session.steps)?;
    Ok(Output {
        text: to_text(&plan, args, &session),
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
    /// The spaces the window is on: one, unless it shows on every desktop.
    spaces: Vec<i64>,
    front: i64,
}

/// One run of set up: what it opens, with what, and what it has done so far.
struct Session<'a> {
    plan: &'a Plan,
    args: &'a SetupArgs,
    desktop: Option<&'a Desktop>,
    driver: Option<PathBuf>,
    /// The `ardia` command, when Ardia is the browser.
    ardia: Option<PathBuf>,
    profiles: Vec<Profile>,
    spaces: Option<Spaces>,
    steps: Vec<Step>,
    /// Process ids and app paths that hiding other apps leaves alone.
    keep: Vec<String>,
    /// The browser windows the desktops layout uses, for the next set up to use again.
    opened: Remembered,
}

impl Session<'_> {
    /// The Ardia profile the browser windows show.
    fn profile(&self) -> Option<&Profile> {
        pick_profile(&self.profiles, self.args.profile.as_deref()).ok()
    }

    fn focus(&self) -> Option<&SubjectPlan> {
        self.plan
            .subjects
            .iter()
            .find(|subject| Some(&subject.id) == self.plan.focus.as_ref())
    }

    fn browser(&self) -> Option<&Browser> {
        self.desktop.and_then(|desktop| desktop.browser.as_ref())
    }

    fn video_links(&self) -> Vec<&str> {
        self.plan
            .subjects
            .iter()
            .flat_map(|subject| subject.videos.iter().map(|video| video.url.as_str()))
            .collect()
    }

    /// The books the browser shows, the focus subject's first so its tab is in front.
    fn book_links(&self) -> Vec<&str> {
        let focus = self.focus();
        focus
            .into_iter()
            .chain(
                self.plan
                    .subjects
                    .iter()
                    .filter(|subject| Some(&subject.id) != self.plan.focus.as_ref()),
            )
            .filter_map(|subject| subject.book_url.as_deref())
            .collect()
    }

    /// Books that open in their own app, the focus subject's last so it ends up in front.
    fn reader_files(&self) -> Vec<&str> {
        self.plan
            .subjects
            .iter()
            .filter(|subject| Some(&subject.id) != self.plan.focus.as_ref())
            .chain(self.focus())
            .filter_map(|subject| subject.book_app.as_deref())
            .collect()
    }

    fn perform(&mut self) {
        match self.args.layout {
            Layout::Desktops => self.on_desktops(),
            Layout::Left => self.side_by_side(Some(Side::Left)),
            Layout::Right => self.side_by_side(Some(Side::Right)),
            Layout::None => self.side_by_side(None),
        }
        if !self.args.keep_others && !self.keep.is_empty() {
            let mut script_args = vec!["hide"];
            script_args.extend(self.keep.iter().map(String::as_str));
            self.steps.push(match script(&script_args) {
                Ok(count) => Step::ok("hide", format!("hid {count} other apps")),
                Err(error) => Step::failed("hide", &error),
            });
        }
        if let (true, Some(prompt)) = (self.args.copy_prompt, &self.plan.prompt) {
            self.steps.push(match copy(prompt) {
                Ok(()) => Step::ok(
                    "prompt",
                    "copied the opening message; paste it in the thread",
                ),
                Err(error) => Step::failed("prompt", &error),
            });
        }
    }

    /// Each window fills a desktop of its own: the tutor on 1, the videos on 2, the book on 3.
    fn on_desktops(&mut self) {
        let (Some(driver), Some(spaces), Some(desktop)) =
            (self.driver.clone(), self.spaces.clone(), self.desktop)
        else {
            let why = if self.driver.is_none() {
                "cua-driver is not installed"
            } else if self.spaces.is_none() {
                "could not read the desktops"
            } else {
                "could not read the screen size"
            };
            self.steps.push(Step {
                step: "desktops",
                ok: false,
                detail: format!("{why}, so the windows open where they are"),
            });
            return self.side_by_side(None);
        };
        if spaces.desktops.is_empty() {
            self.steps.push(Step {
                step: "desktops",
                ok: false,
                detail: "found no desktops, so the windows open where they are".to_owned(),
            });
            return self.side_by_side(None);
        }
        let screen = desktop.screen;
        // With fewer desktops than windows, the later windows share the last desktop.
        let count = spaces.desktops.len();
        let on = |wanted: usize| wanted.min(count);
        let mut first = None;

        let link = self.focus().and_then(|subject| subject.thread.clone());
        if let Some(link) = link {
            first = Some(TUTOR_DESKTOP);
            let step = match go_to(&driver, &spaces, TUTOR_DESKTOP).and_then(|()| open(&[&link])) {
                Err(error) => Step::failed("tutor", &error),
                Ok(()) => match wait_for(&driver, |window| {
                    window.app.starts_with(T3_APP_PREFIX) && window.here
                }) {
                    None => Step {
                        step: "tutor",
                        ok: false,
                        detail: "T3 Code opened the thread but showed no window here".to_owned(),
                    },
                    Some(window) => {
                        self.keep.push(window.pid.to_string());
                        let filled = place(&driver, &window, screen);
                        match desktop_of(&spaces, &window) {
                            Some(TUTOR_DESKTOP) => match filled {
                                Ok(_) => Step::ok("tutor", "T3 Code fills Desktop 1"),
                                Err(error) => Step::failed("tutor", &error),
                            },
                            at => Step {
                                step: "tutor",
                                ok: false,
                                detail: format!(
                                    "T3 Code's window is on {}, and set up cannot move another app's window: \
                                     drag it to Desktop 1 in Mission Control once",
                                    desktop_name(at)
                                ),
                            },
                        }
                    }
                },
            };
            self.steps.push(step);
        }

        let videos: Vec<String> = self.video_links().into_iter().map(str::to_owned).collect();
        if !videos.is_empty() {
            let number = on(VIDEO_DESKTOP);
            first.get_or_insert(number);
            let last = self.opened.videos.take();
            self.opened.videos = self.pages_on(&driver, &spaces, number, "videos", &videos, last);
        }
        let books: Vec<String> = self.book_links().into_iter().map(str::to_owned).collect();
        if !books.is_empty() {
            let number = on(BOOK_DESKTOP);
            first.get_or_insert(number);
            let last = self.opened.books.take();
            self.opened.books = self.pages_on(&driver, &spaces, number, "book", &books, last);
        }
        let files: Vec<String> = self.reader_files().into_iter().map(str::to_owned).collect();
        if !files.is_empty() {
            let number = on(BOOK_DESKTOP);
            first.get_or_insert(number);
            self.readers_on(&driver, &spaces, number, &files, screen);
        }
        if count < BOOK_DESKTOP && first.is_some() {
            self.steps.push(Step {
                step: "desktops",
                ok: false,
                detail: format!(
                    "there {} only {count} desktop{}, so the book shares Desktop {count}; \
                     add desktops in Mission Control",
                    if count == 1 { "is" } else { "are" },
                    if count == 1 { "" } else { "s" },
                ),
            });
        }
        // Back to where the session starts: the tutor, or else the first window opened.
        if let Some(number) = first {
            if let Err(error) = go_to(&driver, &spaces, number) {
                self.steps.push(Step::failed("desktops", &error));
            }
        }
    }

    /// Shows the links in a browser window that fills desktop `number`: the window the last
    /// set up used there while it is still open, else a new one. Returns the window used.
    fn pages_on(
        &mut self,
        driver: &Path,
        spaces: &Spaces,
        number: usize,
        what: &'static str,
        links: &[String],
        last: Option<Opened>,
    ) -> Option<Opened> {
        let links: Vec<&str> = links.iter().map(String::as_str).collect();
        let s = if links.len() == 1 { "" } else { "s" };
        let screen = self.desktop.map(|desktop| desktop.screen)?;
        if let Err(error) = go_to(driver, spaces, number) {
            self.steps.push(Step::failed(what, &error));
            return None;
        }
        let target = spaces.desktops[number - 1];
        let browser_name = self.browser().map(|browser| browser.name.clone());

        if let (Some(last), Some(ardia)) = (last, self.ardia.clone()) {
            let window = windows(driver).ok().and_then(|windows| {
                windows
                    .into_iter()
                    .find(|window| window.id == last.window && window.spaces.contains(&target))
            });
            let profile = self.profile().cloned();
            if let (Some(window), Some(profile)) = (window, profile) {
                if ardia_tabs(&ardia, &last.ardia, &profile, &links).is_ok() {
                    self.keep.push(window.pid.to_string());
                    // Forward on this desktop, so macOS stays here.
                    let _ = output(Command::new(driver).args([
                        "call",
                        "bring_to_front",
                        &json!({ "pid": window.pid, "window_id": window.id }).to_string(),
                    ]));
                    self.steps.push(match place(driver, &window, screen) {
                        Ok(_) => Step::ok(
                            what,
                            format!(
                                "{} tab{s} in the Ardia window on Desktop {number}, {} profile",
                                links.len(),
                                profile.name
                            ),
                        ),
                        Err(error) => Step::failed(what, &error),
                    });
                    return Some(last);
                }
            }
        }

        let before: HashSet<i64> = windows(driver)
            .unwrap_or_default()
            .into_iter()
            .filter(|window| Some(&window.app) == browser_name.as_ref())
            .map(|window| window.id)
            .collect();
        if let Some(name) = &browser_name {
            if let Err(error) = come_forward_here(driver, spaces, number, name) {
                self.steps.push(Step::failed(what, &error));
                return None;
            }
        }
        let (how, ardia_id) = match self.open_window(&links) {
            Ok(opened) => opened,
            Err(error) => {
                self.steps.push(Step::failed(what, &error));
                return None;
            }
        };
        let Some(name) = browser_name else {
            self.steps
                .push(Step::ok(what, format!("{} tab{s}, {how}", links.len())));
            return None;
        };
        let Some(window) = wait_for(driver, |window| {
            window.app == name && window.here && !before.contains(&window.id)
        }) else {
            self.steps.push(Step {
                step: what,
                ok: false,
                detail: format!(
                    "{name} opened the tab{s} but no new window showed on Desktop {number}"
                ),
            });
            return None;
        };
        self.keep.push(window.pid.to_string());
        let filled = place(driver, &window, screen);
        self.steps
            .push(match (desktop_of(spaces, &window), filled) {
                (Some(at), Ok(_)) if at == number => Step::ok(
                    what,
                    format!("{} tab{s} {how}, filling Desktop {number}", links.len()),
                ),
                (at, Ok(_)) => Step {
                    step: what,
                    ok: false,
                    detail: format!(
                        "{name} opened its window on {} instead of Desktop {number}",
                        desktop_name(at)
                    ),
                },
                (_, Err(error)) => Step::failed(what, &error),
            });
        ardia_id.map(|ardia| Opened {
            ardia,
            window: window.id,
        })
    }

    /// Opens books in their own apps on desktop `number`, each window filling it.
    fn readers_on(
        &mut self,
        driver: &Path,
        spaces: &Spaces,
        number: usize,
        files: &[String],
        screen: Rect,
    ) {
        if let Err(error) = go_to(driver, spaces, number) {
            self.steps.push(Step::failed("book", &error));
            return;
        }
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        for file in &files {
            if let Ok(app) = script(&["reader", file]) {
                let name = app_name(&app);
                if let Err(error) = come_forward_here(driver, spaces, number, &name) {
                    self.steps.push(Step::failed("book", &error));
                    return;
                }
            }
        }
        let readers = open_readers(&files, Some(driver), &mut self.steps);
        for reader in &readers {
            self.keep.push(reader.app.clone());
            for window in &reader.windows {
                let step = match (desktop_of(spaces, window), place(driver, window, screen)) {
                    (Some(at), Ok(_)) if at == number => continue,
                    (at, Ok(_)) => Step {
                        step: "book",
                        ok: false,
                        detail: format!(
                            "{} showed the book on {} instead of Desktop {number}",
                            reader.name,
                            desktop_name(at)
                        ),
                    },
                    (_, Err(error)) => Step::failed("book", &error.context("filling the screen")),
                };
                self.steps.push(step);
            }
        }
    }

    /// Opens the links in a new browser window; Ardia's shows the chosen profile. Returns
    /// how they opened and, for Ardia, its id for the window.
    fn open_window(&mut self, links: &[&str]) -> Result<(String, Option<String>)> {
        let browser = self.browser();
        if let (Some(browser), Some(ardia)) = (browser, self.ardia.clone()) {
            ardia_ready(&ardia, &browser.path)?;
            if self.profiles.is_empty() {
                self.profiles = ardia_profiles(&ardia)?;
            }
            let profile = pick_profile(&self.profiles, self.args.profile.as_deref())?.clone();
            let id = ardia_window(&ardia, &profile, links)?;
            return Ok((
                format!("in a new Ardia window, {} profile", profile.name),
                Some(id),
            ));
        }
        open_in_browser(browser, links).map(|how| (how.to_owned(), None))
    }

    /// The tutor on one half of the desktop T3 Code is on, the browser and books on the
    /// other; with no side, every window stays where it opens.
    fn side_by_side(&mut self, side: Option<Side>) {
        let driver = self.driver.clone();
        let focus_thread = self.focus().and_then(|subject| subject.thread.clone());
        let urls: Vec<String> = self
            .book_links()
            .into_iter()
            .chain(self.video_links())
            .map(str::to_owned)
            .collect();
        let urls: Vec<&str> = urls.iter().map(String::as_str).collect();

        // The tutor first: activating T3 Code moves to the desktop its window is on.
        let mut tutor = None;
        if let Some(link) = focus_thread {
            match open(&[&link]) {
                Ok(()) => {
                    self.steps
                        .push(Step::ok("tutor", "opened the thread in T3 Code"));
                    if let Some(driver) = &driver {
                        tutor = wait_for(driver, |window| {
                            window.app.starts_with(T3_APP_PREFIX) && window.here
                        });
                    }
                }
                Err(error) => self.steps.push(Step::failed("tutor", &error)),
            }
        }

        // The focus subject's book opens last, so it ends up in front.
        let files: Vec<String> = self.reader_files().into_iter().map(str::to_owned).collect();
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let reader_last = self
            .focus()
            .is_some_and(|subject| subject.book_app.is_some());
        let mut readers = Vec::new();
        if !reader_last {
            readers = open_readers(&files, driver.as_deref(), &mut self.steps);
        }

        let mut pages = None;
        if !urls.is_empty() {
            let browser_name = self.browser().map(|browser| browser.name.clone());
            let before: HashSet<i64> = match (&driver, &browser_name) {
                (Some(driver), Some(name)) => windows(driver)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|window| &window.app == name)
                    .map(|window| window.id)
                    .collect(),
                _ => HashSet::new(),
            };
            match self.open_window(&urls) {
                Ok((how, _)) => {
                    self.steps
                        .push(Step::ok("browser", format!("{} tabs, {how}", urls.len())));
                    if let (Some(driver), Some(name)) = (&driver, &browser_name) {
                        pages = wait_for(driver, |window| {
                            &window.app == name && window.here && !before.contains(&window.id)
                        })
                        .or_else(|| {
                            front_window(driver, |window| &window.app == name && window.here)
                        });
                    }
                }
                Err(error) => self.steps.push(Step::failed("browser", &error)),
            }
        }

        if reader_last {
            readers = open_readers(&files, driver.as_deref(), &mut self.steps);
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

        if let Some(side) = side {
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
            self.steps.push(match (&driver, self.desktop) {
                (Some(driver), Some(desktop)) => {
                    match arrange(
                        driver,
                        desktop.screen,
                        side,
                        tutor.as_ref(),
                        &beside,
                        &behind,
                    ) {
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

        let keep: Vec<String> = tutor
            .iter()
            .chain(beside.iter().map(|(window, _)| *window))
            .map(|window| window.pid.to_string())
            .chain(readers.iter().map(|reader| reader.app.clone()))
            .collect();
        self.keep.extend(keep);
    }
}

/// The app's name as the window list gives it, from its path.
fn app_name(app: &str) -> String {
    Path::new(app)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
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
        let name = app_name(&app);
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
        let _ = write!(
            detail,
            "; {moved} more window{s} of the book's app behind it"
        );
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
    place(
        driver,
        window,
        Rect {
            x,
            width: now.width,
            ..rect
        },
    )
    .is_ok()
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
                spaces: window["space_ids"]
                    .as_array()
                    .map(|ids| ids.iter().filter_map(Value::as_i64).collect())
                    .unwrap_or_default(),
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

// ---- Desktops --------------------------------------------------------------

/// The desktops of the display with the menu bar.
#[derive(Debug, Clone, Deserialize)]
struct Spaces {
    /// Space ids in Mission Control order: Desktop 1 first.
    desktops: Vec<i64>,
    current: Option<i64>,
    /// The shortcut that shows each desktop, as cua-driver names keys; none when it is off.
    keys: Vec<Option<Vec<String>>>,
}

fn read_spaces() -> Result<Spaces> {
    serde_json::from_str(&script(&["spaces"])?).context("reading the desktops")
}

/// Shows desktop `number`, counted from 1, with its Mission Control shortcut.
fn go_to(driver: &Path, spaces: &Spaces, number: usize) -> Result<()> {
    let target = *spaces
        .desktops
        .get(number.wrapping_sub(1))
        .with_context(|| format!("there is no Desktop {number}"))?;
    if read_spaces()?.current == Some(target) {
        return Ok(());
    }
    let keys = spaces
        .keys
        .get(number - 1)
        .cloned()
        .flatten()
        .with_context(|| {
            format!(
                "the shortcut for Desktop {number} is off: turn on Switch to Desktop {number} in \
                 System Settings, Keyboard, Keyboard Shortcuts, Mission Control"
            )
        })?;
    let request = json!({ "keys": keys, "scope": "desktop" }).to_string();
    output(Command::new(driver).args(["call", "hotkey", &request]))?;
    let deadline = Instant::now() + SWITCH_WAIT;
    loop {
        thread::sleep(POLL);
        if read_spaces()?.current == Some(target) {
            // The slide to the desktop is still running; let it finish before opening anything.
            thread::sleep(SETTLE);
            return Ok(());
        }
        ensure!(
            Instant::now() < deadline,
            "Desktop {number} did not come up after {}",
            keys.join("+")
        );
    }
}

/// The desktop a window is on, counted from 1; none for a window on every desktop or in a
/// full-screen space.
fn desktop_of(spaces: &Spaces, window: &Window) -> Option<usize> {
    match window.spaces.as_slice() {
        [space] => spaces
            .desktops
            .iter()
            .position(|desktop| desktop == space)
            .map(|index| index + 1),
        _ => None,
    }
}

fn desktop_name(number: Option<usize>) -> String {
    number.map_or_else(
        || "another space".to_owned(),
        |number| format!("Desktop {number}"),
    )
}

/// An app with no window on this desktop takes macOS to a desktop where it has one as it
/// comes forward, and opens its new window there. Bringing it forward first and then coming
/// back here keeps the new window on this desktop.
fn come_forward_here(driver: &Path, spaces: &Spaces, number: usize, app: &str) -> Result<()> {
    let windows = windows(driver)?;
    let mine: Vec<&Window> = windows.iter().filter(|window| window.app == app).collect();
    if mine.is_empty() || mine.iter().any(|window| window.here) {
        return Ok(());
    }
    let request = json!({ "pid": mine[0].pid }).to_string();
    output(Command::new(driver).args(["call", "bring_to_front", &request]))?;
    thread::sleep(SETTLE);
    go_to(driver, spaces, number)
}

// ---- Ardia -----------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
struct Profile {
    id: String,
    name: String,
}

/// Browser windows the desktops layout opened: Ardia's id for each and the window server's.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Remembered {
    videos: Option<Opened>,
    books: Option<Opened>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Opened {
    ardia: String,
    window: i64,
}

fn remembered(conn: &Connection) -> Remembered {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        [WINDOWS_KEY],
        |row| row.get::<_, String>(0),
    )
    .ok()
    .and_then(|text| serde_json::from_str(&text).ok())
    .unwrap_or_default()
}

fn remember(conn: &Connection, windows: &Remembered) -> Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![WINDOWS_KEY, serde_json::to_string(windows)?],
    )?;
    Ok(())
}

fn ardia_call(ardia: &Path, method: &str, params: &Value) -> Result<Value> {
    let text = output(Command::new(ardia).args([
        "call",
        method,
        "--json",
        "--params",
        &params.to_string(),
    ]))?;
    serde_json::from_str(&text).with_context(|| format!("reading Ardia's answer to {method}"))
}

/// Ardia's profiles in sidebar order.
fn ardia_profiles(ardia: &Path) -> Result<Vec<Profile>> {
    serde_json::from_value(ardia_call(ardia, "profiles.list", &json!({}))?)
        .context("reading Ardia's profiles")
}

/// The profile named by name or id, or the first one for none or `first`.
fn pick_profile<'a>(profiles: &'a [Profile], wanted: Option<&str>) -> Result<&'a Profile> {
    let wanted = wanted
        .map(str::trim)
        .filter(|wanted| !wanted.is_empty() && !wanted.eq_ignore_ascii_case("first"));
    match wanted {
        None => profiles.first().context("Ardia has no profiles"),
        Some(wanted) => profiles
            .iter()
            .find(|profile| profile.id == wanted || profile.name.eq_ignore_ascii_case(wanted))
            .with_context(|| {
                let names: Vec<&str> = profiles
                    .iter()
                    .map(|profile| profile.name.as_str())
                    .collect();
                format!(
                    "Ardia has no profile named {wanted}; its profiles are {}",
                    names.join(", ")
                )
            }),
    }
}

/// Starts Ardia in the background when it is not running, and waits until it answers.
fn ardia_ready(ardia: &Path, app: &Path) -> Result<()> {
    if ardia_call(ardia, "status", &json!({})).is_ok() {
        return Ok(());
    }
    output(Command::new("/usr/bin/open").arg("-g").arg(app))?;
    let deadline = Instant::now() + LAUNCH_WAIT;
    loop {
        thread::sleep(POLL);
        if ardia_call(ardia, "status", &json!({})).is_ok() {
            return Ok(());
        }
        ensure!(Instant::now() < deadline, "Ardia did not start");
    }
}

/// Opens the links in a new Ardia window that shows `profile`, the first link in front,
/// and returns Ardia's id for the window.
fn ardia_window(ardia: &Path, profile: &Profile, links: &[&str]) -> Result<String> {
    let (first, rest) = links.split_first().context("there is nothing to open")?;
    let window = ardia_call(
        ardia,
        "windows.create",
        &json!({ "profile": profile.id, "url": first }),
    )?;
    let id = window["id"]
        .as_str()
        .context("Ardia's new window has no id")?
        .to_owned();
    if !rest.is_empty() {
        // The rest open behind the first, as tabs of the same profile.
        output(
            Command::new(ardia)
                .args(["tabs", "open", "--json", "--window", &id])
                .args(["--profile", &profile.id])
                .args(rest),
        )?;
    }
    Ok(id)
}

/// Opens the links in an open Ardia window as tabs of `profile`, the first one in front.
/// A single link the window already has open in that profile comes forward instead, so
/// setting up twice does not open the page twice.
fn ardia_tabs(ardia: &Path, window: &str, profile: &Profile, links: &[&str]) -> Result<()> {
    if let [link] = links {
        let tabs: Vec<ArdiaTab> = serde_json::from_str(&output(
            Command::new(ardia).args(["tabs", "--flat", "--json"]),
        )?)
        .context("reading Ardia's tabs")?;
        if let Some(tab) = open_tab(&tabs, window, profile, link) {
            ardia_call(
                ardia,
                "windows.switchProfile",
                &json!({ "window": window, "profile": profile.id }),
            )?;
            ardia_call(ardia, "activate_tab", &json!({ "tab": tab }))?;
            return Ok(());
        }
    }
    output(
        Command::new(ardia)
            .args(["tabs", "open", "--json", "--window", window])
            .args(["--profile", &profile.id, "--activate"])
            .args(links),
    )
    .map(drop)
}

/// One tab as `ardia tabs --flat` lists it; each window has its own id for a tab.
#[derive(Debug, Deserialize)]
struct ArdiaTab {
    id: String,
    url: String,
    #[serde(default)]
    window: Option<String>,
    #[serde(default)]
    profile: Option<String>,
}

/// The window's newest tab of `profile` showing exactly `link`.
fn open_tab<'a>(
    tabs: &'a [ArdiaTab],
    window: &str,
    profile: &Profile,
    link: &str,
) -> Option<&'a str> {
    tabs.iter()
        .rev()
        .find(|tab| {
            tab.window.as_deref() == Some(window)
                && tab.profile.as_deref() == Some(profile.id.as_str())
                && tab.url == link
        })
        .map(|tab| tab.id.as_str())
}

// ---- Text ------------------------------------------------------------------

fn to_text(plan: &Plan, args: &SetupArgs, session: &Session) -> String {
    let mut lines = Vec::new();
    let when = if plan.is_today {
        format!("today, {}", plan.weekday)
    } else {
        let why = if args.day.is_none() {
            " (no blocks before then)"
        } else {
            ""
        };
        format!("{} {}{why}", plan.weekday, plan.day)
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
        let arrange = match (args.layout, session.spaces.as_ref()) {
            (Layout::Desktops, Some(spaces)) if spaces.desktops.len() < BOOK_DESKTOP => format!(
                "tutor, videos and book each fill a desktop from Desktop 1, but there are only {} \
                 so the last ones share one",
                spaces.desktops.len()
            ),
            (Layout::Desktops, _) => {
                "tutor on Desktop 1, videos on Desktop 2, book on Desktop 3, each filling the screen"
                    .to_owned()
            }
            (Layout::Left, _) => "tutor on the left half, browser and books on the right half".to_owned(),
            (Layout::Right, _) => "tutor on the right half, browser and books on the left half".to_owned(),
            (Layout::None, _) => "windows stay where they open".to_owned(),
        };
        let others = if args.keep_others {
            "other apps stay visible"
        } else {
            "other apps hidden"
        };
        lines.push(format!("Layout: {arrange}; {others}"));
        if let Some(profile) = session.profile() {
            lines.push(format!("Browser: Ardia, {} profile", profile.name));
        }
    }
    for step in &session.steps {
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

    fn profiles() -> Vec<Profile> {
        [("default", "Study"), ("p-2", "Main"), ("p-3", "YT")]
            .into_iter()
            .map(|(id, name)| Profile {
                id: id.to_owned(),
                name: name.to_owned(),
            })
            .collect()
    }

    #[test]
    fn the_first_profile_is_the_default_choice() {
        let profiles = profiles();
        assert_eq!(pick_profile(&profiles, None).unwrap().name, "Study");
        assert_eq!(
            pick_profile(&profiles, Some("first")).unwrap().name,
            "Study"
        );
        assert_eq!(pick_profile(&profiles, Some(" ")).unwrap().name, "Study");
        assert_eq!(pick_profile(&profiles, Some("yt")).unwrap().name, "YT");
        assert_eq!(pick_profile(&profiles, Some("p-2")).unwrap().name, "Main");
        assert_eq!(
            pick_profile(&profiles, Some("study")).unwrap().id,
            "default"
        );
        let error = pick_profile(&profiles, Some("Reading"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("Study, Main, YT"), "{error}");
        assert!(pick_profile(&[], None).is_err());
    }

    #[test]
    fn a_page_already_open_in_the_window_and_profile_is_reused() {
        let tab = |id: &str, window: &str, profile: &str, url: &str| ArdiaTab {
            id: id.to_owned(),
            url: url.to_owned(),
            window: Some(window.to_owned()),
            profile: Some(profile.to_owned()),
        };
        let pdf = "file:///b.pdf#page=22";
        let tabs = vec![
            tab("old", "w-1", "default", pdf),
            tab("yt", "w-1", "p-3", pdf),
            tab("other", "w-2", "default", pdf),
            tab("new", "w-1", "default", pdf),
            tab("page", "w-1", "default", "file:///b.pdf#page=16"),
        ];
        let study = &profiles()[0];
        assert_eq!(open_tab(&tabs, "w-1", study, pdf), Some("new"));
        assert_eq!(open_tab(&tabs, "w-1", &profiles()[2], pdf), Some("yt"));
        assert_eq!(open_tab(&tabs, "w-3", study, pdf), None);
        assert_eq!(open_tab(&tabs, "w-1", study, "file:///b.pdf#page=30"), None);
    }

    #[test]
    fn a_window_is_on_the_desktop_its_one_space_is() {
        let spaces = Spaces {
            desktops: vec![8, 6, 4],
            current: Some(8),
            keys: vec![None, None, None],
        };
        let window = |ids: Vec<i64>| Window {
            app: "Ardia".to_owned(),
            pid: 1,
            id: 1,
            rect: Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            here: false,
            spaces: ids,
            front: 0,
        };
        assert_eq!(desktop_of(&spaces, &window(vec![4])), Some(3));
        // A full-screen space and a window on every desktop are on none of them.
        assert_eq!(desktop_of(&spaces, &window(vec![353])), None);
        assert_eq!(desktop_of(&spaces, &window(vec![8, 6, 4])), None);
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
