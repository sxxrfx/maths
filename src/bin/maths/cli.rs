//! The command line.

use std::{
    env,
    ffi::OsString,
    io::{self, Write},
    os::unix::process::CommandExt,
    path::{self, PathBuf},
    process::{Command, ExitCode, Stdio},
    thread,
    time::Duration,
};

use maths::{
    args, command, launch, socket,
    store::{self, Error, Result, refuse},
};
use serde_json::{Value, json};

use crate::{APP, pdf, system};

/// Commands the open app answers, since they are about its window or itself.
const WINDOW: [&str; 8] = [
    "show",
    "hide",
    "quit",
    "state",
    "press",
    "screenshot",
    "login",
    "menu",
];

pub fn main(mut words: Vec<String>) -> ExitCode {
    let as_json = args::take_out(&mut words, &["--json"]);
    if args::take_out(&mut words, &["--help", "-h"]) {
        words = vec!["help".into()];
    }
    // The app was started in another folder than this command.
    if let [verb, file, ..] = &mut words[..]
        && verb == "screenshot"
        && let Ok(whole) = path::absolute(&*file)
    {
        *file = whole.to_string_lossy().into_owned();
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
            complain(&error);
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

/// Says what went wrong. Nobody may be listening any more, and that is no reason to crash.
pub fn complain(error: &Error) {
    let _ = writeln!(io::stderr(), "{error}");
}

fn run(words: &[String], as_json: bool) -> Result<(String, Value)> {
    let home = store::home();
    let verb = words.first().map_or("today", String::as_str);
    if WINDOW.contains(&verb) {
        let mut answer = socket::ask(&home, words)?;
        // What is asked about the page can be answered by an app that opens for it.
        if answer.is_none() && !matches!(verb, "hide" | "quit") {
            open_app(&home)?;
            answer = socket::ask(&home, words)?;
        }
        return match answer {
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
            None => refuse("The app is not open."),
        };
    }
    match verb {
        "app" => open_app(&home),
        "drive" => drive(&home, &words[1..]),
        _ => {
            let mut output = command::run(&home, words, as_json)?;
            if output.changed {
                if matches!(verb, "add" | "set" | "import") {
                    // What was asked is recorded, and the app looks again when it opens.
                    _ = pdf::look(&home);
                }
                // The app redraws if it is open. If it is not, macOS may still have to know.
                if !matches!(socket::ask(&home, &["refresh".into()]), Ok(Some(_))) {
                    system::data_changed(&home);
                }
            }
            if !output.open.is_empty() {
                let record = store::Store::open(&home)?.record;
                let profile = record.setting("browser-profile");
                if let Some(failed) = launch::open(&output.open, profile) {
                    if !output.changed {
                        return refuse(failed);
                    }
                    // What was asked is recorded, and saying otherwise would have it asked twice.
                    output.text = format!("{} {failed}", output.text);
                    output.json["message"] = output.text.clone().into();
                }
            }
            Ok((output.text, output.json))
        }
    }
}

/// Opens the app without its panel, and waits until it answers.
fn open_app(home: &PathBuf) -> Result<(String, Value)> {
    let said = |text: &str| Ok((text.to_owned(), json!({ "ok": true, "message": text })));
    if socket::ask(home, &["state".into()])?.is_some() {
        return said("Already open.");
    }
    let here = env::current_exe()?.canonicalize()?;
    let mut given = vec![
        ("MATHS_HOME", home.as_os_str().to_owned()),
        ("MATHS_QUIET", "1".into()),
    ];
    for name in ["MATHS_TODAY", "MATHS_OPEN"] {
        given.extend(env::var_os(name).map(|value| (name, value)));
    }
    let mut command = match here
        .ancestors()
        .find(|path| path.extension().is_some_and(|end| end == "app"))
    {
        Some(bundle) => {
            let mut open = Command::new("/usr/bin/open");
            // A new one, or macOS would do with an app that is open on another folder.
            open.args(["-g", "-n"]);
            for (name, value) in &given {
                let mut both = OsString::from(name);
                both.push("=");
                both.push(value);
                open.arg("--env").arg(both);
            }
            open.arg(bundle);
            open
        }
        None => {
            let mut app = Command::new(&here);
            app.arg0(APP).envs(given).process_group(0);
            app
        }
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut opening = command.spawn()?;
    for _ in 0..500 {
        // Right after the last one ended, macOS may refuse for a moment.
        if opening.try_wait()?.is_some_and(|end| !end.success()) {
            opening = command.spawn()?;
        }
        thread::sleep(Duration::from_millis(10));
        if socket::ask(home, &["state".into()])?.is_some() {
            // The app answers a moment before the square is there.
            let store = store::Store::open(home);
            let kept = store.is_ok_and(|store| store.record.setting("menu-bar").is_some());
            return said(if kept {
                "Open. Look for the small square in the menu bar."
            } else {
                "Open, with its panel closed. It ends by itself after ten minutes without a question."
            });
        }
    }
    refuse("The app did not start.")
}

/// Runs one cua-driver tool on the app, which it finds by its process.
fn drive(home: &PathBuf, words: &[String]) -> Result<(String, Value)> {
    open_app(home)?;
    let Some(state) = socket::ask(home, &["state".into()])? else {
        return refuse("The app is not open.");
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
    // The driver only knows what it saw in the same session.
    if input["session"].is_null() {
        input["session"] = "maths".into();
    }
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
