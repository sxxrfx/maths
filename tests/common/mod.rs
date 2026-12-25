//! A study folder of its own for each test, filled from the old app's invented plan.
#![allow(dead_code, reason = "each test file uses its own share of this")]

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

use maths::{
    command,
    day::Day,
    store::{Result, Store},
};
use rusqlite::Connection;
use serde_json::Value;

static NEXT: AtomicU32 = AtomicU32::new(0);

pub struct Folder(pub PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Folder {
    pub fn empty() -> Self {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("maths-test-{}-{id}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    /// The invented plan, brought in from the old app's format.
    pub fn new() -> Self {
        let folder = Self::empty();
        let old = folder.old();
        folder.run(&["import", old.to_str().unwrap()]).unwrap();
        folder
    }

    /// Writes the old app's file and says where.
    pub fn old(&self) -> PathBuf {
        let path = self.0.join("old.db");
        Connection::open(&path)
            .unwrap()
            .execute_batch(include_str!("old.sql"))
            .unwrap();
        path
    }

    pub fn file(&self) -> PathBuf {
        self.0.join("maths.db")
    }

    pub fn run(&self, words: &[&str]) -> Result<Value> {
        let words: Vec<String> = words.iter().map(ToString::to_string).collect();
        command::run(&self.0, &words).map(|output| output.json)
    }

    pub fn ok(&self, words: &[&str]) -> Value {
        self.run(words)
            .unwrap_or_else(|error| panic!("{words:?}: {error}"))
    }

    /// The message of a command that must be refused.
    pub fn no(&self, words: &[&str]) -> String {
        match self.run(words) {
            Ok(answer) => panic!("{words:?} went through: {answer}"),
            Err(error) => error.to_string(),
        }
    }

    /// The subjects of the coming turns, the next one first.
    pub fn turns(&self) -> Vec<String> {
        let today = self.ok(&["today"]);
        let mut turns = vec![today["next"]["subject"].as_str().unwrap().to_owned()];
        turns.extend(
            today["then"]
                .as_array()
                .unwrap()
                .iter()
                .map(|lead| lead["subject"].as_str().unwrap().to_owned()),
        );
        turns
    }

    pub fn store(&self) -> Store {
        Store::open(&self.0).unwrap()
    }

    /// The store as it is `days` from now.
    pub fn later(&self, days: i64) -> Store {
        let mut store = self.store();
        store.today = Day(store.today.0 + days);
        store
    }
}

/// Every row of every table, to compare two moments.
pub fn contents(file: &Path) -> Vec<String> {
    let db = Connection::open(file).unwrap();
    let mut tables = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .unwrap();
    let tables: Vec<String> = tables
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(std::result::Result::unwrap)
        .collect();
    let mut all = Vec::new();
    for table in tables {
        let mut read = db.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
        let width = read.column_count();
        let mut rows = read.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            let cells: Vec<_> = (0..width)
                .map(|column| row.get::<_, rusqlite::types::Value>(column).unwrap())
                .collect();
            all.push(format!("{table} {cells:?}"));
        }
    }
    all
}
