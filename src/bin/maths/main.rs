//! One program with two faces: opened as `Maths` it is the menu bar app, called as `maths` it is
//! the command line.

mod app;
mod apple;
mod cli;
mod covers;
mod draw;
mod pdf;
mod system;
mod view;

use std::{env, path::Path, process::ExitCode};

use maths::store;
use objc2::MainThreadMarker;

/// The name the bundle gives the program.
const APP: &str = "Maths";

fn main() -> ExitCode {
    let mut words = env::args();
    let name = words.next().unwrap_or_default();
    let words: Vec<String> = words.collect();
    if Path::new(&name).file_name().is_none_or(|name| name != APP) {
        return cli::main(words);
    }
    match words.first() {
        None => {
            let mtm = MainThreadMarker::new().expect("a program starts on its main thread");
            app::App::open_and_run(mtm);
            ExitCode::SUCCESS
        }
        Some(word) if word == system::REMIND => match system::hand_over(&store::home()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        },
        Some(_) => cli::main(words),
    }
}
