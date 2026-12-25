//! `maths block`: push back a block that cannot be done, moving its course to the next
//! block and every later course one block along, or move every course one block earlier
//! when a block's course was already done.

use std::fmt::Write as _;

use anyhow::{bail, ensure, Context, Result};
use chrono::{Duration, NaiveDate};
use clap::Subcommand;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::{commands::Output, plan};

/// How far back `maths block list` looks.
const LIST_BACK_DAYS: i64 = 14;

#[derive(Debug, Subcommand)]
pub enum BlockCommand {
    /// A block that cannot be done: its course moves to the next block, whether later
    /// that day, the next study day or the next week, and every later course moves one
    /// block along.
    #[command(alias = "shift")]
    Push {
        /// YYYY-MM-DD, today or later.
        date: NaiveDate,
        block: i64,
    },
    /// A block whose course was already done: it takes the next course instead, and every
    /// later block takes its course one block earlier.
    Ahead {
        /// YYYY-MM-DD, today or later.
        date: NaiveDate,
        block: i64,
    },
    /// Undo a push or an ahead: the courses move back to where they were.
    Undo { date: NaiveDate, block: i64 },
    /// Blocks pushed back or moved ahead lately.
    List,
}

pub fn run(conn: &Connection, command: BlockCommand, today: NaiveDate) -> Result<Output> {
    match command {
        BlockCommand::Push { date, block } => push(conn, date, block, today),
        BlockCommand::Ahead { date, block } => ahead(conn, date, block, today),
        BlockCommand::Undo { date, block } => {
            let found: Option<i64> = conn
                .query_row(
                    "SELECT shift FROM block_shifts WHERE day = ?1 AND block = ?2",
                    params![date.to_string(), block],
                    |row| row.get(0),
                )
                .optional()?;
            found.with_context(|| {
                format!("block {block} on {date} was not pushed back or moved ahead")
            })?;
            ensure_nothing_done_after(conn, date, block, "undoing it")?;
            conn.execute(
                "DELETE FROM block_shifts WHERE day = ?1 AND block = ?2",
                params![date.to_string(), block],
            )?;
            let course = plan::blocks(conn, date)?
                .into_iter()
                .find(|planned| planned.block == block)
                .map_or_else(|| "its course".to_owned(), |planned| title(&planned));
            Ok(Output {
                text: format!(
                    "undid the change to block {block} on {date}, which now holds {course}; later courses moved back"
                ),
                json: json!({ "day": date.to_string(), "block": block, "undone": true }),
            })
        }
        BlockCommand::List => {
            let mut stmt = conn.prepare(
                "SELECT day, block, shift FROM block_shifts WHERE day >= ?1 ORDER BY day, block",
            )?;
            let rows = stmt
                .query_map(
                    [(today - Duration::days(LIST_BACK_DAYS)).to_string()],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, i64>(1)?,
                            row.get::<_, i64>(2)?,
                        ))
                    },
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut text = String::new();
            for (day, block, shift) in &rows {
                let what = if *shift > 0 {
                    "pushed back"
                } else {
                    "moved ahead"
                };
                // Writing to a String cannot fail.
                let _ = writeln!(text, "{day}  block {block} {what}");
            }
            if text.is_empty() {
                text.push_str("no blocks pushed back or moved ahead");
            }
            let list = rows
                .iter()
                .map(|(day, block, shift)| json!({ "day": day, "block": block, "shift": shift }))
                .collect();
            Ok(Output {
                text,
                json: Value::Array(list),
            })
        }
    }
}

/// The planned block a shift starts from, once it is known that moving courses from it
/// changes nothing already studied.
fn open_block(
    conn: &Connection,
    date: NaiveDate,
    block: i64,
    today: NaiveDate,
    doing: &str,
) -> Result<plan::PlannedBlock> {
    ensure!(
        date >= today,
        "{date} is in the past; catch the day up or let it go with `maths day`"
    );
    ensure!(
        !plan::catches_up(conn, date)?,
        "{date} makes up a missed day, so its courses stay put; undo that with `maths day clear {date}`"
    );
    let planned = plan::blocks(conn, date)?
        .into_iter()
        .find(|planned| planned.block == block)
        .with_context(|| format!("{date} has no block {block}"))?;
    ensure!(
        !plan::block_done(conn, date, block)?,
        "block {block} on {date} is already completed"
    );
    ensure_nothing_done_after(conn, date, block, doing)?;
    Ok(planned)
}

fn record(conn: &Connection, date: NaiveDate, block: i64, shift: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO block_shifts (day, block, shift) VALUES (?1, ?2, ?3)",
        params![date.to_string(), block, shift],
    )?;
    Ok(())
}

fn ahead(conn: &Connection, date: NaiveDate, block: i64, today: NaiveDate) -> Result<Output> {
    let planned = open_block(conn, date, block, today, "moving courses ahead")?;
    record(conn, date, block, -1)?;
    let now = plan::blocks(conn, date)?
        .into_iter()
        .find(|later| later.block == block)
        .map_or_else(|| "the next course".to_owned(), |later| title(&later));
    Ok(Output {
        text: format!(
            "{} was already done, so block {block} on {date} is {now}; every later block takes its course one block earlier",
            title(&planned)
        ),
        json: json!({ "day": date.to_string(), "block": block, "done_before": planned.subject_id }),
    })
}

fn push(conn: &Connection, date: NaiveDate, block: i64, today: NaiveDate) -> Result<Output> {
    let planned = open_block(conn, date, block, today, "pushing it back")?;
    record(conn, date, block, 1)?;

    let course = title(&planned);
    let next = next_block(conn, date, block)?;
    Ok(Output {
        text: match next {
            Some((day, number)) if day == date => format!(
                "{course} moves to block {number} today; every later block's course moves one along"
            ),
            Some((day, number)) => format!(
                "{course} moves to {day} block {number}; every later block's course moves one along"
            ),
            None => format!("{course} moves to the next block; every later course moves one along"),
        },
        json: json!({
            "day": date.to_string(), "block": block, "subject_id": planned.subject_id,
            "to": next.map(|(day, number)| json!({ "day": day.to_string(), "block": number })),
        }),
    })
}

/// The first block after `block` on `date`, or the first block of the next study day.
fn next_block(conn: &Connection, date: NaiveDate, block: i64) -> Result<Option<(NaiveDate, i64)>> {
    if let Some(later) = plan::blocks(conn, date)?
        .iter()
        .find(|planned| planned.block > block)
    {
        return Ok(Some((date, later.block)));
    }
    let Some(day) = plan::study_day_from(conn, date + Duration::days(1))? else {
        return Ok(None);
    };
    Ok(plan::blocks(conn, day)?
        .first()
        .map(|planned| (day, planned.block)))
}

/// Moving courses past a completed block would change what it was for.
fn ensure_nothing_done_after(
    conn: &Connection,
    date: NaiveDate,
    block: i64,
    doing: &str,
) -> Result<()> {
    let done: Option<(String, i64)> = conn
        .query_row(
            "SELECT day, block FROM sessions
             WHERE block IS NOT NULL AND (day > ?1 OR (day = ?1 AND block > ?2))
             ORDER BY day, block LIMIT 1",
            params![date.to_string(), block],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((day, later)) = done {
        bail!(
            "block {later} on {day} is already completed, and {doing} would change what it was for"
        );
    }
    Ok(())
}

fn title(planned: &plan::PlannedBlock) -> String {
    planned
        .subject_name
        .clone()
        .unwrap_or_else(|| "Review".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mon to Wed with blocks a, b, c every day: nine blocks in order.
    fn store() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE subjects (id TEXT PRIMARY KEY, name TEXT);
             INSERT INTO subjects VALUES ('a', 'A'), ('b', 'B'), ('c', 'C');
             CREATE TABLE schedule (weekday INTEGER, block INTEGER, subject_id TEXT, kind TEXT,
                 PRIMARY KEY (weekday, block));
             INSERT INTO schedule VALUES
                 (1, 1, 'a', 'study'), (1, 2, 'b', 'study'), (1, 3, 'c', 'study'),
                 (2, 1, 'a', 'study'), (2, 2, 'b', 'study'), (2, 3, 'c', 'study'),
                 (3, 1, 'a', 'study'), (3, 2, 'b', 'study'), (3, 3, 'c', 'study');
             CREATE TABLE day_changes (day TEXT PRIMARY KEY, kind TEXT, other_day TEXT,
                 note TEXT NOT NULL DEFAULT '');
             CREATE TABLE day_blocks (day TEXT, block INTEGER, subject_id TEXT, kind TEXT,
                 PRIMARY KEY (day, block));
             CREATE TABLE block_shifts (day TEXT, block INTEGER, shift INTEGER,
                 PRIMARY KEY (day, block));
             CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT);
             CREATE TABLE sessions (id INTEGER PRIMARY KEY, subject_id TEXT, day TEXT,
                 block INTEGER, minutes INTEGER, kind TEXT, note TEXT DEFAULT '');",
        )
        .unwrap();
        conn
    }

    const MON: &str = "2026-12-21";

    fn day(offset: i64) -> NaiveDate {
        MON.parse::<NaiveDate>().unwrap() + Duration::days(offset)
    }

    /// Each block of a day as `number:subject`.
    fn plan_of(conn: &Connection, offset: i64) -> Vec<String> {
        plan::blocks(conn, day(offset))
            .unwrap()
            .iter()
            .map(|block| {
                format!(
                    "{}:{}",
                    block.block,
                    block.subject_id.as_deref().unwrap_or("-")
                )
            })
            .collect()
    }

    #[test]
    fn a_pushed_block_moves_every_later_course_one_block_along() {
        let conn = store();
        push(&conn, day(0), 3, day(0)).unwrap();
        assert_eq!(plan_of(&conn, 0), ["1:a", "2:b"]);
        assert_eq!(plan_of(&conn, 1), ["1:c", "2:a", "3:b"]);
        assert_eq!(plan_of(&conn, 2), ["1:c", "2:a", "3:b"]);

        // Pushing again puts a second course off by one more.
        push(&conn, day(1), 1, day(1)).unwrap();
        assert_eq!(plan_of(&conn, 1), ["2:c", "3:a"]);
        assert_eq!(plan_of(&conn, 2), ["1:b", "2:c", "3:a"]);

        run(
            &conn,
            BlockCommand::Undo {
                date: day(1),
                block: 1,
            },
            day(1),
        )
        .unwrap();
        assert_eq!(plan_of(&conn, 1), ["1:c", "2:a", "3:b"]);
    }

    #[test]
    fn a_completed_block_keeps_what_was_studied_and_cannot_be_moved_past() {
        let conn = store();
        push(&conn, day(0), 2, day(0)).unwrap();
        conn.execute(
            "INSERT INTO sessions (subject_id, day, block, minutes, kind) VALUES ('b', ?1, 3, 75, 'study')",
            [day(0).to_string()],
        )
        .unwrap();
        assert_eq!(plan_of(&conn, 0), ["1:a", "3:b"]);
        assert!(push(&conn, day(0), 1, day(0)).is_err());
        assert!(push(&conn, day(0), 3, day(0)).is_err());
    }

    #[test]
    fn skipping_a_day_keeps_its_pushed_course_moving() {
        let conn = store();
        push(&conn, day(0), 3, day(0)).unwrap();
        let skip = crate::days::DayCommand::Skip {
            date: day(0),
            note: String::new(),
        };
        crate::days::run(&conn, skip, day(0)).unwrap();
        assert!(plan_of(&conn, 0).is_empty());
        assert_eq!(plan_of(&conn, 1), ["1:c", "2:a", "3:b"]);
    }

    #[test]
    fn the_ramp_up_adds_a_block_a_day_each_week_and_keeps_the_courses_in_order() {
        let conn = store();
        conn.execute(
            "INSERT INTO settings VALUES (?1, ?2)",
            params![plan::RAMP_KEY, MON],
        )
        .unwrap();
        assert_eq!(plan_of(&conn, -7), ["1:a", "2:b", "3:c"]);
        // One block a day takes the courses in the order the week lays them out.
        assert_eq!(plan_of(&conn, 0), ["1:a"]);
        assert_eq!(plan_of(&conn, 1), ["1:b"]);
        assert_eq!(plan_of(&conn, 2), ["1:c"]);
        assert_eq!(plan_of(&conn, 7), ["1:a", "2:b"]);
        assert_eq!(plan_of(&conn, 8), ["1:c", "2:a"]);
        assert_eq!(plan_of(&conn, 14), ["1:a", "2:b", "3:c"]);
        let ramp = plan::ramp(&conn, day(8)).unwrap().unwrap();
        assert_eq!((ramp.week, ramp.weeks), (2, 3));
        assert_eq!(ramp.full_from, day(14).to_string());
        assert!(plan::ramp(&conn, day(14)).unwrap().is_none());

        // A push in the first week moves the course to the next day's only block.
        push(&conn, day(0), 1, day(0)).unwrap();
        assert!(plan_of(&conn, 0).is_empty());
        assert_eq!(plan_of(&conn, 1), ["1:a"]);
        assert_eq!(plan_of(&conn, 2), ["1:b"]);
    }

    #[test]
    fn a_course_already_done_moves_every_later_course_a_block_earlier() {
        let conn = store();
        conn.execute(
            "INSERT INTO settings VALUES (?1, ?2)",
            params![plan::RAMP_KEY, MON],
        )
        .unwrap();
        ahead(&conn, day(0), 1, day(0)).unwrap();
        assert_eq!(plan_of(&conn, 0), ["1:b"]);
        assert_eq!(plan_of(&conn, 1), ["1:c"]);
        assert_eq!(plan_of(&conn, 2), ["1:a"]);
        assert_eq!(plan_of(&conn, 7), ["1:b", "2:c"]);

        run(
            &conn,
            BlockCommand::Undo {
                date: day(0),
                block: 1,
            },
            day(0),
        )
        .unwrap();
        assert_eq!(plan_of(&conn, 0), ["1:a"]);
    }

    fn day_command(conn: &Connection, command: crate::days::DayCommand) -> Result<Output> {
        crate::days::run(conn, command, day(1))
    }

    fn log(conn: &Connection, offset: i64, block: i64, subject: &str) {
        conn.execute(
            "INSERT INTO sessions (subject_id, day, block, minutes, kind) VALUES (?1, ?2, ?3, 75, 'study')",
            params![subject, day(offset).to_string(), block],
        )
        .unwrap();
    }

    fn week(conn: &Connection, from: i64) -> Vec<Vec<String>> {
        (from..from + 21)
            .map(|offset| plan_of(conn, offset))
            .collect()
    }

    /// Every way courses can have moved before a day is missed: not at all, easing in,
    /// a push, a course done before, and easing in with both.
    fn moved_stores() -> Vec<Connection> {
        let ramp = |conn: &Connection| {
            conn.execute(
                "INSERT INTO settings VALUES (?1, ?2)",
                params![plan::RAMP_KEY, MON],
            )
            .unwrap();
        };
        let (plain, ramped, pushed, done, all) = (store(), store(), store(), store(), store());
        ramp(&ramped);
        push(&pushed, day(0), 2, day(0)).unwrap();
        ahead(&done, day(0), 1, day(0)).unwrap();
        ramp(&all);
        ahead(&all, day(0), 1, day(0)).unwrap();
        push(&all, day(1), 1, day(0)).unwrap();
        vec![plain, ramped, pushed, done, all]
    }

    #[test]
    fn letting_a_missed_day_go_changes_no_other_day() {
        for conn in moved_stores() {
            // Tuesday was studied, Monday was not.
            if let Some(course) = plan::blocks(&conn, day(1)).unwrap().first() {
                log(
                    &conn,
                    1,
                    course.block,
                    course.subject_id.as_deref().unwrap(),
                );
            }
            let before = week(&conn, 1);
            let skip = crate::days::DayCommand::Skip {
                date: day(0),
                note: String::new(),
            };
            day_command(&conn, skip).unwrap();
            assert!(plan_of(&conn, 0).is_empty());
            assert_eq!(week(&conn, 1), before);
        }
    }

    #[test]
    fn catching_up_brings_the_missed_courses_and_changes_no_other_day() {
        for conn in moved_stores() {
            let missed: Vec<_> = plan::blocks(&conn, day(0))
                .unwrap()
                .into_iter()
                .map(|block| block.subject_id)
                .collect();
            let mut before = week(&conn, 1);
            let catch_up = crate::days::DayCommand::Move {
                from: day(0),
                to: day(4),
            };
            day_command(&conn, catch_up).unwrap();
            let made_up: Vec<_> = plan::blocks(&conn, day(4))
                .unwrap()
                .into_iter()
                .map(|block| block.subject_id)
                .collect();
            assert_eq!(made_up, missed);
            before[3] = plan_of(&conn, 4);
            assert_eq!(week(&conn, 1), before);
            // Its courses are not part of the order, so they cannot move along it.
            assert!(push(&conn, day(4), 1, day(1)).is_err());

            // Dropping the catch-up day leaves the other days alone too.
            before[3].clear();
            let skip = crate::days::DayCommand::Skip {
                date: day(4),
                note: String::new(),
            };
            day_command(&conn, skip).unwrap();
            assert_eq!(week(&conn, 1), before);

            let clear = crate::days::DayCommand::Clear { date: day(0) };
            day_command(&conn, clear).unwrap();
            assert!(!plan_of(&conn, 0).is_empty());
        }
    }

    #[test]
    fn pushing_a_day_still_moves_every_course_a_day_along() {
        for conn in moved_stores() {
            let before = week(&conn, 1);
            let push = crate::days::DayCommand::Push { date: day(1) };
            if before[0].is_empty() {
                continue;
            }
            day_command(&conn, push).unwrap();
            let courses = |blocks: &[String]| -> Vec<String> {
                blocks.iter().map(|block| block[2..].to_owned()).collect()
            };
            assert!(plan_of(&conn, 1).is_empty());
            assert_eq!(courses(&plan_of(&conn, 2)), courses(&before[0]));
            assert_eq!(courses(&plan_of(&conn, 3)), courses(&before[1]));
        }
    }

    #[test]
    fn a_moved_day_counts_only_the_blocks_it_showed() {
        let conn = store();
        conn.execute(
            "INSERT INTO settings VALUES (?1, ?2)",
            params![plan::RAMP_KEY, MON],
        )
        .unwrap();
        let catch_up = |from| crate::days::DayCommand::Move { from, to: day(4) };
        let moved = day_command(&conn, catch_up(day(0))).unwrap();
        assert_eq!(moved.json["blocks"], 1);

        // The only block of the day is done: the two the ramp-up left out are not to move.
        log(&conn, 1, 1, "b");
        assert!(day_command(&conn, catch_up(day(1))).is_err());
    }
}
