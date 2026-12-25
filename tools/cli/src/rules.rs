//! Study rules kept in the store, and the tests they schedule.
//!
//! A chapter test comes a few days after the chapter's last section, so it measures
//! what stuck. Every few chapters a review test covers the subject so far.

use std::fmt::Write as _;

use anyhow::{bail, Result};
use chrono::{Duration, NaiveDate};
use clap::{Subcommand, ValueEnum};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::json;

use crate::{commands::Output, model::name, plan};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Rule {
    /// Days between finishing a chapter and its test.
    TestGap,
    /// A review test after every this many chapters; 0 for none.
    ReviewEvery,
    /// Days a test stays open after its date before it counts as overdue.
    TestWindow,
    /// 1 to schedule tests when a chapter is finished, 0 to leave it to you.
    AutoTests,
    /// How many days back an unfinished study day is still offered for making up.
    MissedDays,
}

impl Rule {
    const ALL: [Rule; 5] = [
        Rule::TestGap,
        Rule::ReviewEvery,
        Rule::TestWindow,
        Rule::AutoTests,
        Rule::MissedDays,
    ];

    fn default(self) -> i64 {
        match self {
            Rule::TestGap | Rule::ReviewEvery | Rule::TestWindow => 3,
            Rule::AutoTests => 1,
            Rule::MissedDays => 7,
        }
    }

    fn max(self) -> i64 {
        match self {
            Rule::AutoTests => 1,
            Rule::ReviewEvery => 12,
            Rule::TestGap | Rule::TestWindow | Rule::MissedDays => 30,
        }
    }

    fn meaning(self) -> &'static str {
        match self {
            Rule::TestGap => "days between finishing a chapter and its test",
            Rule::ReviewEvery => "chapters between review tests (0: none)",
            Rule::TestWindow => "days a test stays open after its date",
            Rule::AutoTests => "schedule tests when a chapter is finished (1: yes, 0: no)",
            Rule::MissedDays => "days back an unfinished day can still be made up",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Rules {
    pub test_gap: i64,
    pub review_every: i64,
    pub test_window: i64,
    pub auto_tests: bool,
    pub missed_days: i64,
}

/// The rules in force: stored values, or the defaults.
pub fn load(conn: &Connection) -> Result<Rules> {
    let get = |rule: Rule| -> Result<i64> {
        let stored: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [name(rule)],
                |row| row.get(0),
            )
            .optional()?;
        Ok(stored
            .and_then(|text| text.parse().ok())
            .unwrap_or(rule.default()))
    };
    Ok(Rules {
        test_gap: get(Rule::TestGap)?,
        review_every: get(Rule::ReviewEvery)?,
        test_window: get(Rule::TestWindow)?,
        auto_tests: get(Rule::AutoTests)? != 0,
        missed_days: get(Rule::MissedDays)?,
    })
}

#[derive(Debug, Subcommand)]
pub enum RulesCommand {
    /// Print every rule and its value.
    Show,
    /// Change a rule.
    Set {
        #[arg(value_enum)]
        rule: Rule,
        value: i64,
    },
}

pub fn run(conn: &Connection, command: RulesCommand) -> Result<Output> {
    match command {
        RulesCommand::Show => {
            let rules = load(conn)?;
            let values = [
                rules.test_gap,
                rules.review_every,
                rules.test_window,
                i64::from(rules.auto_tests),
                rules.missed_days,
            ];
            let mut text = String::new();
            for (rule, value) in Rule::ALL.into_iter().zip(values) {
                // Writing to a String cannot fail.
                let _ = writeln!(text, "{:<13} {value:<3} {}", name(rule), rule.meaning());
            }
            Ok(Output {
                text,
                json: serde_json::to_value(rules)?,
            })
        }
        RulesCommand::Set { rule, value } => {
            if !(0..=rule.max()).contains(&value) {
                bail!("{} takes 0 to {}", name(rule), rule.max());
            }
            conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                params![name(rule), value.to_string()],
            )?;
            Ok(Output {
                text: format!("{} = {value}", name(rule)),
                json: json!({ "rule": name(rule), "value": value }),
            })
        }
    }
}

/// A test the rules added or dated.
#[derive(Debug, Serialize)]
pub struct Scheduled {
    pub id: i64,
    pub title: String,
    pub due_on: String,
}

struct Chapter {
    title: String,
    /// The day its last section was finished; `None` while any section is open.
    finished: Option<NaiveDate>,
}

/// Schedules the tests the rules call for and that are not in the store yet.
///
/// Safe to run at any time: a chapter that already has its test is left alone.
pub fn sync(conn: &Connection, today: NaiveDate) -> Result<Vec<Scheduled>> {
    let rules = load(conn)?;
    let mut scheduled = Vec::new();
    if !rules.auto_tests {
        return Ok(scheduled);
    }
    let mut stmt =
        conn.prepare("SELECT id FROM subjects WHERE status = 'active' ORDER BY position")?;
    let subjects: Vec<String> = stmt
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;

    for subject in subjects {
        let mut finished_count = 0;
        for chapter in chapters(conn, &subject)? {
            let Some(finished) = chapter.finished else {
                continue;
            };
            finished_count += 1;
            let test_day = finished + Duration::days(rules.test_gap);
            if !has_test(conn, &subject, &chapter.title, "chapter")? {
                let due = study_day(conn, test_day, today)?;
                scheduled.push(chapter_test(conn, &subject, &chapter.title, due)?);
            }
            let review_due = rules.review_every > 0 && finished_count % rules.review_every == 0;
            if review_due && !has_test(conn, &subject, &chapter.title, "review")? {
                // After the chapter test, with the same gap again.
                let due = study_day(conn, test_day + Duration::days(rules.test_gap), today)?;
                let title = format!("Review test: everything up to {}", chapter.title);
                scheduled.push(add_test(
                    conn,
                    &subject,
                    &title,
                    "review",
                    &chapter.title,
                    due,
                )?);
            }
        }
    }
    Ok(scheduled)
}

/// A subject's chapters in book order. Sections with no chapter are left out.
fn chapters(conn: &Connection, subject: &str) -> Result<Vec<Chapter>> {
    let mut stmt = conn.prepare(
        "SELECT chapter, SUM(status != 'done'), MAX(done_on) FROM units
         WHERE subject_id = ?1 AND chapter != '' GROUP BY chapter ORDER BY MIN(position)",
    )?;
    let chapters = stmt
        .query_map([subject], |row| {
            let open: i64 = row.get(1)?;
            let last: Option<String> = row.get(2)?;
            Ok(Chapter {
                title: row.get(0)?,
                finished: (open == 0)
                    .then(|| last.and_then(|text| text.parse().ok()))
                    .flatten(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(chapters)
}

fn has_test(conn: &Connection, subject: &str, chapter: &str, kind: &str) -> Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM tests WHERE subject_id = ?1 AND chapter = ?2 AND kind = ?3",
        params![subject, chapter, kind],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

/// Moves the tests of a chapter that was renamed to `chapter`, so it does not get a second one.
///
/// A chapter was renamed when none of its sections are left under its old title.
pub fn follow_renamed_chapters(conn: &Connection, subject: &str, chapter: &str) -> Result<()> {
    conn.execute(
        "UPDATE tests SET
             title = CASE WHEN auto = 1 THEN REPLACE(title, chapter, ?2) ELSE title END,
             chapter = ?2
         WHERE subject_id = ?1 AND chapter <> ?2 AND chapter <> ''
           AND NOT EXISTS (SELECT 1 FROM units u
                           WHERE u.subject_id = ?1 AND u.chapter = tests.chapter)
           AND NOT EXISTS (SELECT 1 FROM tests other
                           WHERE other.subject_id = ?1 AND other.chapter = ?2
                             AND other.kind = tests.kind)",
        params![subject, chapter],
    )?;
    Ok(())
}

/// The first study day on or after `wanted` that has no other test waiting, and never before today.
///
/// One test a day keeps a buffer between tests when two subjects finish a chapter together.
fn study_day(conn: &Connection, wanted: NaiveDate, today: NaiveDate) -> Result<NaiveDate> {
    let mut day = wanted.max(today);
    for _ in 0..60 {
        let Some(found) = plan::study_day_from(conn, day)? else {
            break;
        };
        day = found;
        let taken: i64 = conn.query_row(
            "SELECT COUNT(*) FROM tests WHERE status = 'upcoming' AND due_on = ?1",
            [day.to_string()],
            |row| row.get(0),
        )?;
        if taken == 0 {
            break;
        }
        day += Duration::days(1);
    }
    Ok(day)
}

/// Dates a chapter test added by hand before the chapter was read, or adds one.
fn chapter_test(
    conn: &Connection,
    subject: &str,
    chapter: &str,
    due: NaiveDate,
) -> Result<Scheduled> {
    let waiting: Option<(i64, String)> = conn
        .query_row(
            "SELECT id, title FROM tests
             WHERE subject_id = ?1 AND kind = 'chapter' AND status = 'upcoming'
               AND chapter IS NULL AND due_on IS NULL
             ORDER BY id LIMIT 1",
            [subject],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((id, title)) = waiting else {
        return add_test(
            conn,
            subject,
            &format!("Chapter test: {chapter}"),
            "chapter",
            chapter,
            due,
        );
    };
    conn.execute(
        "UPDATE tests SET chapter = ?2, due_on = ?3 WHERE id = ?1",
        params![id, chapter, due.to_string()],
    )?;
    Ok(Scheduled {
        id,
        title,
        due_on: due.to_string(),
    })
}

fn add_test(
    conn: &Connection,
    subject: &str,
    title: &str,
    kind: &str,
    chapter: &str,
    due: NaiveDate,
) -> Result<Scheduled> {
    conn.execute(
        "INSERT INTO tests (subject_id, title, kind, due_on, chapter, auto)
         VALUES (?1, ?2, ?3, ?4, ?5, 1)",
        params![subject, title, kind, due.to_string(), chapter],
    )?;
    Ok(Scheduled {
        id: conn.last_insert_rowid(),
        title: title.to_owned(),
        due_on: due.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Connection {
        let conn = Connection::open_in_memory().expect("in-memory store");
        conn.execute_batch(
            "CREATE TABLE subjects (id TEXT PRIMARY KEY, name TEXT, status TEXT, position INTEGER);
             CREATE TABLE units (id INTEGER PRIMARY KEY, subject_id TEXT, label TEXT,
                 position INTEGER, status TEXT, done_on TEXT, chapter TEXT);
             CREATE TABLE tests (id INTEGER PRIMARY KEY, subject_id TEXT, title TEXT, kind TEXT,
                 due_on TEXT, status TEXT DEFAULT 'upcoming', chapter TEXT, auto INTEGER DEFAULT 0);
             CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT);
             CREATE TABLE schedule (weekday INTEGER, block INTEGER, subject_id TEXT, kind TEXT);
             CREATE TABLE day_changes (day TEXT PRIMARY KEY, kind TEXT, other_day TEXT, note TEXT);
             CREATE TABLE day_blocks (day TEXT, block INTEGER, subject_id TEXT, kind TEXT);
             CREATE TABLE block_shifts (day TEXT, block INTEGER, shift INTEGER);
             CREATE TABLE sessions (id INTEGER PRIMARY KEY, subject_id TEXT, day TEXT, block INTEGER,
                 minutes INTEGER, kind TEXT, note TEXT);
             INSERT INTO subjects VALUES ('la', 'Linear Algebra', 'active', 1);
             -- Monday to Friday are study days.
             INSERT INTO schedule VALUES (1, 1, 'la', 'study'), (2, 1, 'la', 'study'),
                 (3, 1, 'la', 'study'), (4, 1, 'la', 'study'), (5, 1, 'la', 'study');
             INSERT INTO units (subject_id, label, position, status, done_on, chapter) VALUES
                 ('la', '1A', 1, 'done', '2026-12-14', '1 Vector spaces'),
                 ('la', '1B', 2, 'done', '2026-12-16', '1 Vector spaces'),
                 ('la', '2A', 3, 'todo', NULL, '2 Finite-dimensional vector spaces');",
        )
        .expect("test tables");
        conn
    }

    fn day(text: &str) -> NaiveDate {
        text.parse().expect("a date")
    }

    #[test]
    fn chapter_test_waits_the_gap_and_lands_on_a_study_day() {
        let conn = store();
        // Finished Wednesday 16th; three days on is Saturday, so the test is on Monday.
        let tests = sync(&conn, day("2026-12-16")).expect("sync");
        assert_eq!(tests.len(), 1);
        assert_eq!(tests[0].title, "Chapter test: 1 Vector spaces");
        assert_eq!(tests[0].due_on, "2026-12-21");
    }

    #[test]
    fn a_day_holds_one_test() {
        let conn = store();
        conn.execute(
            "INSERT INTO tests (title, kind, due_on) VALUES ('Diagnostic', 'diagnostic', '2026-12-21')",
            [],
        )
        .expect("a test on the Monday");
        // Monday is taken, so the chapter test moves to Tuesday.
        let tests = sync(&conn, day("2026-12-16")).expect("sync");
        assert_eq!(tests[0].due_on, "2026-12-22");
    }

    #[test]
    fn a_chapter_gets_one_test_however_often_sync_runs() {
        let conn = store();
        sync(&conn, day("2026-12-16")).expect("sync");
        assert!(sync(&conn, day("2026-12-17")).expect("sync").is_empty());
    }

    #[test]
    fn a_renamed_chapter_keeps_its_test() {
        let conn = store();
        sync(&conn, day("2026-12-17")).expect("sync");
        conn.execute(
            "UPDATE units SET chapter = '1 Spaces' WHERE chapter = '1 Vector spaces'",
            [],
        )
        .expect("rename");
        follow_renamed_chapters(&conn, "la", "1 Spaces").expect("follow");
        assert!(sync(&conn, day("2026-12-17")).expect("sync").is_empty());
        let title: String = conn
            .query_row("SELECT title FROM tests", [], |row| row.get(0))
            .expect("one test");
        assert_eq!(title, "Chapter test: 1 Spaces");
    }

    #[test]
    fn a_test_added_by_hand_is_dated_instead_of_duplicated() {
        let conn = store();
        conn.execute(
            "INSERT INTO tests (subject_id, title, kind) VALUES ('la', 'Axler chapter 1', 'chapter')",
            [],
        )
        .expect("insert");
        let tests = sync(&conn, day("2026-12-16")).expect("sync");
        assert_eq!(tests[0].title, "Axler chapter 1");
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM tests", [], |row| row.get(0))
            .expect("count");
        assert_eq!(count, 1);
    }

    #[test]
    fn review_test_follows_every_nth_chapter() {
        let conn = store();
        conn.execute("INSERT INTO settings VALUES ('review-every', '1')", [])
            .expect("insert");
        let tests = sync(&conn, day("2026-12-16")).expect("sync");
        let titles: Vec<&str> = tests.iter().map(|test| test.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Chapter test: 1 Vector spaces",
                "Review test: everything up to 1 Vector spaces"
            ]
        );
        // The review comes one more gap after the chapter test: Tuesday 22nd.
        assert_eq!(tests[1].due_on, "2026-12-22");
    }

    #[test]
    fn nothing_is_scheduled_when_the_rule_is_off() {
        let conn = store();
        conn.execute("INSERT INTO settings VALUES ('auto-tests', '0')", [])
            .expect("insert");
        assert!(sync(&conn, day("2026-12-16")).expect("sync").is_empty());
    }
}
