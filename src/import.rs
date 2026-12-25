//! Brings in what SQLite files hold: the first Maths app's data, and the file the first builds of
//! this one wrote. macOS's own `sqlite3` reads them, so that nothing here has to carry SQLite.

use std::{
    collections::HashMap,
    fmt::Write as _,
    fs,
    io::Write as _,
    os::unix::ffi::OsStrExt,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Map, Value};

use crate::{
    books,
    day::Day,
    plan,
    record::{Record, Turn},
    store::{Error, Result, refuse},
};

/// The last schema the old app wrote.
const OLD_VERSION: i64 = 6;
/// What the first builds of this app wrote in the header of theirs.
const FIRST_BUILD: i64 = 0x4d61_7468;

/// Tables whose rows go across column by column: old name, new name, and a query whose columns
/// have the new names.
const COPIES: [(&str, &str); 8] = [
    (
        "subject",
        "SELECT id, name, book, book_file AS file, thread, status, role, cover_url AS cover, position
         FROM subjects",
    ),
    (
        "section",
        "SELECT id, subject_id AS subject, label, title, chapter, page, status, read_on, done_on, position
         FROM units",
    ),
    (
        "exercise",
        "SELECT unit_id AS section, label, difficulty, status AS result, updated_on AS changed_on, due_on
         FROM exercises",
    ),
    (
        "video",
        "SELECT id, subject_id AS subject, unit_id AS section, title, url, minutes, image_url AS image,
         status, done_on, position FROM videos",
    ),
    (
        "session",
        "SELECT id, subject_id AS subject, day, minutes, kind, note FROM sessions",
    ),
    (
        "skill",
        "SELECT subject_id AS subject, name, level, updated_on AS changed_on FROM skills",
    ),
    (
        "exam",
        "SELECT id, subject_id AS subject, chapter, title, kind, due_on, status, score, taken_on, auto
         FROM tests",
    ),
    (
        "course",
        "SELECT id, title, phase, strand, harvard, book, note, subject_id AS subject, status, position
         FROM courses",
    ),
];

/// The same for the first builds of this app, whose names were the ones of today.
const SAME: [(&str, &str); 11] = [
    ("subject", "SELECT * FROM subject"),
    ("section", "SELECT * FROM section"),
    ("exercise", "SELECT * FROM exercise"),
    ("video", "SELECT * FROM video"),
    ("session", "SELECT * FROM session"),
    ("skill", "SELECT * FROM skill"),
    ("exam", "SELECT * FROM exam"),
    ("course", "SELECT * FROM course"),
    (
        "order",
        "SELECT subject, kind FROM rotation ORDER BY position",
    ),
    ("queue", "SELECT subject, kind FROM queue ORDER BY position"),
    ("setting", "SELECT * FROM setting"),
];

/// Tables kept word for word, as they repaired a plan tied to dates. A session's block number
/// placed it in a day's plan; the queue has no such places.
const RETIRED: [(&str, &str); 6] = [
    ("schedule", "SELECT * FROM schedule"),
    ("day_changes", "SELECT * FROM day_changes"),
    ("day_blocks", "SELECT * FROM day_blocks"),
    ("block_shifts", "SELECT * FROM block_shifts"),
    ("settings", "SELECT * FROM settings"),
    (
        "sessions",
        "SELECT id, block FROM sessions WHERE block IS NOT NULL",
    ),
];

/// The books as the old app would list them, and who assigns them.
const READING: [&str; 2] = [
    "SELECT course_id AS course, id, kind, author, title, edition, level, role, why, url, file,
     chosen, plan FROM resources ORDER BY course_id, position, id",
    "SELECT resource_id AS book, university, course, url FROM resource_uses ORDER BY rowid",
];

/// What is wrong with a file, or `ok`.
const HARM: &str = "PRAGMA quick_check(1)";

/// What came across, for the person to compare.
pub type Report = Vec<(&'static str, usize)>;

type Rows = Vec<Map<String, Value>>;

/// Makes a record from the old app's file, which is only read.
pub fn import(old: &Path) -> Result<(Record, Report)> {
    if !old.is_file() {
        return refuse(format!("There is no file at {}.", old.display()));
    }
    let name = old.display();
    let unreadable = |why: String| Error::Refused(format!("{name} cannot be read: {why}"));
    let mut log = old.as_os_str().to_owned();
    log.push("-wal");
    let read = |queries: &[&str]| {
        ask(old, "mode=ro", queries)
            // The old app writes through a side file. When it is closed that file is gone, and
            // SQLite will not read the rest without making a new one unless told that nobody is
            // writing.
            .or_else(|why| match Path::new(&log).exists() {
                true => Err(why),
                false => ask(old, "immutable=1", queries).map_err(|_| why),
            })
            .map_err(unreadable)
    };
    let known = read(&[
        "PRAGMA user_version",
        "SELECT name FROM sqlite_master WHERE name IN ('units', 'schedule', 'block_shifts')",
    ])?;
    let version = &known[0][0]["user_version"];
    if known[1].len() != 3 || *version != OLD_VERSION {
        return refuse(format!(
            "{name} is not the old app's current data (version {version}, expected {OLD_VERSION})."
        ));
    }

    let queries = [HARM].into_iter().chain(READING);
    let queries = queries.chain(COPIES.iter().chain(&RETIRED).map(|(_, query)| *query));
    let mut found = read(&queries.collect::<Vec<_>>())?.into_iter();
    let mut next = || found.next().unwrap_or_default();
    if let Some(harm) = harm(&next()) {
        return refuse(format!(
            "{name} is damaged ({harm}). Nothing was brought in."
        ));
    }
    let (books, cites) = (next(), next());
    let counts = [("book", books.len()), ("cite", cites.len())];
    let list = reading(books, cites);
    let mut record = Record::default();
    let mut report = Vec::new();
    for (name, _) in COPIES {
        let rows = next();
        copy(&mut record, name, &rows)?;
        report.push((name, rows.len()));
    }
    report.extend(counts);
    let retired: Map<String, Value> = RETIRED
        .iter()
        .map(|(table, _)| ((*table).into(), next().into()))
        .collect();
    let kept = retired.values().filter_map(Value::as_array).map(Vec::len);
    report.push(("retired", kept.sum()));
    first_needs(&mut record);
    order(&mut record, &retired);
    settings(&mut record, &retired);
    name_first_checks(&mut record);
    let rest = [("books", list), ("retired", retired)];
    let rest = rest.map(|(name, part)| (name.to_owned(), part.into()));
    books::keep(&mut record, &rest.into_iter().collect())?;
    Ok((record, report))
}

/// Makes a record from the file the first builds of this app wrote.
pub fn first_build(path: &Path) -> Result<Record> {
    // Not only for reading: if the last change was cut short, SQLite first has to take it back.
    let read = |queries: &[&str]| ask(path, "mode=rw", queries).map_err(Error::Damaged);
    if read(&["PRAGMA application_id"])?[0][0]["application_id"] != FIRST_BUILD {
        return Err(Error::Damaged("the file is not a Maths file".into()));
    }
    let queries = [
        HARM,
        "SELECT size, hex(list) AS list FROM reading",
        "SELECT source, row FROM retired ORDER BY rowid",
    ];
    let queries = queries
        .into_iter()
        .chain(SAME.iter().map(|(_, query)| *query));
    let mut found = read(&queries.collect::<Vec<_>>())?.into_iter();
    let mut next = || found.next().unwrap_or_default();
    if let Some(harm) = harm(&next()) {
        return Err(Error::Damaged(harm));
    }
    let mut record = Record::default();
    let mut rest = Map::new();
    // There the squeezed part was the reading list alone.
    if let Some(reading) = next().first() {
        let digits = reading["list"].as_str().unwrap_or_default().as_bytes();
        let digit = |byte: u8| char::from(byte).to_digit(16).unwrap_or(0) as u8;
        let squeezed = digits
            .chunks(2)
            .map(|two| digit(two[0]) << 4 | digit(two[1]));
        let size = reading["size"].as_u64().unwrap_or(0).to_le_bytes();
        record.rest = size.into_iter().chain(squeezed).collect();
        rest.insert("books".into(), books::rest(&record)?.into());
    }
    let mut retired = Map::new();
    for row in next() {
        let [source, row] = ["source", "row"].map(|name| row[name].as_str().unwrap_or_default());
        let row: Value = serde_json::from_str(row)
            .map_err(|error| Error::Damaged(format!("a row of {source}: {error}")))?;
        let rows = retired
            .entry(source)
            .or_insert_with(|| Value::Array(Vec::new()));
        rows.as_array_mut().expect("it was made a list").push(row);
    }
    rest.insert("retired".into(), retired.into());
    books::keep(&mut record, &rest)?;
    for (list, _) in SAME {
        copy(&mut record, list, &next())?;
    }
    record.sort();
    record.check()?;
    Ok(record)
}

/// Runs these queries on an SQLite file and gives the rows of each, or what `sqlite3` has against
/// it. It is one transaction, so another program can go on writing without half of a change
/// showing up here.
fn ask(file: &Path, mode: &str, queries: &[&str]) -> std::result::Result<Vec<Rows>, String> {
    const MARK: &str = "@";
    let mut link = String::from("file:");
    let file = fs::canonicalize(file).map_err(|error| error.to_string())?;
    for byte in file.as_os_str().as_bytes() {
        _ = write!(link, "%{byte:02x}");
    }
    let mut script = String::from(".timeout 5000\nBEGIN;\n");
    for query in queries {
        _ = writeln!(script, ".print {MARK}\n{query};");
    }
    let run = || {
        let mut sqlite = Command::new("/usr/bin/sqlite3")
            .args(["-init", "/dev/null", "-batch", "-bail", "-json"])
            .arg(format!("{link}?{mode}"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(mut input) = sqlite.stdin.take() {
            input.write_all(script.as_bytes())?;
        }
        sqlite.wait_with_output()
    };
    let output = run().map_err(|error| format!("sqlite3: {error}"))?;
    if !output.status.success() {
        let why = String::from_utf8_lossy(&output.stderr);
        return Err(why.trim().replace('\n', " "));
    }
    // A mark stands on a line of its own; inside JSON a line end is written as `\n`.
    let text = String::from_utf8_lossy(&output.stdout);
    let mut answers: Vec<String> = Vec::new();
    for line in text.lines() {
        match answers.last_mut() {
            _ if line == MARK => answers.push(String::new()),
            Some(answer) => answer.push_str(line),
            None => {}
        }
    }
    if answers.len() != queries.len() {
        return Err("sqlite3 stopped early".into());
    }
    answers
        .iter()
        .map(|answer| match answer.as_str() {
            "" => Ok(Vec::new()),
            answer => serde_json::from_str(answer).map_err(|error| error.to_string()),
        })
        .collect()
}

/// What is wrong with a file, if anything is.
fn harm(verdict: &Rows) -> Option<String> {
    let verdict = verdict.first().map(|row| &row["quick_check"]);
    match verdict.and_then(Value::as_str) {
        Some("ok") => None,
        verdict => Some(verdict.unwrap_or("it cannot be checked").into()),
    }
}

/// Copies rows to the list of this name.
fn copy(record: &mut Record, list: &str, rows: &Rows) -> Result<()> {
    for row in rows {
        let cells: Vec<(&str, String)> = row
            .iter()
            .map(|(name, cell)| {
                let text = match cell {
                    Value::Null => String::new(),
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                };
                (name.as_str(), text)
            })
            .collect();
        record.insert(list, &cells)?;
    }
    Ok(())
}

/// Every course's books in their order, each with the departments that assign it.
fn reading(books: Rows, cites: Rows) -> books::List {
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
    list
}

/// What each section of the books in this plan builds on: a first draft, for the tutors to correct.
fn first_needs(record: &mut Record) {
    let mut needs = HashMap::new();
    for line in include_str!("needs.txt").lines() {
        let Some((subject, sections)) = line.split_once(" | ") else {
            continue;
        };
        let pairs = sections.split("; ").filter_map(|pair| pair.split_once('='));
        needs.extend(pairs.map(|(label, needs)| ((subject, label), needs)));
    }
    for section in &mut record.sections {
        if let Some(needs) = needs.get(&(&*section.subject, &*section.label)) {
            section.needs = (*needs).into();
        }
    }
}

/// The week's blocks, read from Monday on, become the agreed order. Sessions already done use
/// up their turns, so the queue starts where the old plan stood.
fn order(record: &mut Record, retired: &Map<String, Value>) {
    let mut blocks: Vec<&Value> = retired["schedule"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    blocks.sort_by_key(|block| (block["weekday"].as_u64(), block["block"].as_i64()));
    let mut pace = [0_u8; 7];
    let mut turns = Vec::new();
    for block in blocks {
        let day = block["weekday"].as_u64().unwrap_or(1).clamp(1, 7);
        let count = &mut pace[day as usize - 1];
        *count = (*count + 1).min(9);
        // A review block has no course, so it counts towards the day and not the order.
        if let Some(subject) = block["subject_id"].as_str() {
            let kind = if block["kind"] == "tutor" {
                "tutor"
            } else {
                "study"
            };
            turns.push(Turn {
                subject: subject.into(),
                kind: kind.into(),
            });
        }
    }
    let pace = pace.map(|blocks| blocks.to_string()).concat();
    record.set("pace", Some(&pace));
    record.queue.clone_from(&turns);
    record.order = turns;
    let mut done: Vec<usize> = (0..record.sessions.len()).collect();
    done.sort_by_key(|&at| (record.sessions[at].day, record.sessions[at].id));
    for at in done {
        let session = &record.sessions[at];
        let Some(subject) = session.subject.clone().filter(|_| session.kind != "review") else {
            continue;
        };
        if let Some((place, turn)) = plan::take(record, &subject) {
            let session = &mut record.sessions[at];
            (session.took, session.took_at) = (Some(turn.kind), Some(place as i64));
        }
    }
}

fn settings(record: &mut Record, retired: &Map<String, Value>) {
    let mut settings = retired["settings"].as_array().into_iter().flatten();
    let ease = settings.find(|setting| setting["key"] == "schedule.ramp");
    let start = ease.and_then(|setting| setting["value"].as_str());
    if let Some(start) = start.filter(|text| Day::parse(text).is_some()) {
        record.set("ease", Some(start));
    }
}

/// The old app added a check for each book's opening chapter before it knew the chapters' names.
fn name_first_checks(record: &mut Record) {
    record.sort();
    for subject in &record.subjects {
        let own = |id: &Option<String>| id.as_ref() == Some(&subject.id);
        let exams = record.exams.iter_mut();
        let mut checks = exams.filter(|row| own(&row.subject) && row.kind == "chapter");
        let Some(first) = checks.next() else {
            continue;
        };
        if first.chapter.is_none() && checks.all(|row| row.chapter.is_none()) {
            let mut sections = record.sections.iter();
            let named = |row: &&crate::record::Section| {
                row.subject == subject.id && !row.chapter.is_empty()
            };
            first.chapter = sections.find(named).map(|row| row.chapter.clone());
        }
    }
}
