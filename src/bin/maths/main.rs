//! One program with two faces: opened as `Maths` it is the menu bar app, called as `maths` it is
//! the command line.

mod app;
mod apple;
mod cli;
mod draw;
mod system;
mod view;

use std::{env, path::Path, process::ExitCode};

use objc2::MainThreadMarker;

/// The name the bundle gives the program.
const APP: &str = "Maths";

fn main() -> ExitCode {
    let mut words = env::args();
    let name = words.next().unwrap_or_default();
    let words: Vec<String> = words.collect();
    if words.is_empty() && Path::new(&name).file_name().is_some_and(|name| name == APP) {
        apple::load(apple::APP_KIT);
        let mtm = MainThreadMarker::new().expect("a program starts on its main thread");
        app::App::install(mtm).run();
        return ExitCode::SUCCESS;
    }
    cli::main(words)
}
