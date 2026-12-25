//! The command line.

use std::{
    env,
    io::{self, Write},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use maths::{
    command, launch, socket,
    store::{self, Result, refuse},
};
use serde_json::{Value, json};

use crate::APP;

/// Commands the open app answers, since they are about its window.
const WINDOW: [&str; 6] = ["show", "hide", "quit", "state", "press", "screenshot"];

pub fn main(mut words: Vec<String>) -> ExitCode {
    let before = words.len();
    words.retain(|word| word != "--json");
    let as_json = words.len() < before;
    if let Some(help) = words
        .iter_mut()
        .find(|word| matches!(word.as_str(), "--help" | "-h"))
    {
        *help = "help".into();
        words.retain(|word| word == "help");
    }

    let (code, text) = match run(&words, as_json) {
        Ok((text, json)) => (
            ExitCode::SUCCESS,
            if as_json { json.to_string() } else { text },
        ),
        Err(error) if as_json => (
            ExitCode::FAILURE,
            json!({ "ok": false, "message": error.to_string() }).to_string(),
        ),
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let mut out = io::stdout().lock();
    // A reader that closed early, such as `head`, has all it wanted.
    let _ = out
        .write_all(text.trim_end().as_bytes())
        .and_then(|()| out.write_all(b"\n"));
    code
}

fn run(words: &[String], as_json: bool) -> Result<(String, Value)> {
    let home = store::home();
    let verb = words.first().map_or("today", String::as_str);
    if WINDOW.contains(&verb) {
        return match socket::ask(&home, words)? {
            Some(answer) if answer["ok"] == false => {
                refuse(answer["message"].as_str().unwrap_or("The app refused."))
            }
            Some(answer) => {
                let text = match answer["message"].as_str() {
                    Some(message) => message.to_owned(),
                    None => format!("{answer:#}"),
                };
                Ok((text, answer))
            }
            None => refuse("The app is not open. Open it with `maths app`."),
        };
    }
    match verb {
        "app" => open_app(&home),
        "drive" => drive(&home, &words[1..]),
        _ => {
            let output = command::run(&home, words, as_json)?;
            if output.changed {
                // The app redraws if it is open; if it is not, there is nothing to redraw.
                let _ = socket::ask(&home, &["refresh".into()]);
            }
            if !output.open.is_empty() {
                let record = store::Store::open(&home)?.record;
                for target in &output.open {
                    target.open(record.setting("browser-profile"))?;
                }
            }
            Ok((output.text, output.json))
        }
    }
}

fn open_app(home: &Path) -> Result<(String, Value)> {
    let said = |text: &str| Ok((text.to_owned(), json!({ "ok": true, "message": text })));
    if socket::ask(home, &["state".into()])?.is_some() {
        return said("Already open.");
    }
    let here = env::current_exe()?.canonicalize()?;
    let folder = here.parent().unwrap_or(Path::new("/"));
    let bundle = folder
        .ancestors()
        .find(|path| path.extension().is_some_and(|end| end == "app"));
    let mut command = match bundle {
        Some(bundle) => {
            let mut open = Command::new("/usr/bin/open");
            open.arg("-g")
                .arg("--env")
                .arg(format!("MATHS_HOME={}", home.display()))
                .args(["--env", "MATHS_QUIET=1"])
                .arg(bundle);
            open
        }
        None => {
            let mut app = Command::new(&here);
            app.arg0(APP)
                .env("MATHS_HOME", home)
                .env("MATHS_QUIET", "1")
                .process_group(0)
                .stdin(std::process::Stdio::null());
            app.stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            app
        }
    };
    command.spawn()?;
    for _ in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        if socket::ask(home, &["state".into()])?.is_some() {
            return said("Open. Look for the small square in the menu bar.");
        }
    }
    refuse("The app did not start.")
}

/// Runs one cua-driver tool on the app, which it finds by its process.
fn drive(home: &Path, words: &[String]) -> Result<(String, Value)> {
    let Some(state) = socket::ask(home, &["state".into()])? else {
        return refuse("The app is not open. Open it with `maths app`.");
    };
    let Some(driver): Option<PathBuf> = launch::find("cua-driver") else {
        return refuse(
            "cua-driver is not on this Mac. `maths press` and `maths screenshot` work without it.",
        );
    };
    let Some(tool) = words.first() else {
        return refuse("Say which tool, such as `maths drive get_window_state`.");
    };
    let mut input: Value = match words.get(1) {
        Some(text) => serde_json::from_str(text)
            .or_else(|error| refuse(format!("That is not JSON: {error}")))?,
        None => json!({}),
    };
    input["pid"] = state["pid"].clone();
    if tool == "get_window_state" && input["window_id"].is_null() {
        if state["window"].is_null() {
            return refuse("The panel is closed. Open it with `maths show`.");
        }
        input["window_id"] = state["window"].clone();
    }
    let output = Command::new(driver)
        .args(["call", tool, &input.to_string()])
        .output()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.status.success() {
        return refuse(format!("{text}{}", String::from_utf8_lossy(&output.stderr)));
    }
    let json =
        serde_json::from_str(&text).unwrap_or_else(|_| json!({ "ok": true, "message": text }));
    Ok((text, json))
}
