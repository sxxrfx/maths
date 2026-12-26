//! The study data: one file, read whole and replaced whole, backed up and restored here.

use std::{
    env,
    ffi::{c_char, c_int, c_long},
    fmt, fs,
    io::{self, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::{day::Day, import, record::Record};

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
            Self::Io(error) => write!(f, "A file could not be used: {error}"),
        }
    }
}

impl std::error::Error for Error {}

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
    pub record: Record,
    pub today: Day,
    /// Seconds since 1970.
    pub now: i64,
    home: PathBuf,
}

impl Store {
    pub fn open(home: &Path) -> Result<Self> {
        if !file(home).exists() {
            upgrade(home)?;
        }
        let now = now();
        Ok(Self {
            record: Record::read(&fs::read(file(home))?)?,
            today: today(now)?,
            now,
            home: home.to_owned(),
        })
    }

    /// Runs `work` so that all of it is saved or none of it is. The first change of a day
    /// keeps a copy of the data as it was before.
    pub fn change<T>(mut self, work: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let _held = lock(&self.home)?;
        // Another command may have saved since this one looked.
        let path = file(&self.home);
        let before = fs::read(&path)?;
        self.record = Record::read(&before)?;
        let value = work(&mut self)?;
        self.record.sort();
        self.record.check()?;
        let after = self.record.write();
        if after != before {
            self.back_up(&before)?;
            save(&path, &after)?;
        }
        Ok(value)
    }

    fn back_up(&self, before: &[u8]) -> Result<()> {
        let today = self.today.to_string();
        if list_backups(&self.home)?
            .iter()
            .any(|copy| name(copy) == today)
        {
            return Ok(());
        }
        let folder = backups(&self.home);
        private_folder(&folder)?;
        put(&folder.join(format!("{today}.record")), before)?;
        for old in list_backups(&self.home)?.iter().skip(BACKUPS_KEPT) {
            fs::remove_file(old)?;
        }
        Ok(())
    }
}

pub fn file(home: &Path) -> PathBuf {
    home.join("maths.record")
}

/// What the first builds of this app kept, an SQLite file.
fn first_file(home: &Path) -> PathBuf {
    home.join("maths.db")
}

pub fn exists(home: &Path) -> bool {
    file(home).exists() || first_file(home).exists()
}

/// Brings over the file of the first builds, and keeps it beside the saved copies.
fn upgrade(home: &Path) -> Result<()> {
    let first = first_file(home);
    if !first.exists() {
        return Err(Error::Missing(file(home)));
    }
    let _held = lock(home)?;
    // Another command may have done it while this one waited.
    if !file(home).exists() {
        save(&file(home), &import::first_build(&first)?.write())?;
        private_folder(&backups(home))?;
        fs::rename(first, unused(home, "db.old"))?;
    }
    Ok(())
}

/// Puts `record` in place of what is there and says where that is kept.
pub fn replace(home: &Path, record: &mut Record) -> Result<Option<PathBuf>> {
    record.sort();
    record.check()?;
    private_folder(home)?;
    let _held = lock(home)?;
    let current = file(home);
    let kept = if current.exists() {
        private_folder(&backups(home))?;
        let kept = unused(home, "record.old");
        put(&kept, &fs::read(&current)?)?;
        Some(kept)
    } else {
        None
    };
    save(&current, &record.write())?;
    Ok(kept)
}

/// Puts a saved copy back, after reading all of it, and keeps the file it replaces.
pub fn restore(home: &Path, day: &str) -> Result<Option<PathBuf>> {
    let copies = list_backups(home)?;
    let Some(copy) = copies.iter().find(|copy| name(copy) == day) else {
        return refuse(format!(
            "There is no saved copy called {day}. `maths restore` lists them."
        ));
    };
    let mut record = if copy.extension().is_some_and(|end| end == "db") {
        import::first_build(copy)?
    } else {
        Record::read(&fs::read(copy)?)?
    };
    replace(home, &mut record)
}

/// A name for a file that was replaced: the second it is now, or the next one not used yet.
fn unused(home: &Path, end: &str) -> PathBuf {
    let mut second = now();
    loop {
        let kept = backups(home).join(format!("replaced-{second}.{end}"));
        if !kept.exists() {
            return kept;
        }
        second += 1;
    }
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
        .filter(|path| {
            path.extension()
                .is_some_and(|end| end == "record" || end == "db")
        })
        .collect();
    copies.sort();
    copies.reverse();
    Ok(copies)
}

/// The day a saved copy is from.
pub fn name(copy: &Path) -> String {
    let stem = copy.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

/// Waits for its turn to write. The lock goes when the file that is returned is dropped, or with
/// the process, however that ends.
fn lock(home: &Path) -> Result<fs::File> {
    let folder = fs::File::open(home)?;
    for _ in 0..1000 {
        match folder.try_lock() {
            Ok(()) => return Ok(folder),
            Err(fs::TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(5)),
            Err(fs::TryLockError::Error(error)) => return Err(error.into()),
        }
    }
    refuse("Another command has been saving for five seconds. Try again.")
}

/// Replaces a file and hands the new name to the disk.
fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    put(path, bytes)?;
    in_order(&fs::File::open(path.parent().unwrap_or(path))?)
}

/// Has the disk take what was written before anything that is written later. Waiting until it has
/// emptied its whole cache takes several times as long, and saves only the last moment before a
/// power cut.
fn in_order(file: &fs::File) -> Result<()> {
    // SAFETY: the descriptor is open, and this command takes no further argument.
    if unsafe { fcntl(file.as_raw_fd(), F_BARRIERFSYNC) } == -1 {
        file.sync_all()?;
    }
    Ok(())
}

/// Replaces a file through a second one, so that whenever this is stopped, or the power goes, the
/// old one or the new one is there whole.
fn put(path: &Path, bytes: &[u8]) -> Result<()> {
    let fresh = path.with_extension("new");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&fresh)?;
    // One left behind by another program may be open to others.
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    file.write_all(bytes)?;
    // The bytes reach the disk before the new name does.
    in_order(&file)?;
    Ok(fs::rename(&fresh, path)?)
}

pub fn private_folder(path: &Path) -> Result<()> {
    if !path.exists() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)?;
    }
    Ok(fs::set_permissions(
        path,
        fs::Permissions::from_mode(0o700),
    )?)
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}

/// The day it is here, or the one in `MATHS_TODAY`.
fn today(now: i64) -> Result<Day> {
    if let Ok(text) = env::var("MATHS_TODAY") {
        return Day::parse(&text).map_or_else(
            || refuse(format!("{text} is not a date such as 2026-12-25")),
            Ok,
        );
    }
    Ok(Day((now + east(now)).div_euclid(24 * 60 * 60)))
}

/// Seconds east of Greenwich here and now. The C library knows, but it asks another process first
/// whether the zone has changed, which takes as long as everything else in a command. The zone's
/// own file answers in a tenth of that.
fn east(now: i64) -> i64 {
    let file = env::var_os("TZ").map_or_else(|| fs::read("/etc/localtime").ok(), |_| None);
    file.and_then(|zone| look_up(&zone, now))
        .unwrap_or_else(|| {
            let mut local = LocalTime {
                parts: [0; 9],
                east: 0,
                zone: std::ptr::null(),
            };
            // SAFETY: both point to values of the C library's own shapes, for the length of the call.
            unsafe { localtime_r(&now, &mut local) };
            local.east
        })
}

/// Reads the offset at a moment from a zone's file (RFC 9636). `None` when the file is not
/// understood, or leaves the moment to a rule after its last change.
fn look_up(zone: &[u8], now: i64) -> Option<i64> {
    const HEAD: usize = 44;
    /// How long a part is after its head, and how many changes and kinds of time it has.
    fn part(head: &[u8], wide: usize) -> Option<(usize, usize, usize)> {
        let count = |at: usize| {
            let bytes = head.get(at..at + 4)?.try_into().ok()?;
            usize::try_from(u32::from_be_bytes(bytes)).ok()
        };
        let [utc, std, leaps, changes, kinds, letters] =
            [20, 24, 28, 32, 36, 40].map(|at| count(at).unwrap_or(0));
        let long = changes * (wide + 1) + kinds * 6 + letters + leaps * (wide + 4) + std + utc;
        head.starts_with(b"TZif").then_some((long, changes, kinds))
    }
    // The same twice, first with short times for old programs.
    let zone = zone.get(HEAD + part(zone, 4)?.0..)?;
    let (long, changes, kinds) = part(zone, 8)?;
    let (body, rule) = zone.get(HEAD..)?.split_at_checked(long)?;
    let (times, body) = body.split_at_checked(changes * 8)?;
    let (kind, body) = body.split_at_checked(changes)?;
    let (times, _) = times.as_chunks();
    let past = times.partition_point(|time| i64::from_be_bytes(*time) <= now);
    if past == changes && rule.contains(&b',') {
        return None;
    }
    let kind = past
        .checked_sub(1)
        .map_or(0, |last| usize::from(kind[last]));
    let (offsets, _) = body.get(..kinds * 6)?.as_chunks::<6>();
    let [a, b, c, d, ..] = *offsets.get(kind)?;
    Some(i32::from_be_bytes([a, b, c, d]).into())
}

/// Writes a file's bytes to the disk before anything written after them.
const F_BARRIERFSYNC: c_int = 85;

/// `struct tm`: second to daylight saving, then the seconds east of Greenwich.
#[repr(C)]
struct LocalTime {
    parts: [c_int; 9],
    east: c_long,
    zone: *const c_char,
}

unsafe extern "C" {
    fn fcntl(file: c_int, command: c_int, ...) -> c_int;
    fn localtime_r(time: *const i64, local: *mut LocalTime) -> *mut LocalTime;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_file_says_what_time_it_is_there() {
        let at = |day: &str| Day::parse(day).unwrap().0 * 24 * 60 * 60;
        let (summer, winter) = (at("2026-07-01"), at("2026-12-25"));
        for (zone, moment, minutes) in [
            ("Asia/Kolkata", winter, 330),
            ("America/New_York", summer, -240),
            ("America/New_York", winter, -300),
            ("Australia/Lord_Howe", winter, 660),
            ("Etc/UTC", summer, 0),
        ] {
            let file = fs::read(format!("/var/db/timezone/zoneinfo/{zone}")).unwrap();
            if let Some(east) = look_up(&file, moment) {
                assert_eq!(east, minutes * 60, "{zone}");
            }
            for end in 0..file.len() {
                look_up(&file[..end], moment);
            }
        }
        assert_eq!(look_up(b"TZif", 0), None);
        // Whatever this Mac is set to, both ways must agree.
        let here = fs::read("/etc/localtime").unwrap();
        for moment in [0, summer, winter, now()] {
            if let Some(east) = look_up(&here, moment) {
                let mut local = LocalTime {
                    parts: [0; 9],
                    east: 0,
                    zone: std::ptr::null(),
                };
                // SAFETY: as in `east`.
                unsafe { localtime_r(&moment, &mut local) };
                assert_eq!(east, local.east, "{moment}");
            }
        }
    }
}
