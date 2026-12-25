//! Brings the first Maths app's data into a new store. The old file is only read.

use std::{collections::HashMap, path::Path};

use rusqlite::{Connection, ErrorCode, OpenFlags, params, types::ValueRef};
use serde_json::{Map, Value};

use crate::{
    books,
    day::Day,
    plan,
    store::{Error, Result, Store, refuse},
};

/// The last schema the old app wrote.
const OLD_VERSION: i64 = 6;

/// Tables whose rows go across column by column: old name, new name, old columns, new columns.
const COPIES: [(&str, &str, &str, &str); 8] = [
    (
        "subjects",
        "subject",
        "id, name, book, book_file, thread, status, role, cover_url, position",
        "id, name, book, file, thread, status, role, cover, position",
    ),
    (
        "units",
        "section",
        "id, subject_id, label, title, chapter, page, status, read_on, done_on, position",
        "id, subject, label, title, chapter, page, status, read_on, done_on, position",
    ),
    (
        "exercises",
        "exercise",
        "unit_id, label, difficulty, status, updated_on, due_on",
        "section, label, difficulty, result, changed_on, due_on",
    ),
    (
        "videos",
        "video",
        "id, subject_id, unit_id, title, url, minutes, image_url, status, done_on, position",
        "id, subject, section, title, url, minutes, image, status, done_on, position",
    ),
    (
        "sessions",
        "session",
        "id, subject_id, day, minutes, kind, note",
        "id, subject, day, minutes, kind, note",
    ),
    (
        "skills",
        "skill",
        "subject_id, name, level, updated_on",
        "subject, name, level, changed_on",
    ),
    (
        "tests",
        "exam",
        "id, subject_id, chapter, title, kind, due_on, status, score, taken_on, auto",
        "id, subject, chapter, title, kind, due_on, status, score, taken_on, auto",
    ),
    (
        "courses",
        "course",
        "id, title, phase, strand, harvard, book, note, subject_id, status, position",
        "id, title, phase, strand, harvard, book, note, subject, status, position",
    ),
];

/// Tables kept word for word, as they repaired a plan tied to dates.
const RETIRED: [&str; 5] = [
    "schedule",
    "day_changes",
    "day_blocks",
    "block_shifts",
    "settings",
];

/// What came across, for the person to compare.
pub struct Report {
    pub rows: Vec<(&'static str, usize)>,
}

/// Fills `store`, which must be empty, from the old app's file.
pub fn import(store: &Store, old: &Path) -> Result<Report> {
    if !old.is_file() {
        return refuse(format!("There is no file at {}.", old.display()));
    }
    let unreadable = |error: rusqlite::Error| {
        Error::Refused(format!("{} cannot be read: {error}", old.display()))
    };
    let from = open_old(old).map_err(unreadable)?;
    let version: i64 = from
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(unreadable)?;
    let known: i64 = from
        .query_row("SELECT COUNT(*) FROM sqlite_master WHERE name IN ('units', 'schedule', 'block_shifts')", [], |row| {
            row.get(0)
        })
        .map_err(unreadable)?;
    if known != 3 || version != OLD_VERSION {
        return refuse(format!(
            "{} is not the old app's current data (version {version}, expected {OLD_VERSION}).",
            old.display()
        ));
    }
    let verdict: String = from
        .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
        .map_err(unreadable)?;
    if verdict != "ok" {
        return refuse(format!(
            "{} is damaged ({verdict}). Nothing was brought in.",
            old.display()
        ));
    }

    let mut rows = Vec::new();
    for (source, target, columns, names) in COPIES {
        rows.push((target, copy(&from, store, source, target, columns, names)?));
    }
    let [books, cites] = reading(&from, store)?;
    rows.extend([("book", books), ("cite", cites)]);
    first_needs(store)?;
    let mut retired = 0;
    for table in RETIRED {
        retired += retire(&from, store, table, &format!("SELECT * FROM {table}"))?;
    }
    // A session's block number placed it in a day's plan; the queue has no such places.
    retired += retire(
        &from,
        store,
        "sessions",
        "SELECT id, block FROM sessions WHERE block IS NOT NULL",
    )?;
    rows.push(("retired", retired));

    order(&from, store)?;
    settings(&from, store)?;
    name_first_checks(store)?;
    Ok(Report { rows })
}

/// Opens the old file for reading only, in one transaction, so the old app can keep writing
/// without this seeing half of a change.
fn open_old(old: &Path) -> rusqlite::Result<Connection> {
    let from = Connection::open_with_flags(old, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    from.busy_timeout(std::time::Duration::from_secs(5))?;
    let begun = from.execute_batch("BEGIN; SELECT * FROM sqlite_master LIMIT 1;");
    let mut log = old.as_os_str().to_owned();
    log.push("-wal");
    match begun {
        // The old app writes through a side file. When it is closed that file is gone, and SQLite
        // will not read the rest without making a new one unless told that nobody is writing.
        Err(error)
            if error.sqlite_error_code() == Some(ErrorCode::CannotOpen)
                && !Path::new(&log).exists() =>
        {
            let path = old
                .to_string_lossy()
                .replace('%', "%25")
                .replace('?', "%3f")
                .replace('#', "%23");
            let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI;
            Connection::open_with_flags(format!("file:{path}?immutable=1"), flags)
        }
        begun => begun.map(|()| from),
    }
}

fn copy(
    from: &Connection,
    store: &Store,
    source: &str,
    target: &str,
    columns: &str,
    names: &str,
) -> Result<usize> {
    let mut read = from.prepare(&format!("SELECT {columns} FROM {source}"))?;
    let width = read.column_count();
    let marks = vec!["?"; width].join(", ");
    let mut write = store
        .db
        .prepare(&format!("INSERT INTO {target} ({names}) VALUES ({marks})"))?;
    let mut rows = read.query([])?;
    let mut count = 0;
    while let Some(row) = rows.next()? {
        for column in 0..width {
            write.raw_bind_parameter(column + 1, row.get::<_, rusqlite::types::Value>(column)?)?;
        }
        write.raw_execute()?;
        count += 1;
    }
    Ok(count)
}

/// The rows of a query, each as an object of its columns.
fn objects(from: &Connection, query: &str) -> Result<Vec<Map<String, Value>>> {
    let mut read = from.prepare(query)?;
    let names: Vec<String> = read.column_names().into_iter().map(str::to_owned).collect();
    let mut rows = read.query([])?;
    let mut objects = Vec::new();
    while let Some(row) = rows.next()? {
        let mut object = Map::new();
        for (column, name) in names.iter().enumerate() {
            let value = match row.get_ref(column)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(number) => number.into(),
                ValueRef::Real(number) => number.into(),
                ValueRef::Text(text) | ValueRef::Blob(text) => String::from_utf8_lossy(text).into(),
            };
            object.insert(name.clone(), value);
        }
        objects.push(object);
    }
    Ok(objects)
}

/// Every course's books in their order, each with the departments that assign it.
fn reading(from: &Connection, store: &Store) -> Result<[usize; 2]> {
    let books = objects(
        from,
        "SELECT course_id AS course, id, kind, author, title, edition, level, role, why, url, file, chosen, plan
         FROM resources ORDER BY course_id, position, id",
    )?;
    let cites = objects(
        from,
        "SELECT resource_id AS book, university, course, url FROM resource_uses ORDER BY rowid",
    )?;
    let counts = [books.len(), cites.len()];
    let mut cited: HashMap<Value, Vec<Value>> = HashMap::new();
    for mut cite in cites {
        let book = cite.shift_remove("book").unwrap_or_default();
        cited.entry(book).or_default().push(cite.into());
    }
    let mut list = books::List::new();
    for mut book in books {
        let course = book.shift_remove("course").unwrap_or_default();
        for flag in ["chosen", "plan"] {
            book[flag] = (book[flag] == 1).into();
        }
        let cites = cited.remove(&book["id"]).unwrap_or_default();
        book.insert("cited_by".into(), cites.into());
        let course = course.as_str().unwrap_or_default();
        let kept = list
            .entry(course)
            .or_insert_with(|| Value::Array(Vec::new()));
        kept.as_array_mut()
            .expect("it was made a list")
            .push(book.into());
    }
    books::save(store, &list)?;
    Ok(counts)
}

fn retire(from: &Connection, store: &Store, table: &str, query: &str) -> Result<usize> {
    let rows = objects(from, query)?;
    for row in &rows {
        store.run(
            "INSERT INTO retired VALUES (?1, ?2)",
            params![
                table,
                serde_json::to_string(row).expect("plain values can be written")
            ],
        )?;
    }
    Ok(rows.len())
}

/// What each section of the books in this plan builds on: a first draft, for the tutors to correct.
fn first_needs(store: &Store) -> Result<()> {
    for line in include_str!("needs.txt").lines() {
        let Some((subject, sections)) = line.split_once(" | ") else {
            continue;
        };
        for (label, needs) in sections.split("; ").filter_map(|pair| pair.split_once('=')) {
            store.run(
                "UPDATE section SET needs = ?3 WHERE subject = ?1 AND label = ?2",
                [subject, label, needs],
            )?;
        }
    }
    Ok(())
}

/// The week's blocks, read from Monday on, become the agreed order. Sessions already done use
/// up their turns, so the queue starts where the old plan stood.
fn order(from: &Connection, store: &Store) -> Result<()> {
    let mut read = from.prepare(
        "SELECT weekday, subject_id, CASE kind WHEN 'tutor' THEN 'tutor' ELSE 'study' END
         FROM schedule ORDER BY weekday, block",
    )?;
    let mut pace = [0_u8; 7];
    let mut turns = Vec::new();
    let mut rows = read.query([])?;
    while let Some(row) = rows.next()? {
        let blocks = &mut pace[row.get::<_, usize>(0)? - 1];
        *blocks = (*blocks + 1).min(9);
        // A review block has no course, so it counts towards the day and not the order.
        if let Some(subject) = row.get(1)? {
            turns.push(plan::Turn {
                subject,
                kind: row.get(2)?,
            });
        }
    }
    store.set(
        "pace",
        Some(&pace.map(|blocks| blocks.to_string()).concat()),
    )?;
    if turns.is_empty() {
        return Ok(());
    }
    plan::agree(store, &turns)?;
    let done = store.all(
        "SELECT subject FROM session WHERE subject IS NOT NULL AND kind <> 'review' ORDER BY day, id",
        [],
        |row| row.get::<_, String>(0),
    )?;
    for subject in done {
        plan::take(store, &subject)?;
    }
    Ok(())
}

fn settings(from: &Connection, store: &Store) -> Result<()> {
    let mut read = from.prepare("SELECT value FROM settings WHERE key = 'schedule.ramp'")?;
    let ease: Vec<String> = read
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if let Some(start) = ease.first().filter(|text| Day::parse(text).is_some()) {
        store.set("ease", Some(start))?;
    }
    Ok(())
}

/// The old app added a check for each book's opening chapter before it knew the chapters' names.
fn name_first_checks(store: &Store) -> Result<()> {
    store.run(
        "UPDATE exam SET chapter = (SELECT chapter FROM section WHERE section.subject = exam.subject
                                    AND chapter <> '' ORDER BY position LIMIT 1)
         WHERE kind = 'chapter' AND chapter IS NULL AND subject IS NOT NULL
           AND id = (SELECT MIN(id) FROM exam e WHERE e.subject = exam.subject AND e.kind = 'chapter')
           AND NOT EXISTS (SELECT 1 FROM exam e WHERE e.subject = exam.subject AND e.kind = 'chapter' AND e.chapter IS NOT NULL)",
        [],
    )?;
    Ok(())
}
