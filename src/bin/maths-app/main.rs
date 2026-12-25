//! Maths in the menu bar.

mod app;
mod draw;
mod system;
mod view;

use objc2::MainThreadMarker;

fn main() {
    let mtm = MainThreadMarker::new().expect("a program starts on its main thread");
    app::App::install(mtm).run();
}
