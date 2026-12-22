//! Opening the shared store and looking up rows by their human-typed keys.

use std::{env, fs, path::PathBuf};

use anyhow::{bail, Context, Result};
use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

/// Planned length of one study block, used for weekly targets and default logs.
pub const BLOCK_MINUTES: i64 = 75;

/// Schema version stored in `PRAGMA user_version`; raise it with each migration step.
const STORE_VERSION: i64 = 6;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS subjects (
    id       TEXT PRIMARY KEY,
    name     TEXT NOT NULL,
    book     TEXT NOT NULL DEFAULT '',
    role     TEXT NOT NULL CHECK (role IN ('main', 'light')),
    status   TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'queued', 'done')),
    position INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS units (
    id         INTEGER PRIMARY KEY,
    subject_id TEXT NOT NULL REFERENCES subjects (id),
    label      TEXT NOT NULL,
    title      TEXT NOT NULL,
    position   INTEGER NOT NULL,
    status     TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo', 'doing', 'done')),
    done_on    TEXT,
    UNIQUE (subject_id, label)
);
CREATE TABLE IF NOT EXISTS exercises (
    id         INTEGER PRIMARY KEY,
    unit_id    INTEGER NOT NULL REFERENCES units (id),
    label      TEXT NOT NULL,
    difficulty TEXT NOT NULL CHECK (difficulty IN ('routine', 'medium', 'hard')),
    status     TEXT NOT NULL DEFAULT 'assigned'
               CHECK (status IN ('assigned', 'unaided', 'hint', 'unsolved')),
    updated_on TEXT NOT NULL,
    UNIQUE (unit_id, label)
);
CREATE TABLE IF NOT EXISTS videos (
    id         INTEGER PRIMARY KEY,
    subject_id TEXT NOT NULL REFERENCES subjects (id),
    unit_id    INTEGER REFERENCES units (id),
    title      TEXT NOT NULL,
    url        TEXT NOT NULL,
    minutes    INTEGER,
    position   INTEGER NOT NULL,
    status     TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo', 'done')),
    done_on    TEXT
);
CREATE TABLE IF NOT EXISTS tests (
    id         INTEGER PRIMARY KEY,
    subject_id TEXT REFERENCES subjects (id),
    title      TEXT NOT NULL,
    kind       TEXT NOT NULL CHECK (kind IN ('diagnostic', 'chapter', 'tutor', 'final')),
    due_on     TEXT,
    status     TEXT NOT NULL DEFAULT 'upcoming' CHECK (status IN ('upcoming', 'passed', 'failed')),
    score      TEXT,
    taken_on   TEXT
);
CREATE TABLE IF NOT EXISTS sessions (
    id         INTEGER PRIMARY KEY,
    subject_id TEXT REFERENCES subjects (id),
    day        TEXT NOT NULL,
    block      INTEGER,
    minutes    INTEGER NOT NULL,
    kind       TEXT NOT NULL CHECK (kind IN ('study', 'tutor', 'review')),
    note       TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS skills (
    subject_id TEXT NOT NULL REFERENCES subjects (id),
    name       TEXT NOT NULL,
    level      INTEGER NOT NULL CHECK (level BETWEEN 0 AND 5),
    updated_on TEXT NOT NULL,
    PRIMARY KEY (subject_id, name)
);
CREATE TABLE IF NOT EXISTS schedule (
    weekday    INTEGER NOT NULL CHECK (weekday BETWEEN 1 AND 7),
    block      INTEGER NOT NULL CHECK (block >= 1),
    subject_id TEXT REFERENCES subjects (id),
    kind       TEXT NOT NULL CHECK (kind IN ('study', 'tutor', 'review')),
    PRIMARY KEY (weekday, block)
);
-- A date that departs from the weekly template: skipped, or studied on a free day.
CREATE TABLE IF NOT EXISTS day_changes (
    day       TEXT PRIMARY KEY,
    kind      TEXT NOT NULL CHECK (kind IN ('skip', 'extra')),
    -- The other half of a move: where the blocks went, or where they came from.
    other_day TEXT,
    note      TEXT NOT NULL DEFAULT ''
);
-- The blocks of a changed day; they replace the template's blocks for that date.
CREATE TABLE IF NOT EXISTS day_blocks (
    day        TEXT NOT NULL REFERENCES day_changes (day) ON DELETE CASCADE,
    block      INTEGER NOT NULL CHECK (block >= 1),
    subject_id TEXT REFERENCES subjects (id),
    kind       TEXT NOT NULL CHECK (kind IN ('study', 'tutor', 'review')),
    PRIMARY KEY (day, block)
);
-- A block whose course moved, and every later course with it: 1 when it could not be
-- done and its course waits for the next block; -1 when its course was already done and
-- it takes the next one.
CREATE TABLE IF NOT EXISTS block_shifts (
    day   TEXT NOT NULL,
    block INTEGER NOT NULL CHECK (block >= 1),
    shift INTEGER NOT NULL CHECK (shift IN (-1, 1)),
    PRIMARY KEY (day, block)
);
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
-- The whole curriculum, including courses not started yet.
CREATE TABLE IF NOT EXISTS courses (
    id         TEXT PRIMARY KEY,
    title      TEXT NOT NULL,
    phase      INTEGER NOT NULL CHECK (phase BETWEEN 1 AND 5),
    strand     TEXT NOT NULL,
    harvard    TEXT NOT NULL DEFAULT '',
    book       TEXT NOT NULL DEFAULT '',
    note       TEXT NOT NULL DEFAULT '',
    subject_id TEXT REFERENCES subjects (id),
    status     TEXT NOT NULL DEFAULT 'later' CHECK (status IN ('later', 'next', 'done')),
    position   INTEGER NOT NULL
);
-- What each course can be learnt from: books, lecture series, notes.
CREATE TABLE IF NOT EXISTS resources (
    id        INTEGER PRIMARY KEY,
    course_id TEXT NOT NULL REFERENCES courses (id) ON DELETE CASCADE,
    kind      TEXT NOT NULL DEFAULT 'book' CHECK (kind IN ('book', 'video', 'notes', 'other')),
    author    TEXT NOT NULL DEFAULT '',
    title     TEXT NOT NULL,
    edition   TEXT NOT NULL DEFAULT '',
    level     TEXT CHECK (level IN ('gentle', 'standard', 'demanding')),
    -- What the departments that assign it use it for.
    role      TEXT NOT NULL DEFAULT 'alternative'
              CHECK (role IN ('main', 'alternative', 'problems', 'reference')),
    why       TEXT NOT NULL DEFAULT '',
    -- A legal free copy, or where a lecture series lives.
    url       TEXT,
    -- The copy on this Mac. A studied course's plan book keeps it in subjects.book_file.
    file      TEXT,
    -- The learner means to use it.
    chosen    INTEGER NOT NULL DEFAULT 0,
    -- The book the course's plan follows; at most one per course.
    plan      INTEGER NOT NULL DEFAULT 0,
    position  INTEGER NOT NULL,
    UNIQUE (course_id, author, title)
);
-- A department that assigns a resource, and the page that says so.
CREATE TABLE IF NOT EXISTS resource_uses (
    resource_id INTEGER NOT NULL REFERENCES resources (id) ON DELETE CASCADE,
    university  TEXT NOT NULL,
    course      TEXT NOT NULL DEFAULT '',
    url         TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (resource_id, university)
);
";

/// The maths folder: `MATHS_HOME`, or `~/maths`. It is kept out of Documents and Desktop,
/// which macOS lets an app read only after asking.
pub fn home() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("MATHS_HOME") {
        return Ok(PathBuf::from(dir));
    }
    let user_home = env::var_os("HOME").context("HOME is not set; set MATHS_HOME instead")?;
    Ok(PathBuf::from(user_home).join("maths"))
}

/// Opens `data/maths.db` under [`home`], creating it and its tables on first use.
pub fn open() -> Result<Connection> {
    let dir = home()?.join("data");
    fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let path = dir.join("maths.db");
    let conn = Connection::open(&path).with_context(|| format!("opening {}", path.display()))?;
    // Several agent threads and the menu bar app use the store at once.
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.execute_batch(SCHEMA).context("creating tables")?;
    migrate(&conn).context("upgrading the store")?;
    Ok(conn)
}

/// Brings a store created by an older build up to [`STORE_VERSION`].
fn migrate(conn: &Connection) -> Result<()> {
    let version = |conn: &Connection| -> rusqlite::Result<i64> {
        conn.pragma_query_value(None, "user_version", |row| row.get(0))
    };
    if version(conn)? >= STORE_VERSION {
        return Ok(());
    }
    // Immediate, so two processes starting together cannot both add the columns.
    let tx = rusqlite::Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
    if version(&tx)? < 2 {
        tx.execute_batch(
            "ALTER TABLE subjects ADD COLUMN cover_url TEXT;
             ALTER TABLE units ADD COLUMN chapter TEXT NOT NULL DEFAULT '';
             ALTER TABLE exercises ADD COLUMN due_on TEXT;
             ALTER TABLE videos ADD COLUMN image_url TEXT;",
        )?;
    }
    if version(&tx)? < 3 {
        // What `maths setup` opens: the book file, the tutor thread and each unit's page.
        tx.execute_batch(
            "ALTER TABLE subjects ADD COLUMN book_file TEXT;
             ALTER TABLE subjects ADD COLUMN thread TEXT;
             ALTER TABLE units ADD COLUMN page INTEGER;",
        )?;
    }
    if version(&tx)? < 4 {
        // SQLite cannot change a CHECK in place, so the table is rebuilt to allow review
        // tests and to record which chapter a test covers and whether a rule made it.
        tx.execute_batch(
            "CREATE TABLE tests_new (
                 id         INTEGER PRIMARY KEY,
                 subject_id TEXT REFERENCES subjects (id),
                 title      TEXT NOT NULL,
                 kind       TEXT NOT NULL
                            CHECK (kind IN ('diagnostic', 'chapter', 'review', 'tutor', 'final')),
                 due_on     TEXT,
                 status     TEXT NOT NULL DEFAULT 'upcoming'
                            CHECK (status IN ('upcoming', 'passed', 'failed')),
                 score      TEXT,
                 taken_on   TEXT,
                 chapter    TEXT,
                 auto       INTEGER NOT NULL DEFAULT 0
             );
             INSERT INTO tests_new (id, subject_id, title, kind, due_on, status, score, taken_on)
                 SELECT id, subject_id, title, kind, due_on, status, score, taken_on FROM tests;
             DROP TABLE tests;
             ALTER TABLE tests_new RENAME TO tests;",
        )?;
    }
    if version(&tx)? < 5 {
        // The day a section was read, apart from when its exercises finish it.
        tx.execute_batch("ALTER TABLE units ADD COLUMN read_on TEXT;")?;
    }
    // Version 6 added the resources tables, which the schema above creates.
    tx.pragma_update(None, "user_version", STORE_VERSION)?;
    tx.commit()?;
    Ok(())
}

/// Today's local date, or `MATHS_TODAY` (YYYY-MM-DD) when set, for testing.
pub fn today() -> Result<NaiveDate> {
    match env::var("MATHS_TODAY") {
        Ok(text) => text
            .parse()
            .with_context(|| format!("MATHS_TODAY is not a date: {text}")),
        Err(_) => Ok(chrono::Local::now().date_naive()),
    }
}

/// Returns the subject's display name, or an error naming the valid ids.
pub fn subject_name(conn: &Connection, id: &str) -> Result<String> {
    let found: Option<String> = conn
        .query_row("SELECT name FROM subjects WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()?;
    if let Some(name) = found {
        return Ok(name);
    }
    let mut stmt = conn.prepare("SELECT id FROM subjects ORDER BY position")?;
    let ids: Vec<String> = stmt
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    bail!("no subject '{id}'; known subjects: {}", ids.join(", "))
}

/// Returns the row id of the unit with this label in this subject.
pub fn unit_id(conn: &Connection, subject: &str, label: &str) -> Result<i64> {
    subject_name(conn, subject)?;
    conn.query_row(
        "SELECT id FROM units WHERE subject_id = ?1 AND label = ?2",
        params![subject, label],
        |row| row.get(0),
    )
    .optional()?
    .with_context(|| format!("no unit '{label}' in '{subject}'; see `maths unit list {subject}`"))
}
