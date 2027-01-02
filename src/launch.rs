//! Opens the tutor thread, the book at its page and the video, and puts two windows side by side.

use std::{
    env,
    fs::File,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use serde_json::{Value, json};

use crate::store::{self, Result, refuse};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A `t3code://` link.
    Thread(String),
    Book {
        course: String,
        file: String,
        page: Option<i64>,
    },
    Web(String),
}

impl Target {
    /// What is opened, as one link.
    pub fn link(&self) -> String {
        match self {
            Self::Thread(link) | Self::Web(link) => link.clone(),
            Self::Book { file, .. } if web(file) => file.clone(),
            Self::Book { file, page, .. } => {
                let page = page
                    .filter(|_| has_pages(file))
                    .map(|page| format!("#page={page}"))
                    .unwrap_or_default();
                format!("file://{}{page}", encode(file, b"/"))
            }
        }
    }

    /// Opens it and says so if macOS could not. The study data may hold anything, and `open`
    /// starts programs too, so only what this kind of thing can be is handed on.
    fn open(&self, profile: Option<&str>) -> Result<()> {
        match self {
            Self::Thread(link) => drop(thread_link(link)?),
            Self::Web(link) => web_link(link)?,
            Self::Book { file, .. } => book_file(file)?,
        }
        if let Self::Book { course, file, .. } = self
            && !web(file)
            && !Path::new(file).is_file()
        {
            return refuse(format!(
                "The book is not at {file} any more. Point to it with `maths set subject {course} file=<path>`."
            ));
        }
        if trying_out() {
            let list = store::home().join("opened");
            let mut list = File::options().append(true).create(true).open(list)?;
            return Ok(writeln!(list, "{}", self.link())?);
        }
        if let Self::Book { file, .. } = self {
            // `open` drops the page from a file link, so the browser gets it directly.
            if is_pdf(file)
                && let Some(ardia) = find("ardia")
            {
                // The page may still be open from last time.
                let open = already_open(&ardia, &self.link());
                if open.is_some_and(|tab| {
                    succeeds(Command::new(&ardia).args(["tabs", "activate", &tab]))
                }) {
                    return Ok(());
                }
                let mut command = Command::new(ardia);
                command.args(["tabs", "open", "--activate"]);
                if let Some(profile) = profile {
                    command.args(["--profile", profile]);
                }
                if succeeds(command.arg(self.link())) {
                    return Ok(());
                }
            }
        }
        let plain = match self {
            Self::Book { file, .. } => file.clone(),
            other => other.link(),
        };
        if succeeds(Command::new("/usr/bin/open").arg("--").arg(&plain)) {
            return Ok(());
        }
        refuse(format!("macOS could not open {plain}"))
    }
}

/// Opens each of these, whatever became of the others, and says what could not be opened.
pub fn open(targets: &[Target], profile: Option<&str>) -> Option<String> {
    let opened = targets.iter().map(|target| target.open(profile));
    let failed = opened.filter_map(|opened| Some(opened.err()?.to_string()));
    let failed: Vec<String> = failed.collect();
    (!failed.is_empty()).then(|| failed.join(" "))
}

/// With `MATHS_OPEN=off` nothing appears on the screen: the panel stands outside of it, the menu and
/// the square in the menu bar are not shown, and what would be opened is written to the file `opened` beside the data. Tests run this way.
pub fn trying_out() -> bool {
    env::var_os("MATHS_OPEN").is_some_and(|open| open == "off")
}

fn already_open(ardia: &Path, link: &str) -> Option<String> {
    let output = Command::new(ardia)
        .args(["tabs", "--flat", "--json"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let tabs: Value = serde_json::from_slice(&output.stdout).ok()?;
    let tab = tabs.as_array()?.iter().find(|tab| tab["url"] == link)?;
    Some(tab["id"].as_str()?.to_owned())
}

/// Whether a book can be opened at one of its pages. Of a file on this Mac only a PDF can.
pub fn has_pages(file: &str) -> bool {
    is_pdf(file) && !web(file)
}

fn is_pdf(file: &str) -> bool {
    ends(file, &["pdf"])
}

fn ends(file: &str, endings: &[&str]) -> bool {
    let end = Path::new(file).extension().unwrap_or_default();
    endings.iter().any(|known| end.eq_ignore_ascii_case(known))
}

fn web(link: &str) -> bool {
    link.starts_with("https://") || link.starts_with("http://")
}

/// Refuses what is not a web page.
pub fn web_link(link: &str) -> Result<()> {
    if web(link) {
        return Ok(());
    }
    refuse(format!(
        "{link} is not a web link. It starts with https://."
    ))
}

/// Refuses what cannot be a book: neither a web page nor a kind of document.
pub fn book_file(file: &str) -> Result<()> {
    const BOOKS: [&str; 9] = [
        "pdf", "epub", "djvu", "mobi", "azw3", "ps", "html", "txt", "md",
    ];
    if web(file) || ends(file, &BOOKS) && !file.contains("://") {
        return Ok(());
    }
    refuse(format!(
        "{file} is not a book. It is a web link or ends in one of {}.",
        BOOKS.join(", ")
    ))
}

fn succeeds(command: &mut Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Percent-encodes everything but letters, digits, `-._~` and `keep`.
fn encode(text: &str, keep: &[u8]) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(byte).to_string()
            }
            _ if keep.contains(&byte) => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// The form of a thread link that macOS can open. T3 Code also writes links as
/// `t3-thread://v2/<environment>/<thread>`, which only it understands.
pub fn thread_link(link: &str) -> Result<String> {
    if link.starts_with("t3code://threads/") {
        return Ok(link.to_owned());
    }
    if let Some((environment, thread)) = link
        .strip_prefix("t3-thread://v2/")
        .and_then(|rest| rest.split_once('/'))
    {
        let thread = if thread.contains('%') {
            thread.to_owned()
        } else {
            encode(thread, b"")
        };
        return Ok(format!("t3code://threads/{environment}/{thread}"));
    }
    if link.starts_with("https://") {
        return Ok(link.to_owned());
    }
    refuse(format!(
        "{link} is not a thread link. It starts with t3code://threads/ or t3-thread://v2/."
    ))
}

/// A tool on this Mac. An app opened from Finder is given a bare PATH, so the usual places
/// are searched as well.
pub fn find(name: &str) -> Option<PathBuf> {
    let home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path)
        .chain([
            home.join(".local/bin"),
            "/opt/homebrew/bin".into(),
            "/usr/local/bin".into(),
        ])
        .map(|folder| folder.join(name))
        .find(|candidate| candidate.is_file())
}

// ---- Side by side ------------------------------------------------------------

/// A rectangle in points from the top left of the main screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Puts the book on the left half of `screen` and the tutor on the right, with the
/// cua-driver that is already on this Mac. Without it the windows stay where they are.
pub fn side_by_side(screen: Area) {
    if trying_out() {
        return;
    }
    let Some(driver) = find("cua-driver") else {
        return;
    };
    // The windows may still be opening.
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(500));
        let Some(windows) = call(&driver, "list_windows", &json!({})) else {
            return;
        };
        let (Some(book), Some(tutor)) = (front(&windows, "Ardia"), front(&windows, "T3 Code"))
        else {
            continue;
        };
        let half = Area {
            width: (screen.width / 2.0).floor(),
            ..screen
        };
        place(&driver, &book, half);
        place(
            &driver,
            &tutor,
            Area {
                x: screen.x + half.width,
                ..half
            },
        );
        return;
    }
}

fn place(driver: &Path, (pid, window): &(i64, i64), area: Area) {
    let frame = json!({
        "pid": pid, "window_id": window, "x": area.x, "y": area.y, "width": area.width, "height": area.height,
    });
    // A window that refuses to move is left as it is.
    let _ = call(driver, "set_window_frame", &frame);
}

/// The process and window number of an app's frontmost real window on this desktop.
fn front(listing: &Value, app: &str) -> Option<(i64, i64)> {
    listing["windows"]
        .as_array()?
        .iter()
        .filter(|window| {
            window["app_name"].as_str().is_some_and(|name| name.starts_with(app))
                && window["on_current_space"] == true
                && window["layer"] == 0
                // Smaller ones are menus and helper windows.
                && window["bounds"]["width"].as_f64().is_some_and(|width| width >= 300.0)
                && window["bounds"]["height"].as_f64().is_some_and(|height| height >= 200.0)
        })
        .min_by_key(|window| window["z_index"].as_i64().unwrap_or(i64::MAX))
        .and_then(|window| Some((window["pid"].as_i64()?, window["window_id"].as_i64()?)))
}

fn call(driver: &Path, tool: &str, input: &Value) -> Option<Value> {
    let output = Command::new(driver)
        .args(["call", tool, &input.to_string()])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    serde_json::from_slice(&output.stdout).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_open_the_book_at_its_page() {
        let pdf = Target::Book {
            course: "la".into(),
            file: "/a/Axler - Done Right (4th ed).pdf".into(),
            page: Some(16),
        };
        assert_eq!(
            pdf.link(),
            "file:///a/Axler%20-%20Done%20Right%20%284th%20ed%29.pdf#page=16"
        );
        let epub = Target::Book {
            course: "la".into(),
            file: "/a/b.epub".into(),
            page: Some(3),
        };
        assert_eq!(epub.link(), "file:///a/b.epub");
    }

    #[test]
    fn thread_links_take_the_form_macos_opens() {
        let link = "t3code://threads/22fc/mcp%3Alaunch%3Aabc";
        assert_eq!(
            thread_link("t3-thread://v2/22fc/mcp:launch:abc").unwrap(),
            link
        );
        assert_eq!(
            thread_link("t3-thread://v2/22fc/mcp%3Alaunch%3Aabc").unwrap(),
            link
        );
        assert_eq!(thread_link(link).unwrap(), link);
        assert!(thread_link("abc").is_err());
    }

    #[test]
    fn the_front_window_on_this_desktop_is_placed() {
        let window = |id: i64, z: i64, here: bool, width: f64| {
            json!({ "app_name": "Ardia", "pid": 7, "window_id": id, "layer": 0, "on_current_space": here, "z_index": z,
                    "bounds": { "width": width, "height": 600.0 } })
        };
        let listing = json!({ "windows": [window(1, 1, true, 100.0), window(2, 2, false, 900.0), window(3, 5, true, 900.0), window(4, 3, true, 900.0)] });
        assert_eq!(front(&listing, "Ardia"), Some((7, 4)));
        assert_eq!(front(&listing, "T3 Code"), None);
    }
}
