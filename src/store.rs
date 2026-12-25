//! The study data: one SQLite file, opened, checked, backed up and restored here.

use std::{
    env, fmt, fs, io,
    path::{Path, PathBuf},
};

use rusqlite::{
    Connection, ErrorCode, OpenFlags, OptionalExtension, Params, Row, TransactionBehavior,
};

use crate::day::Day;

const SCHEMA: &str = include_str!("schema.sql");
/// Written in the file's header, so another program's database is never taken for this one.
const APPLICATION_ID: i64 = 0x4d61_7468;
const VERSION: i64 = 1;
const BACKUPS_KEPT: usize = 10;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    /// Something the person or agent asked for that cannot be done, in words for them.
    Refused(String),
    /// There is no study data yet.
    Missing(PathBuf),
    /// The study data cannot be read as it is.
    Damaged(String),
    Database(rusqlite::Error),
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(why) => f.write_str(why),
            Self::Missing(path) => {
                write!(
                    f,
                    "No study data at {}. Bring the old data in with `maths import <file>`.",
                    path.display()
                )
            }
            Self::Damaged(why) => {
                write!(
                    f,
                    "The study data is damaged ({why}). `maths restore` lists the saved copies."
                )
            }
            Self::Database(error) => write!(f, "The study data could not be used: {error}"),
            Self::Io(error) => write!(f, "A file could not be used: {error}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => {
                Self::Damaged(error.to_string())
            }
            Some(ErrorCode::ConstraintViolation) => {
                Self::Refused(format!("That value is not allowed: {error}"))
            }
            _ => Self::Database(error),
        }
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Stops with a sentence for whoever asked.
pub fn refuse<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Refused(why.into()))
}

/// Where the app keeps its things: `MATHS_HOME`, or its own folder in Application Support.
pub fn home() -> PathBuf {
    env::var_os("MATHS_HOME").map_or_else(
        || {
            PathBuf::from(env::var_os("HOME").unwrap_or_default())
                .join("Library/Application Support/Maths")
        },
        PathBuf::from,
    )
}

pub struct Store {
    pub db: Connection,
    pub today: Day,
    /// Seconds since 1970.
    pub now: i64,
    home: PathBuf,
}

impl Store {
    pub fn open(home: &Path) -> Result<Self> {
        let path = file(home);
        if !path.exists() {
            return Err(Error::Missing(path));
        }
        let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        let store = Self::with(db, home)?;
        store.check_identity()?;
        Ok(store)
    }

    /// An empty store in memory, for building an import before it touches the disk.
    pub fn in_memory(home: &Path) -> Result<Self> {
        let store = Self::with(Connection::open_in_memory()?, home)?;
        // The size that made the imported data smallest.
        store.db.execute_batch("PRAGMA page_size = 2048")?;
        store.db.execute_batch(SCHEMA)?;
        store
            .db
            .pragma_update(None, "application_id", APPLICATION_ID)?;
        store.db.pragma_update(None, "user_version", VERSION)?;
        Ok(store)
    }

    fn with(db: Connection, home: &Path) -> Result<Self> {
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch(
            "PRAGMA foreign_keys = ON; PRAGMA synchronous = FULL; PRAGMA fullfsync = ON;",
        )?;
        let (today, now): (String, i64) =
            db.query_row("SELECT date('now', 'localtime'), unixepoch()", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;
        let today = env::var("MATHS_TODAY").unwrap_or(today);
        let Some(today) = Day::parse(&today) else {
            return refuse(format!("{today} is not a date such as 2026-12-25"));
        };
        Ok(Self {
            db,
            today,
            now,
            home: home.to_owned(),
        })
    }

    fn check_identity(&self) -> Result<()> {
        let id: i64 = self
            .db
            .query_row("PRAGMA application_id", [], |row| row.get(0))?;
        let version: i64 = self
            .db
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if id != APPLICATION_ID {
            return Err(Error::Damaged("the file is not a Maths file".into()));
        }
        if version > VERSION {
            return refuse(
                "The study data was saved by a newer version of Maths. Update this one.",
            );
        }
        Ok(())
    }

    /// Reads every page and compares what they say about each other.
    pub fn check(&self) -> Result<()> {
        let verdict: String = self
            .db
            .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
        if verdict == "ok" {
            Ok(())
        } else {
            Err(Error::Damaged(verdict))
        }
    }

    /// Runs `work` so that all of it is saved or none of it is. The first change of a day
    /// keeps a copy of the data as it was before.
    pub fn change<T>(&mut self, work: impl FnOnce(&Store) -> Result<T>) -> Result<T> {
        // Not `Transaction`: it would borrow the connection `work` needs.
        self.db.execute_batch("BEGIN IMMEDIATE")?;
        let result = self.back_up().and_then(|()| work(self));
        match result {
            Ok(value) => match self.db.execute_batch("COMMIT") {
                Ok(()) => Ok(value),
                Err(error) => {
                    let _ = self.db.execute_batch("ROLLBACK");
                    Err(error.into())
                }
            },
            Err(error) => {
                // The change already failed; that is the error worth telling.
                let _ = self.db.execute_batch("ROLLBACK");
                Err(error)
            }
        }
    }

    /// Runs inside a write transaction, when the file on disk is complete and holds still.
    fn back_up(&self) -> Result<()> {
        let source = file(&self.home);
        let target = backups(&self.home).join(format!("{}.db", self.today));
        if target.exists() || !source.exists() {
            return Ok(());
        }
        // A damaged file must not push a good copy out.
        self.check()?;
        save_copy(&source, &target)?;
        let copies = list_backups(&self.home)?;
        for old in copies.iter().skip(BACKUPS_KEPT) {
            fs::remove_file(old)?;
        }
        Ok(())
    }

    /// Writes this store to disk in place of what is there, keeping a copy of that.
    pub fn save_as_current(&self) -> Result<Option<PathBuf>> {
        let path = file(&self.home);
        private_folder(&self.home)?;
        let kept = if path.exists() {
            Some(set_aside(&self.home, self.now)?)
        } else {
            None
        };
        let fresh = self.home.join("maths.db.new");
        remove_if_there(&fresh)?;
        self.db
            .execute("VACUUM INTO ?1", [fresh.to_string_lossy()])?;
        private_file(&fresh)?;
        replace(&fresh, &path)?;
        Ok(kept)
    }

    // ---- Small helpers the commands share ------------------------------------

    pub fn one<T>(
        &self,
        sql: &str,
        values: impl Params,
        read: impl FnOnce(&Row) -> rusqlite::Result<T>,
    ) -> Result<Option<T>> {
        Ok(self
            .db
            .prepare_cached(sql)?
            .query_row(values, read)
            .optional()?)
    }

    pub fn all<T>(
        &self,
        sql: &str,
        values: impl Params,
        mut read: impl FnMut(&Row) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>> {
        let mut statement = self.db.prepare_cached(sql)?;
        let rows = statement.query_map(values, |row| read(row))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Runs one write and says how many rows it changed.
    pub fn run(&self, sql: &str, values: impl Params) -> Result<usize> {
        Ok(self.db.prepare_cached(sql)?.execute(values)?)
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        self.one("SELECT value FROM setting WHERE key = ?1", [key], |row| {
            row.get(0)
        })
    }

    pub fn set(&self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(value) => self.run(
                "INSERT OR REPLACE INTO setting VALUES (?1, ?2)",
                [key, value],
            )?,
            None => self.run("DELETE FROM setting WHERE key = ?1", [key])?,
        };
        Ok(())
    }
}

pub fn file(home: &Path) -> PathBuf {
    home.join("maths.db")
}

fn backups(home: &Path) -> PathBuf {
    home.join("backups")
}

/// Saved copies, newest first.
pub fn list_backups(home: &Path) -> Result<Vec<PathBuf>> {
    let folder = match fs::read_dir(backups(home)) {
        Ok(folder) => folder,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut copies: Vec<PathBuf> = folder
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|end| end == "db"))
        .collect();
    copies.sort();
    copies.reverse();
    Ok(copies)
}

/// Puts a saved copy back, after reading all of it, and keeps the file it replaces.
pub fn restore(home: &Path, name: &str) -> Result<PathBuf> {
    let Some(copy) = list_backups(home)?
        .into_iter()
        .find(|path| path.file_stem().is_some_and(|stem| stem == name))
    else {
        return refuse(format!(
            "There is no saved copy called {name}. `maths restore` lists them."
        ));
    };
    let store = Store::with(
        Connection::open_with_flags(&copy, OpenFlags::SQLITE_OPEN_READ_ONLY)?,
        home,
    )?;
    store.check_identity()?;
    store.check()?;
    // Holding the lock keeps another command from writing to the file while it is swapped.
    let current = file(home);
    let mut old = current
        .exists()
        .then(|| Connection::open(&current))
        .transpose()?;
    let lock = old.as_mut().and_then(|db| {
        db.transaction_with_behavior(TransactionBehavior::Immediate)
            .ok()
    });
    let kept = if current.exists() {
        set_aside(home, store.now)?
    } else {
        copy.clone()
    };
    let fresh = home.join("maths.db.new");
    save_copy(&copy, &fresh)?;
    // A journal left by a crash belongs to the old file and would be played into the new one.
    drop(lock);
    drop(old);
    remove_if_there(&home.join("maths.db-journal"))?;
    replace(&fresh, &current)?;
    Ok(kept)
}

/// Copies the current file, damaged or not, to a name of its own.
fn set_aside(home: &Path, now: i64) -> Result<PathBuf> {
    let kept = backups(home).join(format!("replaced-{now}.db.old"));
    save_copy(&file(home), &kept)?;
    Ok(kept)
}

/// Copies through a temporary name, so a half copy is never taken for a whole one.
/// On APFS the copy shares its blocks with the original until one of them changes.
fn save_copy(from: &Path, to: &Path) -> Result<()> {
    if let Some(folder) = to.parent() {
        private_folder(folder)?;
    }
    let partial = to.with_extension("partial");
    remove_if_there(&partial)?;
    fs::copy(from, &partial)?;
    private_file(&partial)?;
    replace(&partial, to)
}

/// Moves a finished file into place and waits until the disk has it.
fn replace(from: &Path, to: &Path) -> Result<()> {
    fs::File::open(from)?.sync_all()?;
    fs::rename(from, to)?;
    if let Some(folder) = to.parent() {
        fs::File::open(folder)?.sync_all()?;
    }
    Ok(())
}

fn remove_if_there(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

pub fn private_folder(path: &Path) -> Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    if !path.exists() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)?;
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

fn private_file(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    Ok(fs::set_permissions(
        path,
        fs::Permissions::from_mode(0o600),
    )?)
}
