//! How the command line reaches the open app: a socket in the app's own folder that only
//! this user can open. One line of JSON each way.

use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::{Value, json};

use crate::store::{Result, private_folder, refuse};

/// The longest path macOS takes for a socket.
const LONGEST: usize = 103;

/// Marks the answer of an app that is about to end.
pub const CLOSING: &str = "is-ending";

fn path(home: &Path) -> Result<PathBuf> {
    let path = home.join("app.sock");
    if path.as_os_str().len() > LONGEST {
        return refuse(format!(
            "{} is too long a path for the app. Choose a shorter MATHS_HOME.",
            home.display()
        ));
    }
    Ok(path)
}

/// Sends words to the app and waits for its answer; `None` when the app is not open, or ends
/// before it answers.
pub fn ask(home: &Path, words: &[String]) -> Result<Option<Value>> {
    match exchange(&path(home)?, words) {
        Ok(line) if line.is_empty() => Ok(None),
        Ok(line) => serde_json::from_str(&line)
            .map(Some)
            .or_else(|_| refuse("The app stopped in the middle of its answer.")),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound
                    | io::ErrorKind::ConnectionRefused
                    | io::ErrorKind::ConnectionReset
                    | io::ErrorKind::NotConnected
                    | io::ErrorKind::BrokenPipe
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(error.into()),
    }
}

fn exchange(path: &Path, words: &[String]) -> io::Result<String> {
    let mut stream = UnixStream::connect(path)?;
    // macOS refuses this only when the app has already hung up.
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|_| io::ErrorKind::BrokenPipe)?;
    writeln!(stream, "{}", json!(words))?;
    let mut stream = BufReader::new(stream);
    let mut line = String::new();
    stream.read_line(&mut line)?;
    if line.contains(CLOSING) {
        // macOS hangs up for the app once it has ended, so what comes next finds no app that is
        // half closed.
        let _ = stream.read(&mut [0]);
    }
    Ok(line)
}

/// Opens the socket, unless another copy of the app already answers on it.
pub fn listen(home: &Path) -> Result<UnixListener> {
    private_folder(home)?;
    let path = path(home)?;
    if UnixStream::connect(&path).is_ok() {
        return refuse("Maths is already open.");
    }
    if path.exists() {
        std::fs::remove_file(&path)?;
    }
    // The folder is already closed to everyone else before the socket appears in it.
    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

pub fn close(home: &Path) {
    // Left behind, it is only a dead name that the next start replaces.
    let _ = path(home).map(std::fs::remove_file);
}

/// Answers every request with `answer`, one at a time, for as long as the app runs.
pub fn serve(listener: &UnixListener, answer: impl Fn(Vec<String>) -> Value) {
    for stream in listener.incoming().flatten() {
        // A caller that hangs up or says nothing must not stop the next one.
        let _ = handle(stream, &answer);
    }
}

fn handle(mut stream: UnixStream, answer: impl Fn(Vec<String>) -> Value) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut line = String::new();
    BufReader::new(stream.try_clone()?).read_line(&mut line)?;
    let words = serde_json::from_str(&line).unwrap_or_default();
    let answer = answer(words);
    writeln!(stream, "{answer}")?;
    if answer[CLOSING] == true {
        std::mem::forget(stream);
    }
    Ok(())
}
