//! Nothing the old app kept may be lost on the way.

mod common;

use std::path::Path;

use common::Folder;
use rusqlite::{Connection, types::Value};

/// Each query is run on the old file and its partner on the new one; the rows must be equal.
const SAME: [(&str, &str); 10] = [
    (
        "SELECT id, name, book, book_file, thread, status, role, cover_url, position FROM subjects ORDER BY id",
        "SELECT id, name, book, file, thread, status, role, cover, position FROM subject ORDER BY id",
    ),
    (
        "SELECT id, subject_id, label, title, position, status, done_on, chapter, page, read_on FROM units ORDER BY id",
        "SELECT id, subject, label, title, position, status, done_on, chapter, page, read_on FROM section ORDER BY id",
    ),
    (
        "SELECT unit_id, label, difficulty, status, updated_on, due_on FROM exercises ORDER BY unit_id, label",
        "SELECT section, label, difficulty, result, changed_on, due_on FROM exercise ORDER BY section, label",
    ),
    (
        "SELECT id, subject_id, unit_id, title, url, minutes, position, status, done_on, image_url FROM videos ORDER BY id",
        "SELECT id, subject, section, title, url, minutes, position, status, done_on, image FROM video ORDER BY id",
    ),
    (
        "SELECT id, subject_id, day, minutes, kind, note FROM sessions ORDER BY id",
        "SELECT id, subject, day, minutes, kind, note FROM session ORDER BY id",
    ),
    (
        "SELECT subject_id, name, level, updated_on FROM skills ORDER BY subject_id, name",
        "SELECT subject, name, level, changed_on FROM skill ORDER BY subject, name",
    ),
    (
        // An opening chapter's check may gain the chapter's name, so that is compared apart.
        "SELECT id, subject_id, title, kind, due_on, status, score, taken_on, auto FROM tests ORDER BY id",
        "SELECT id, subject, title, kind, due_on, status, score, taken_on, auto FROM exam ORDER BY id",
    ),
    (
        "SELECT id, title, phase, strand, harvard, book, note, subject_id, status, position FROM courses ORDER BY id",
        "SELECT id, title, phase, strand, harvard, book, note, subject, status, position FROM course ORDER BY id",
    ),
    (
        "SELECT id, course_id, kind, author, title, edition, level, role, why, url, file, chosen, plan, position
         FROM resources ORDER BY id",
        "SELECT id, course, kind, author, title, edition, level, role, why, url, file, chosen, plan, position
         FROM book ORDER BY id",
    ),
    (
        "SELECT resource_id, university, course, url FROM resource_uses ORDER BY 1, 2",
        "SELECT book, university, course, url FROM (SELECT cite.book, university, cite.course, url
         FROM cite JOIN source ON source.id = cite.source) ORDER BY 1, 2",
    ),
];

fn rows(db: &Connection, query: &str) -> Vec<Vec<Value>> {
    let mut read = db.prepare(query).unwrap();
    let width = read.column_count();
    read.query_map([], |row| (0..width).map(|column| row.get(column)).collect())
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn compare(old: &Path, new: &Path) {
    let (old, new) = (
        Connection::open(old).unwrap(),
        Connection::open(new).unwrap(),
    );
    for (before, after) in SAME {
        assert_eq!(rows(&old, before), rows(&new, after), "{after}");
    }
    let named = "SELECT id, chapter FROM tests WHERE chapter IS NOT NULL ORDER BY id";
    for check in rows(&old, named) {
        assert!(rows(&new, "SELECT id, chapter FROM exam").contains(&check));
    }
    // What has no place in the new plan is kept word for word.
    let blocks = (
        "sessions",
        "SELECT id, block FROM sessions WHERE block IS NOT NULL".to_owned(),
    );
    let whole = [
        "schedule",
        "day_changes",
        "day_blocks",
        "block_shifts",
        "settings",
    ];
    for (table, query) in whole
        .map(|table| (table, format!("SELECT * FROM {table}")))
        .into_iter()
        .chain([blocks])
    {
        let kept = rows(
            &new,
            &format!("SELECT row FROM retired WHERE source = '{table}'"),
        );
        let expected = rows(&old, &query);
        assert_eq!(kept.len(), expected.len(), "{table}");
        for (kept, expected) in kept.iter().zip(expected) {
            let Value::Text(kept) = &kept[0] else {
                panic!("{table} is not text")
            };
            let kept: serde_json::Map<String, serde_json::Value> =
                serde_json::from_str(kept).unwrap();
            let cells: Vec<Value> = kept
                .values()
                .map(|cell| match cell {
                    serde_json::Value::Null => Value::Null,
                    serde_json::Value::Number(number) => Value::Integer(number.as_i64().unwrap()),
                    other => Value::Text(other.as_str().unwrap().into()),
                })
                .collect();
            assert_eq!(cells, expected, "{table}");
        }
    }
}

#[test]
fn every_old_row_is_in_the_new_file() {
    let folder = Folder::new();
    compare(&folder.0.join("old.db"), &folder.file());
}

/// The same check on real data: `MATHS_OLD=<copy of maths.db> cargo test real -- --ignored`.
#[test]
#[ignore = "needs a copy of real data"]
fn real_data_comes_across_whole() {
    let old = std::env::var("MATHS_OLD").unwrap();
    let folder = Folder::empty();
    folder.ok(&["import", &old]);
    compare(Path::new(&old), &folder.file());
}

#[test]
fn no_table_of_the_old_app_is_forgotten() {
    let folder = Folder::empty();
    let old = Connection::open(folder.old()).unwrap();
    let covered: String = SAME.iter().map(|(before, _)| *before).collect::<String>()
        + " schedule day_changes day_blocks block_shifts settings";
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
