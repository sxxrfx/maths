//! Everything that can be shown without a file, a program or a wait: one process, a disk in
//! memory and a clock that the test sets. `tests/app.rs` has the rest.

mod disk;
mod page;
mod plan;

use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    rc::Rc,
};

use serde_json::Value;

use crate::{
    books, command,
    day::Day,
    record::Record,
    store::{self, Disk, Result, Store},
    today::Today,
};

/// What a command did to the disk, in its order.
#[derive(Clone)]
enum Did {
    Write(PathBuf, Vec<u8>),
    InOrder,
    Rename(PathBuf, PathBuf),
    Remove(PathBuf),
}

type Files = BTreeMap<PathBuf, Vec<u8>>;

/// A study folder in memory, filled with the invented plan.
struct Trial {
    files: RefCell<Files>,
    did: RefCell<Vec<Did>>,
    day: Cell<Day>,
    hour: Cell<i64>,
    held: Rc<Cell<bool>>,
    /// What others do while a command asks for its turn to write.
    others: RefCell<Vec<Vec<&'static str>>>,
}

struct Held(Rc<Cell<bool>>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

fn gone() -> io::Error {
    io::ErrorKind::NotFound.into()
}

/// One step, as a disk takes it. A new name for bytes that never came is an empty file.
fn take(files: &mut Files, did: &Did) {
    match did {
        Did::Write(path, bytes) => _ = files.insert(path.clone(), bytes.clone()),
        Did::InOrder => {}
        Did::Rename(from, to) => {
            let bytes = files.remove(from).unwrap_or_default();
            files.insert(to.clone(), bytes);
        }
        Did::Remove(path) => _ = files.remove(path),
    }
}

impl Trial {
    fn does(&self, did: Did) -> io::Result<()> {
        assert!(
            self.held.get(),
            "something was written without the right to"
        );
        take(&mut self.files.borrow_mut(), &did);
        self.did.borrow_mut().push(did);
        Ok(())
    }
}

impl Disk for Trial {
    fn home(&self) -> &Path {
        Path::new("/m")
    }

    fn has(&self, path: &Path) -> bool {
        self.files.borrow().contains_key(path)
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.files.borrow().get(path).cloned().ok_or_else(gone)
    }

    fn list(&self, folder: &Path) -> io::Result<Vec<PathBuf>> {
        let files = self.files.borrow();
        let inside = files.keys().filter(|path| path.parent() == Some(folder));
        Ok(inside.cloned().collect())
    }

    fn private_folder(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.does(Did::Write(path.into(), bytes.into()))
    }

    fn in_order(&self, path: &Path) -> io::Result<()> {
        if path != self.home() && !self.has(path) {
            return Err(gone());
        }
        self.does(Did::InOrder)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if !self.has(from) {
            return Err(gone());
        }
        self.does(Did::Rename(from.into(), to.into()))
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        self.does(Did::Remove(path.into()))
    }

    fn hold(&self) -> io::Result<Option<Box<dyn Any>>> {
        let other = self.others.borrow_mut().pop();
        if let Some(words) = other {
            self.run(&words).unwrap();
        }
        if self.held.replace(true) {
            return Ok(None);
        }
        Ok(Some(Box::new(Held(self.held.clone()))))
    }

    fn pause(&self) {}

    fn now(&self) -> i64 {
        // Noon, wherever that is, unless a test says another hour.
        (self.day.get().0 * 24 + self.hour.get()) * 60 * 60
    }

    fn today(&self) -> Result<Day> {
        Ok(self.day.get())
    }
}

impl Trial {
    fn empty() -> Self {
        Self {
            files: RefCell::default(),
            did: RefCell::default(),
            day: Cell::new(Day::parse("2026-12-25").unwrap()),
            hour: Cell::new(12),
            held: Rc::default(),
            others: RefCell::default(),
        }
    }

    /// The invented plan. `tests/app.rs` shows that bringing in the old app's file gives the same.
    fn new() -> Self {
        let mut record = Record::lines(include_str!("../plan/record.txt")).unwrap();
        let rest = serde_json::from_str(include_str!("../plan/rest.json")).unwrap();
        books::keep(&mut record, &rest).unwrap();
        let trial = Self::empty();
        let file = store::file(&trial);
        trial.files.borrow_mut().insert(file, record.write());
        trial
    }

    fn run(&self, words: &[&str]) -> Result<Value> {
        let words: Vec<String> = words.iter().map(ToString::to_string).collect();
        command::run(self, &words, true).map(|output| output.json)
    }

    /// Runs commands that must work, one on each line, and returns the last answer.
    fn ok(&self, lines: &str) -> Value {
        let mut last = Value::Null;
        for line in lines.lines().filter(|line| !line.trim().is_empty()) {
            let answer = self.run(&words(line));
            last = answer.unwrap_or_else(|error| panic!("{line}: {error}"));
        }
        last
    }

    /// The message of a command that must be refused, and must not change a thing.
    fn no(&self, line: &str) -> String {
        let before = self.files.borrow().clone();
        match self.run(&words(line)) {
            Ok(answer) => panic!("{line} went through: {answer}"),
            Err(error) => {
                assert!(*self.files.borrow() == before, "{line} was refused halfway");
                error.to_string()
            }
        }
    }

    fn record(&self) -> Record {
        Store::open(self).unwrap().record
    }

    fn today(&self) -> Today {
        Today::load(&Store::open(self).unwrap())
    }

    fn later(&self, days: i64) {
        self.day.set(Day(self.day.get().0 + days));
    }
}

/// The words of a line. Those between quotes are one.
fn words(line: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut rest = line.trim();
    while !rest.is_empty() {
        let (word, after) = match rest.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"').expect("a quote ends"),
            None => rest.split_once(' ').unwrap_or((rest, "")),
        };
        words.push(word);
        rest = after.trim_start();
    }
    words
}

/// Numbers that look like chance and are the same each time.
struct Chance(u64);

impl Chance {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % end as u64).unwrap()
    }

    fn of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.below(all.len())]
    }
}
