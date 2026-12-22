//! The menu bar app's own settings and the page it shows.
//!
//! The app keeps these in macOS user defaults, not in the store. This module writes
//! them with `/usr/bin/defaults`; the app re-reads them when `progress.md` is rewritten,
//! which happens after every command that changes something.

use std::{
    env,
    fmt::Write as _,
    io::Write as _,
    process::{Command, Stdio},
};

use anyhow::{bail, ensure, Context, Result};
use chrono::NaiveDate;
use clap::Subcommand;
use rusqlite::Connection;
use serde_json::{json, Map, Value};

use crate::{commands::Output, db};

/// The defaults domain of the installed app; a test build uses another.
const DOMAIN: &str = "local.maths.bar";
/// The key the app reads a page request from, then deletes.
const REQUEST: &str = "request";
/// The key the app leaves the state of its notifications under. Read only.
const REMINDERS: &str = "remindersStatus";

#[derive(Debug, Subcommand)]
pub enum AppCommand {
    /// Show the app's settings.
    Show,
    /// Change a setting. The running app follows at once.
    Set {
        /// A setting from `maths app show`, e.g. `layout`.
        key: String,
        value: String,
    },
    /// Put a setting back to its default.
    Reset { key: String },
    /// Show a page in the app: home, calendar, tests, courses, resources or a subject id.
    Open {
        page: String,
        /// Day to select on the home page, YYYY-MM-DD.
        #[arg(long)]
        day: Option<NaiveDate>,
    },
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    Choice(&'static [&'static str]),
    Flag,
    Number {
        min: i64,
        max: i64,
    },
    /// A time of day, stored as minutes after midnight.
    Clock {
        max: i64,
    },
    /// Any text, such as a name.
    Text,
}

struct Setting {
    /// The name on the command line.
    key: &'static str,
    /// The name in the app's user defaults.
    stored: &'static str,
    kind: Kind,
    default: &'static str,
    about: &'static str,
}

const LAYOUTS: &[&str] = &[
    "timeline",
    "planner",
    "feed",
    "gallery",
    "nowNext",
    "weekBoard",
    "dayList",
    "focus",
    "month",
    "dashboard",
];

/// Mirrors `Preferences.swift`: the same keys, ranges and defaults.
const SETTINGS: &[Setting] = &[
    Setting {
        key: "layout",
        stored: "layout",
        kind: Kind::Choice(LAYOUTS),
        default: "planner",
        about: "home screen layout",
    },
    Setting {
        key: "resources-view",
        stored: "resourceView",
        kind: Kind::Choice(&["courses", "checklist", "compare", "shelf", "departments"]),
        default: "courses",
        about: "how the Resources page lays out the books",
    },
    Setting {
        key: "text-size",
        stored: "textSize",
        kind: Kind::Choice(&["small", "medium", "large"]),
        default: "medium",
        about: "text size",
    },
    Setting {
        key: "theme",
        stored: "theme",
        kind: Kind::Choice(&["glass", "ink"]),
        default: "glass",
        about: "look: glass, or ink (flat black, taupe accent, DM Sans)",
    },
    Setting {
        key: "block-minutes",
        stored: "blockMinutes",
        kind: Kind::Number { min: 30, max: 180 },
        default: "75",
        about: "minutes logged by Mark complete",
    },
    Setting {
        key: "day-start",
        stored: "dayStart",
        kind: Kind::Clock { max: 23 * 60 },
        default: "9:00",
        about: "when the first block starts",
    },
    Setting {
        key: "remind-tests",
        stored: "remindTests",
        kind: Kind::Flag,
        default: "on",
        about: "reminder cards for tests",
    },
    Setting {
        key: "remind-homework",
        stored: "remindHomework",
        kind: Kind::Flag,
        default: "on",
        about: "reminder cards for homework",
    },
    Setting {
        key: "remind-ahead",
        stored: "remindAhead",
        kind: Kind::Number { min: 0, max: 14 },
        default: "3",
        about: "days before a deadline that it becomes a reminder",
    },
    Setting {
        key: "swipe-layouts",
        stored: "swipeLayouts",
        kind: Kind::Flag,
        default: "on",
        about: "two-finger swipe changes the layout",
    },
    Setting {
        key: "notify",
        stored: "notify",
        kind: Kind::Flag,
        default: "off",
        about: "macOS notifications",
    },
    Setting {
        key: "notify-study",
        stored: "notifyStudy",
        kind: Kind::Flag,
        default: "on",
        about: "a notification on study days",
    },
    Setting {
        key: "notify-time",
        stored: "notifyTime",
        kind: Kind::Clock { max: 23 * 60 + 45 },
        default: "8:30",
        about: "when notifications arrive",
    },
    Setting {
        key: "setup-thread",
        stored: "setupThread",
        kind: Kind::Flag,
        default: "on",
        about: "Set up today opens the tutor thread",
    },
    Setting {
        key: "setup-books",
        stored: "setupBooks",
        kind: Kind::Flag,
        default: "on",
        about: "Set up today opens the books",
    },
    Setting {
        key: "setup-videos",
        stored: "setupVideos",
        kind: Kind::Number { min: 0, max: 3 },
        default: "1",
        about: "videos Set up today opens for each subject",
    },
    Setting {
        key: "setup-prompt",
        stored: "setupPrompt",
        kind: Kind::Flag,
        default: "on",
        about: "Set up today copies an opening message",
    },
    Setting {
        key: "setup-layout",
        stored: "setupLayout",
        kind: Kind::Choice(&["desktops", "left", "right", "none"]),
        default: "desktops",
        about: "tutor, videos and book on desktops 1, 2 and 3; the tutor on the left or right half; or none",
    },
    Setting {
        key: "setup-profile",
        stored: "setupProfile",
        kind: Kind::Text,
        default: "first",
        about: "Ardia profile the videos and book open in: a name, or first",
    },
    Setting {
        key: "setup-hide",
        stored: "setupHide",
        kind: Kind::Flag,
        default: "on",
        about: "Set up today hides other apps",
    },
];

/// What `defaults write` is given.
#[derive(Debug, PartialEq, Eq)]
enum Stored {
    Text(String),
    Flag(bool),
    Number(i64),
}

/// Letters and digits only, lower case: `now-next`, `nowNext` and `NowNext` are one name.
fn plain(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|letter| letter.to_ascii_lowercase())
        .collect()
}

fn setting(key: &str) -> Result<&'static Setting> {
    SETTINGS
        .iter()
        .find(|setting| plain(setting.key) == plain(key))
        .with_context(|| {
            let keys: Vec<&str> = SETTINGS.iter().map(|setting| setting.key).collect();
            format!("no setting '{key}'; settings: {}", keys.join(", "))
        })
}

fn clock(minutes: i64) -> String {
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

impl Kind {
    fn parse(self, value: &str) -> Result<Stored> {
        match self {
            Kind::Choice(choices) => choices
                .iter()
                .find(|choice| plain(choice) == plain(value))
                .map(|choice| Stored::Text((*choice).to_owned()))
                .with_context(|| format!("'{value}' is not one of: {}", choices.join(", "))),
            Kind::Flag => match plain(value).as_str() {
                "on" | "true" | "yes" | "1" => Ok(Stored::Flag(true)),
                "off" | "false" | "no" | "0" => Ok(Stored::Flag(false)),
                _ => bail!("'{value}' is not on or off"),
            },
            Kind::Number { min, max } => {
                let number: i64 = value
                    .parse()
                    .with_context(|| format!("'{value}' is not a whole number"))?;
                ensure!(
                    (min..=max).contains(&number),
                    "{number} is outside {min} to {max}"
                );
                Ok(Stored::Number(number))
            }
            Kind::Clock { max } => {
                let (hours, minutes) = value
                    .split_once(':')
                    .with_context(|| format!("'{value}' is not a time like 8:30"))?;
                let (hours, minutes): (i64, i64) = (
                    hours.parse().context("the hour is not a number")?,
                    minutes.parse().context("the minutes are not a number")?,
                );
                ensure!(
                    (0..24).contains(&hours) && (0..60).contains(&minutes),
                    "'{value}' is not a time of day"
                );
                let total = hours * 60 + minutes;
                ensure!(total <= max, "the latest time allowed is {}", clock(max));
                Ok(Stored::Number(total))
            }
            Kind::Text => {
                let text = value.trim();
                ensure!(!text.is_empty(), "the value is empty");
                Ok(Stored::Text(text.to_owned()))
            }
        }
    }

    /// The value as `maths app set` takes it, from what the app stored.
    fn show(self, stored: &Value) -> Option<String> {
        match self {
            Kind::Choice(_) | Kind::Text => stored.as_str().map(str::to_owned),
            // `defaults export` turns a boolean into true/false and an integer into a number.
            Kind::Flag => stored
                .as_bool()
                .or_else(|| stored.as_i64().map(|number| number != 0))
                .map(|on| if on { "on" } else { "off" }.to_owned()),
            Kind::Number { .. } => stored.as_i64().map(|number| number.to_string()),
            Kind::Clock { .. } => stored.as_i64().map(clock),
        }
    }
}

fn domain() -> String {
    env::var("MATHS_BAR_DOMAIN").unwrap_or_else(|_| DOMAIN.to_owned())
}

fn defaults(args: &[&str]) -> Result<String> {
    let result = Command::new("/usr/bin/defaults")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .context("running defaults")?;
    ensure!(
        result.status.success(),
        "defaults {} failed: {}",
        args.first().copied().unwrap_or_default(),
        String::from_utf8_lossy(&result.stderr).trim()
    );
    Ok(String::from_utf8_lossy(&result.stdout).into_owned())
}

/// Everything the app has stored, as JSON.
fn stored() -> Result<Map<String, Value>> {
    let plist = defaults(&["export", &domain(), "-"])?;
    let mut child = Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("running plutil")?;
    child
        .stdin
        .take()
        .context("plutil has no input")?
        .write_all(plist.as_bytes())?;
    let result = child.wait_with_output()?;
    // Dates and data have no JSON form; the app stores neither, so an error means nothing is stored.
    if !result.status.success() {
        return Ok(Map::new());
    }
    Ok(serde_json::from_slice(&result.stdout).unwrap_or_default())
}

fn write(key: &str, value: &Stored) -> Result<()> {
    let domain = domain();
    let (kind, text) = match value {
        Stored::Text(text) => ("-string", text.clone()),
        Stored::Flag(on) => ("-bool", on.to_string()),
        Stored::Number(number) => ("-int", number.to_string()),
    };
    defaults(&["write", &domain, key, kind, &text]).map(drop)
}

pub fn run(conn: &Connection, command: AppCommand) -> Result<Output> {
    match command {
        AppCommand::Show => {
            let stored = stored()?;
            let mut text = String::new();
            let mut values = Map::new();
            for setting in SETTINGS {
                let value = stored
                    .get(setting.stored)
                    .and_then(|value| setting.kind.show(value))
                    .unwrap_or_else(|| setting.default.to_owned());
                let _ = writeln!(text, "{:<16} {value:<10} {}", setting.key, setting.about);
                values.insert(setting.key.to_owned(), Value::String(value));
            }
            // Written by the app after it schedules: how many notifications wait, or why none do.
            if let Some(status) = stored.get(REMINDERS).and_then(Value::as_str) {
                let _ = writeln!(text, "{:<16} {status}", "reminders");
                values.insert("reminders".to_owned(), Value::String(status.to_owned()));
            }
            Ok(Output::new(text, Value::Object(values)))
        }
        AppCommand::Set { key, value } => {
            let setting = setting(&key)?;
            let parsed = setting
                .kind
                .parse(&value)
                .with_context(|| format!("setting {}", setting.key))?;
            write(setting.stored, &parsed)?;
            let shown = match (&parsed, setting.kind) {
                (Stored::Text(text), _) => text.clone(),
                (Stored::Flag(on), _) => if *on { "on" } else { "off" }.to_owned(),
                (Stored::Number(number), Kind::Clock { .. }) => clock(*number),
                (Stored::Number(number), _) => number.to_string(),
            };
            Ok(Output::new(
                format!("{} is now {shown}", setting.key),
                json!({ "key": setting.key, "value": shown }),
            ))
        }
        AppCommand::Reset { key } => {
            let setting = setting(&key)?;
            if stored()?.contains_key(setting.stored) {
                defaults(&["delete", &domain(), setting.stored])?;
            }
            Ok(Output::new(
                format!("{} is back to {}", setting.key, setting.default),
                json!({ "key": setting.key, "value": setting.default }),
            ))
        }
        AppCommand::Open { page, day } => {
            let page = match plain(&page).as_str() {
                "home" | "today" | "overview" => "home".to_owned(),
                "calendar" => "calendar".to_owned(),
                "tests" | "deadlines" | "homework" => "tests".to_owned(),
                "courses" => "courses".to_owned(),
                "resources" | "library" | "books" => "resources".to_owned(),
                _ => {
                    db::subject_name(conn, &page).with_context(|| {
                        "a page is home, calendar, tests, courses, resources or a subject id"
                            .to_owned()
                    })?;
                    page
                }
            };
            let request = json!({ "page": page, "day": day.map(|day| day.to_string()) });
            write(REQUEST, &Stored::Text(request.to_string()))?;
            Ok(Output::new(
                format!(
                    "the app shows {page}{}",
                    day.map(|day| format!(" on {day}")).unwrap_or_default()
                ),
                request,
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_is_found_however_its_name_is_written() {
        assert_eq!(setting("text-size").unwrap().stored, "textSize");
        assert_eq!(setting("textSize").unwrap().stored, "textSize");
        assert!(setting("colour").is_err());
    }

    #[test]
    fn values_are_checked_before_they_are_stored() {
        let layout = setting("layout").unwrap().kind;
        assert_eq!(
            layout.parse("now-next").unwrap(),
            Stored::Text("nowNext".to_owned())
        );
        assert!(layout.parse("grid").is_err());
        let minutes = setting("block-minutes").unwrap().kind;
        assert_eq!(minutes.parse("90").unwrap(), Stored::Number(90));
        assert!(minutes.parse("10").is_err());
        let time = setting("notify-time").unwrap().kind;
        assert_eq!(time.parse("8:30").unwrap(), Stored::Number(510));
        assert!(time.parse("23:50").is_err());
        assert!(time.parse("25:00").is_err());
        assert_eq!(
            setting("notify").unwrap().kind.parse("on").unwrap(),
            Stored::Flag(true)
        );
        let profile = setting("setup-profile").unwrap().kind;
        assert_eq!(
            profile.parse(" Study ").unwrap(),
            Stored::Text("Study".to_owned())
        );
        assert!(profile.parse("  ").is_err());
    }

    #[test]
    fn every_default_is_a_value_the_setting_accepts() {
        for setting in SETTINGS {
            assert!(
                setting.kind.parse(setting.default).is_ok(),
                "{}",
                setting.key
            );
        }
    }

    #[test]
    fn stored_values_read_back_as_they_are_set() {
        let time = setting("day-start").unwrap().kind;
        assert_eq!(time.show(&json!(540)).unwrap(), "9:00");
        let flag = setting("notify").unwrap().kind;
        assert_eq!(flag.show(&json!(true)).unwrap(), "on");
        assert_eq!(flag.show(&json!(0)).unwrap(), "off");
    }
}
