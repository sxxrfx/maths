//! `maths day`: skip a study day, study on a free day, or move a day's blocks.

use std::fmt::Write as _;

use anyhow::{bail, ensure, Context, Result};
use chrono::{Datelike, Duration, NaiveDate};
use clap::Subcommand;
use rusqlite::{params, Connection};
use serde_json::{json, Value};

use crate::{
    commands::Output,
    model::Day,
    plan::{self, PlannedBlock},
};

/// How far back `maths day list` looks.
const LIST_BACK_DAYS: i64 = 14;

#[derive(Debug, Subcommand)]
pub enum DayCommand {
    /// Drop a day's blocks. Blocks already completed that day stay counted.
    Skip {
        /// YYYY-MM-DD.
        date: NaiveDate,
        #[arg(long, default_value = "")]
        note: String,
    },
    /// Study on a free day, with the blocks of a weekday from the template.
    Extra {
        /// YYYY-MM-DD.
        date: NaiveDate,
        /// The weekday whose blocks to use. Defaults to the next study day's.
        #[arg(long, value_enum)]
        like: Option<Day>,
        #[arg(long, default_value = "")]
        note: String,
    },
    /// Move a day's unfinished blocks to a free day.
    Move { from: NaiveDate, to: NaiveDate },
    /// Push a day's unfinished blocks to the next day and every study day after it one
    /// day along, until a free day takes up the slack.
    #[command(alias = "shift")]
    Push {
        /// YYYY-MM-DD, today or later.
        date: NaiveDate,
    },
    /// Undo a skip, an extra day or a move.
    Clear { date: NaiveDate },
    /// Days that depart from the weekly template.
    List,
}

pub fn run(conn: &Connection, command: DayCommand, today: NaiveDate) -> Result<Output> {
    match command {
        DayCommand::Skip { date, note } => {
            ensure_not_skipped(conn, date)?;
            let blocks = plan::base_blocks(conn, date)?;
            ensure!(!blocks.is_empty(), "{date} has no blocks to skip");
            let tx = conn.unchecked_transaction()?;
            retire(&tx, date, &blocks, None, &note)?;
            tx.commit()?;
            Ok(Output {
                text: format!("skipped {date}"),
                json: json!({ "day": date.to_string(), "kind": "skip" }),
            })
        }
        DayCommand::Extra { date, like, note } => {
            ensure_free(conn, date)?;
            let like = match like {
                Some(day) => day,
                None => next_template_day(conn, date)?,
            };
            let blocks = plan::template(conn, like)?;
            ensure!(
                !blocks.is_empty(),
                "{} has no blocks in the weekly template",
                like.long_name()
            );
            let tx = conn.unchecked_transaction()?;
            tx.execute(
                "INSERT INTO day_changes (day, kind, note) VALUES (?1, 'extra', ?2)",
                params![date.to_string(), note],
            )?;
            insert_blocks(&tx, date, blocks.iter(), true)?;
            tx.commit()?;
            // The ramp-up can leave some of them out.
            let count = plan::blocks(conn, date)?.len();
            Ok(Output {
                text: format!(
                    "{date} is now a study day with {count} of {}'s blocks",
                    like.long_name()
                ),
                json: json!({
                    "day": date.to_string(), "kind": "extra", "blocks": count,
                    "like": like.short_name().to_lowercase()
                }),
            })
        }
        DayCommand::Move { from, to } => move_day(conn, from, to, today),
        DayCommand::Push { date } => push(conn, date, today),
        DayCommand::Clear { date } => {
            plan::change(conn, date)?
                .with_context(|| format!("{date} follows the weekly template already"))?;
            // A move or a push is one decision recorded on several days, so they go together.
            let cleared = linked_days(conn, date)?;
            let tx = conn.unchecked_transaction()?;
            for day in &cleared {
                tx.execute("DELETE FROM day_changes WHERE day = ?1", [day])?;
            }
            tx.commit()?;
            Ok(Output {
                text: format!("back to the weekly template: {}", cleared.join(", ")),
                json: json!({ "cleared": cleared }),
            })
        }
        DayCommand::List => list(conn, today),
    }
}

fn move_day(conn: &Connection, from: NaiveDate, to: NaiveDate, today: NaiveDate) -> Result<Output> {
    ensure!(from != to, "the two dates are the same");
    ensure!(to >= today, "{to} is in the past; pick today or later");
    ensure_not_skipped(conn, from)?;
    ensure_free(conn, to)?;
    let blocks = plan::base_blocks(conn, from)?;
    ensure!(!blocks.is_empty(), "{from} has no blocks to move");
    let left = open_blocks(conn, from)?;

    let tx = conn.unchecked_transaction()?;
    retire(&tx, from, &blocks, Some(to), "")?;
    tx.execute(
        "INSERT INTO day_changes (day, kind, other_day) VALUES (?1, 'extra', ?2)",
        params![to.to_string(), from.to_string()],
    )?;
    insert_blocks(&tx, to, left.iter(), true)?;
    tx.commit()?;
    Ok(Output {
        text: format!(
            "moved {} block{} from {from} to {to}",
            left.len(),
            if left.len() == 1 { "" } else { "s" }
        ),
        json: json!({ "from": from.to_string(), "to": to.to_string(), "blocks": left.len() }),
    })
}

/// How far ahead a push looks for the free day that ends it.
const PUSH_DAYS: i64 = 28;

/// Moves `from`'s unfinished blocks to the next day, that day's to the one after, and so
/// on until a free day takes the last set. Skipped days in between are passed over.
fn push(conn: &Connection, from: NaiveDate, today: NaiveDate) -> Result<Output> {
    ensure!(from >= today, "{from} is in the past; pick today or later");
    ensure_not_skipped(conn, from)?;
    let blocks = plan::base_blocks(conn, from)?;
    ensure!(!blocks.is_empty(), "{from} has no blocks to push");
    open_blocks(conn, from)?;
    let mut carry = unfinished(conn, from, &blocks)?;

    let handed_on: Vec<i64> = carry.iter().map(|block| block.block).collect();

    // Each day that takes blocks: what it keeps, what arrives, and the day they came from.
    let mut steps: Vec<(NaiveDate, Vec<PlannedBlock>, Vec<PlannedBlock>, NaiveDate)> = Vec::new();
    let mut source = from;
    let mut ended = false;
    for ahead in 1..=PUSH_DAYS {
        let date = from + Duration::days(ahead);
        let planned = plan::base_blocks(conn, date)?;
        // A skipped day takes nothing; the blocks go on to the day after it.
        if plan::change(conn, date)?.is_some_and(|change| change.kind == "skip") {
            continue;
        }
        let next = unfinished(conn, date, &planned)?;
        let kept = planned
            .iter()
            .filter(|block| !next.iter().any(|open| open.block == block.block))
            .cloned()
            .collect();
        steps.push((date, kept, std::mem::replace(&mut carry, next), source));
        source = date;
        if planned.is_empty() {
            ended = true;
            break;
        }
    }
    ensure!(
        ended,
        "no free day in the next {PUSH_DAYS} days to take up the slack"
    );

    let tx = conn.unchecked_transaction()?;
    let first = steps.first().map(|step| step.0);
    // Its open blocks go along, so only the completed and the pushed-back ones stay.
    let kept: Vec<PlannedBlock> = blocks
        .iter()
        .filter(|block| !handed_on.contains(&block.block))
        .cloned()
        .collect();
    retire(&tx, from, &kept, first, "")?;
    for (date, kept, arriving, source) in &steps {
        tx.execute(
            "INSERT INTO day_changes (day, kind, other_day) VALUES (?1, 'extra', ?2)
             ON CONFLICT (day) DO UPDATE SET kind = 'extra', other_day = excluded.other_day",
            params![date.to_string(), source.to_string()],
        )?;
        tx.execute("DELETE FROM day_blocks WHERE day = ?1", [date.to_string()])?;
        insert_blocks(&tx, *date, kept.iter(), false)?;
        // Completed blocks keep their numbers, since sessions refer to them.
        let after = kept.iter().map(|block| block.block).max().unwrap_or(0);
        for (number, block) in (after + 1..).zip(arriving) {
            tx.execute(
                "INSERT INTO day_blocks (day, block, subject_id, kind) VALUES (?1, ?2, ?3, ?4)",
                params![date.to_string(), number, block.subject_id, block.kind],
            )?;
        }
    }
    tx.commit()?;

    let days: Vec<String> = steps.iter().map(|step| step.0.to_string()).collect();
    let last = days.last().cloned().unwrap_or_default();
    Ok(Output {
        text: match days.len() {
            1 => format!("pushed {from} to {last}"),
            2 => format!(
                "pushed {from} and the study day after it one day along; {last} is now a study day"
            ),
            count => format!(
                "pushed {from} and the {} study days after it one day along; {last} is now a study day",
                count - 1
            ),
        },
        json: json!({ "from": from.to_string(), "days": days, "ends": last }),
    })
}

/// The blocks `date` shows that are still to do, each with the course it holds there.
fn open_blocks(conn: &Connection, date: NaiveDate) -> Result<Vec<PlannedBlock>> {
    let mut open = Vec::new();
    for block in plan::blocks(conn, date)? {
        if !plan::block_done(conn, date, block.block)? {
            open.push(block);
        }
    }
    ensure!(!open.is_empty(), "{date} has no open blocks left");
    Ok(open)
}

/// The blocks of `date` with no session logged. A pushed-back block is not among them:
/// its course has already moved on, and its place stays so the push still holds.
fn unfinished(
    conn: &Connection,
    date: NaiveDate,
    blocks: &[PlannedBlock],
) -> Result<Vec<PlannedBlock>> {
    let pushed = plan::pushed(conn, date)?;
    let mut left = Vec::new();
    for block in blocks {
        if !pushed.contains(&block.block) && !plan::block_done(conn, date, block.block)? {
            left.push(block.clone());
        }
    }
    Ok(left)
}

/// `date` and every changed day tied to it by a move or a push, in date order.
fn linked_days(conn: &Connection, date: NaiveDate) -> Result<Vec<String>> {
    let mut found = vec![date.to_string()];
    let mut next = 0;
    while let Some(day) = found.get(next).cloned() {
        next += 1;
        let mut stmt = conn.prepare(
            "SELECT other_day FROM day_changes WHERE day = ?1 AND other_day IS NOT NULL
             UNION SELECT day FROM day_changes WHERE other_day = ?1",
        )?;
        let linked = stmt
            .query_map([&day], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for other in linked {
            if !found.contains(&other) {
                found.push(other);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// A day with a change on it has to be cleared before it is changed again.
fn ensure_unchanged(conn: &Connection, date: NaiveDate) -> Result<()> {
    if let Some(change) = plan::change(conn, date)? {
        bail!(
            "{date} is already {}; undo that first with `maths day clear {date}`",
            describe(&change.kind, change.other_day.as_deref())
        );
    }
    Ok(())
}

fn ensure_free(conn: &Connection, date: NaiveDate) -> Result<()> {
    ensure_unchanged(conn, date)?;
    ensure!(
        plan::base_blocks(conn, date)?.is_empty(),
        "{date} is a study day already; pick a day with no blocks"
    );
    Ok(())
}

/// The first weekday after `date` that has blocks in the template.
fn next_template_day(conn: &Connection, date: NaiveDate) -> Result<Day> {
    for ahead in 1..=7 {
        let day = Day::from((date + Duration::days(ahead)).weekday());
        if !plan::template(conn, day)?.is_empty() {
            return Ok(day);
        }
    }
    bail!("the weekly template has no blocks; add one with `maths schedule set`")
}

/// A skipped day cannot be skipped or moved again; an extra day can.
fn ensure_not_skipped(conn: &Connection, date: NaiveDate) -> Result<()> {
    match plan::change(conn, date)? {
        Some(change) if change.kind == "skip" => ensure_unchanged(conn, date),
        _ => Ok(()),
    }
}

/// Marks `date` skipped. It keeps `blocks`, its place in the order of courses: the plan
/// shows only the completed ones, and every other day holds the course it held before.
fn retire(
    conn: &Connection,
    date: NaiveDate,
    blocks: &[PlannedBlock],
    moved_to: Option<NaiveDate>,
    note: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO day_changes (day, kind, other_day, note) VALUES (?1, 'skip', ?2, ?3)
         ON CONFLICT (day) DO UPDATE
             SET kind = 'skip', other_day = excluded.other_day, note = excluded.note",
        params![date.to_string(), moved_to.map(|day| day.to_string()), note],
    )?;
    conn.execute("DELETE FROM day_blocks WHERE day = ?1", [date.to_string()])?;
    insert_blocks(conn, date, blocks.iter(), false)
}

fn insert_blocks<'a>(
    conn: &Connection,
    date: NaiveDate,
    blocks: impl Iterator<Item = &'a PlannedBlock>,
    renumber: bool,
) -> Result<()> {
    for (number, block) in (1_i64..).zip(blocks) {
        conn.execute(
            "INSERT INTO day_blocks (day, block, subject_id, kind) VALUES (?1, ?2, ?3, ?4)",
            params![
                date.to_string(),
                if renumber { number } else { block.block },
                block.subject_id,
                block.kind
            ],
        )?;
    }
    Ok(())
}

fn describe(kind: &str, other: Option<&str>) -> String {
    match (kind, other) {
        ("skip", Some(to)) => format!("moved to {to}"),
        ("skip", None) => "skipped".to_owned(),
        (_, Some(from)) => format!("an extra day for {from}"),
        (_, None) => "an extra day".to_owned(),
    }
}

fn list(conn: &Connection, today: NaiveDate) -> Result<Output> {
    let since = today - Duration::days(LIST_BACK_DAYS);
    let mut stmt = conn.prepare(
        "SELECT day, kind, other_day, note FROM day_changes WHERE day >= ?1 ORDER BY day",
    )?;
    let mut rows = stmt.query([since.to_string()])?;
    let mut text = String::new();
    let mut list = Vec::new();
    while let Some(row) = rows.next()? {
        let (day, kind): (String, String) = (row.get(0)?, row.get(1)?);
        let other: Option<String> = row.get(2)?;
        let note: String = row.get(3)?;
        let blocks = day
            .parse::<NaiveDate>()
            .ok()
            .map(|date| plan::blocks(conn, date))
            .transpose()?
            .map_or(0, |blocks| blocks.len());
        // Writing to a String cannot fail.
        let _ = writeln!(
            text,
            "{day}  {}{}{}",
            describe(&kind, other.as_deref()),
            match blocks {
                0 => String::new(),
                1 => " · 1 block".to_owned(),
                _ => format!(" · {blocks} blocks"),
            },
            if note.is_empty() {
                String::new()
            } else {
                format!(" · {note}")
            }
        );
        list.push(json!({
            "day": day, "kind": kind, "other_day": other, "note": note, "blocks": blocks
        }));
    }
    if text.is_empty() {
        text.push_str("every day follows the weekly template");
    }
    Ok(Output {
        text,
        json: Value::Array(list),
    })
}
