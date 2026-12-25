//! Nothing the old app kept may be lost on the way.

mod common;

use std::path::Path;

use common::Folder;
use maths::{books, record::Row};
use rusqlite::{Connection, types::Value};

/// Each list and the query that gives the same rows in the old file, with the new names.
const SAME: [(&str, &str); 8] = [
    (
        "subject",
        "SELECT id, name, book, book_file AS file, thread, status, role, cover_url AS cover, position FROM subjects",
    ),
    (
        "section",
        "SELECT id, subject_id AS subject, label, title, position, status, done_on, chapter, page, read_on FROM units",
    ),
    (
        "exercise",
        "SELECT unit_id AS section, label, difficulty, status AS result, updated_on AS changed_on, due_on FROM exercises",
    ),
    (
        "video",
        "SELECT id, subject_id AS subject, unit_id AS section, title, url, minutes, position, status, done_on, image_url AS image FROM videos",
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
        // An opening chapter's check may gain the chapter's name, so that is compared apart.
        "exam",
        "SELECT id, subject_id AS subject, title, kind, due_on, status, score, taken_on, auto FROM tests",
    ),
    (
        "course",
        "SELECT id, title, phase, strand, harvard, book, note, subject_id AS subject, status, position FROM courses",
    ),
];

/// The rows of a query as text, with their columns' names.
fn cells(db: &Connection, query: &str) -> Vec<Vec<(String, String)>> {
    let names: Vec<String> = (db.prepare(query).unwrap().column_names().iter())
        .map(ToString::to_string)
        .collect();
    let text = |value: Value| match value {
        Value::Null => String::new(),
        Value::Integer(number) => number.to_string(),
        Value::Text(text) => text,
        other => panic!("{other:?}"),
    };
    rows(db, query)
        .into_iter()
        .map(|row| {
            names
                .iter()
                .cloned()
                .zip(row.into_iter().map(text))
                .collect()
        })
        .collect()
}

fn rows(db: &Connection, query: &str) -> Vec<Vec<Value>> {
    let mut read = db.prepare(query).unwrap();
    let width = read.column_count();
    read.query_map([], |row| (0..width).map(|column| row.get(column)).collect())
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// The books as the old app would list them, with who assigns them, from the squeezed list.
fn same_books(old: &Connection, folder: &Folder) {
    let kept = books::load(&folder.store().record).unwrap();
    let mut found = Vec::new();
    let mut cited = Vec::new();
    for (course, books) in &kept {
        for book in books.as_array().unwrap() {
            let text = |value: &serde_json::Value| match value {
                serde_json::Value::Null => Value::Null,
                serde_json::Value::Bool(on) => Value::Integer((*on).into()),
                serde_json::Value::Number(number) => Value::Integer(number.as_i64().unwrap()),
                other => Value::Text(other.as_str().unwrap().into()),
            };
            let mut row = vec![Value::Text(course.clone())];
            row.extend(BOOK.split(", ").map(|field| text(&book[field])));
            found.push(row);
            for cite in book["cited_by"].as_array().unwrap() {
                let fields = [
                    &book["id"],
                    &cite["university"],
                    &cite["course"],
                    &cite["url"],
                ];
                cited.push(fields.map(text).to_vec());
            }
        }
    }
    let query = format!("SELECT course_id, {BOOK} FROM resources ORDER BY course_id, position, id");
    let order = |rows: &mut Vec<Vec<Value>>| rows.sort_by_key(|row| format!("{row:?}"));
    let mut courses = rows(old, &query);
    // Courses may come in any order; a course's own books may not.
    courses.sort_by_key(|row| format!("{:?}", row[0]));
    found.sort_by_key(|row| format!("{:?}", row[0]));
    assert_eq!(courses, found);
    let mut uses = rows(
        old,
        "SELECT resource_id, university, course, url FROM resource_uses",
    );
    order(&mut uses);
    order(&mut cited);
    assert_eq!(uses, cited);
}

const BOOK: &str = "id, kind, author, title, edition, level, role, why, url, file, chosen, plan";

fn compare(old: &Path, folder: &Folder) {
    let old = Connection::open(old).unwrap();
    same_books(&old, folder);
    let mut record = folder.store().record;
    for (list, query) in SAME {
        let mut before = cells(&old, query);
        let mut after: Vec<Vec<(String, String)>> = record
            .rows(list)
            .iter()
            .map(|row| {
                let names = before[0].iter().map(|(name, _)| name);
                names.map(|name| (name.clone(), row.get(name))).collect()
            })
            .collect();
        before.sort();
        after.sort();
        assert_eq!(before, after, "{list}");
    }
    let named = "SELECT id, chapter FROM tests WHERE chapter IS NOT NULL";
    for check in cells(&old, named) {
        let known = |exam: &&mut dyn Row| check.iter().all(|(name, cell)| exam.get(name) == *cell);
        assert!(record.rows("exam").iter().any(known), "{check:?}");
    }
    // What has no place in the new plan is kept word for word.
    let retired = books::rest(&record).unwrap()["retired"].clone();
    for (table, query) in [
        ("schedule", "SELECT * FROM schedule"),
        ("day_changes", "SELECT * FROM day_changes"),
        ("day_blocks", "SELECT * FROM day_blocks"),
        ("block_shifts", "SELECT * FROM block_shifts"),
        ("settings", "SELECT * FROM settings"),
        (
            "sessions",
            "SELECT id, block FROM sessions WHERE block IS NOT NULL",
        ),
    ] {
        let kept: Vec<Vec<Value>> = (retired[table].as_array().unwrap().iter())
            .map(|row| {
                let cells = row.as_object().unwrap().values();
                cells
                    .map(|cell| match cell {
                        serde_json::Value::Null => Value::Null,
                        serde_json::Value::Number(number) => {
                            Value::Integer(number.as_i64().unwrap())
                        }
                        other => Value::Text(other.as_str().unwrap().into()),
                    })
                    .collect()
            })
            .collect();
        assert_eq!(kept, rows(&old, query), "{table}");
    }
}

#[test]
fn every_old_row_is_in_the_new_file() {
    let folder = Folder::new();
    compare(&folder.0.join("old.db"), &folder);
}

/// The same check on real data: `MATHS_OLD=<copy of maths.db> cargo test real -- --ignored`.
#[test]
#[ignore = "needs a copy of real data"]
fn real_data_comes_across_whole() {
    let old = std::env::var("MATHS_OLD").unwrap();
    let folder = Folder::empty();
    folder.ok(&["import", &old]);
    compare(Path::new(&old), &folder);
}

#[test]
fn no_table_of_the_old_app_is_forgotten() {
    let folder = Folder::empty();
    let old = Connection::open(folder.old()).unwrap();
    let covered: String = SAME.iter().map(|(_, query)| *query).collect::<String>()
        + " schedule day_changes day_blocks block_shifts settings resources resource_uses";
    for table in rows(&old, "SELECT name FROM sqlite_master WHERE type = 'table'") {
        let Value::Text(name) = &table[0] else {
            panic!()
        };
        assert!(covered.contains(name.as_str()), "{name}");
    }
}

#[test]
fn the_plan_goes_on_where_it_stood() {
    let folder = Folder::new();
    // One round is num, geo, num with the tutor. The recorded session used the first turn.
    assert_eq!(folder.turns(), ["geo", "num", "num", "geo"]);
    assert_eq!(folder.ok(&["today"])["then"][0]["kind"], "tutor");
    let pace = folder.ok(&["pace"]);
    assert_eq!(pace["blocks"], serde_json::json!([3, 0, 1, 0, 0, 0, 0]));
    assert_eq!(pace["ease"], "2026-12-21");
    let checks = folder.ok(&["subject", "num"])["checks"].clone();
    assert_eq!(checks[0]["chapter"], "1 Whole numbers");
}

#[test]
fn other_files_are_refused_and_nothing_is_written() {
    let folder = Folder::empty();
    let junk = folder.0.join("junk.db");
    std::fs::write(
        &junk,
        "not a database, only some text that is long enough to look at",
    )
    .unwrap();
    folder.no(&["import", junk.to_str().unwrap()]);
    folder.no(&["import", "/nowhere/maths.db"]);
    Connection::open(folder.0.join("other.db"))
        .unwrap()
        .execute_batch("CREATE TABLE units (id)")
        .unwrap();
    folder.no(&["import", folder.0.join("other.db").to_str().unwrap()]);
    assert!(!folder.file().exists());
}

#[test]
fn the_old_file_is_read_whether_or_not_the_old_app_is_open() {
    let folder = Folder::empty();
    let old = folder.old();
    let app = Connection::open(&old).unwrap();
    app.execute_batch(
        "PRAGMA journal_mode = WAL; UPDATE subjects SET name = 'Open' WHERE id = 'num'",
    )
    .unwrap();
    folder.ok(&["import", old.to_str().unwrap()]);
    assert_eq!(folder.ok(&["subject", "num"])["name"], "Open");
    drop(app);
    let before = std::fs::read(&old).unwrap();
    folder.ok(&["import", old.to_str().unwrap(), "--replace"]);
    assert_eq!(folder.ok(&["subject", "num"])["name"], "Open");
    assert_eq!(std::fs::read(&old).unwrap(), before);
}

#[test]
fn data_that_is_here_is_never_overwritten_unasked() {
    let folder = Folder::new();
    folder.ok(&["log", "num", "25"]);
    let before = common::contents(&folder.file());
    let old = folder.0.join("old.db");
    folder.no(&["import", old.to_str().unwrap()]);
    assert_eq!(common::contents(&folder.file()), before);
    let kept = folder.ok(&["import", old.to_str().unwrap(), "--replace"])["kept"].clone();
    assert_eq!(common::contents(Path::new(kept.as_str().unwrap())), before);
}
