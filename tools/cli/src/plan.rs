//! Which blocks are planned on a date: the weekly template, unless the day was changed.

use anyhow::Result;
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::model::Day;

/// How far ahead to look for a study day or a free day.
const SEARCH_DAYS: i64 = 28;

#[derive(Debug, Clone, Serialize)]
pub struct PlannedBlock {
    pub block: i64,
    pub kind: String,
    pub subject_id: Option<String>,
    pub subject_name: Option<String>,
}

/// A date that departs from the weekly template.
#[derive(Debug, Clone, Serialize)]
pub struct DayChange {
    /// `skip` or `extra`.
    pub kind: String,
    /// For a move: where the blocks went (on a skip) or came from (on an extra day).
    pub other_day: Option<String>,
    pub note: String,
}

/// The change recorded for `date`, if any.
pub fn change(conn: &Connection, date: NaiveDate) -> Result<Option<DayChange>> {
    let change = conn
        .query_row(
            "SELECT kind, other_day, note FROM day_changes WHERE day = ?1",
            [date.to_string()],
            |row| {
                Ok(DayChange {
                    kind: row.get(0)?,
                    other_day: row.get(1)?,
                    note: row.get(2)?,
                })
            },
        )
        .optional()?;
    Ok(change)
}

/// The weekly template's blocks for a weekday.
pub fn template(conn: &Connection, day: Day) -> Result<Vec<PlannedBlock>> {
    query(
        conn,
        "SELECT sc.block, sc.kind, sc.subject_id, s.name
         FROM schedule sc LEFT JOIN subjects s ON s.id = sc.subject_id
         WHERE sc.weekday = ?1 ORDER BY sc.block",
        &day.number().to_string(),
    )
}

/// The blocks planned on `date`. A changed day's own blocks replace the template's.
pub fn blocks(conn: &Connection, date: NaiveDate) -> Result<Vec<PlannedBlock>> {
    if change(conn, date)?.is_none() {
        return template(conn, Day::from(date.weekday()));
    }
    query(
        conn,
        "SELECT b.block, b.kind, b.subject_id, s.name
         FROM day_blocks b LEFT JOIN subjects s ON s.id = b.subject_id
         WHERE b.day = ?1 ORDER BY b.block",
        &date.to_string(),
    )
}

fn query(conn: &Connection, sql: &str, key: &str) -> Result<Vec<PlannedBlock>> {
    let mut stmt = conn.prepare(sql)?;
    let blocks = stmt
        .query_map([key], |row| {
            Ok(PlannedBlock {
                block: row.get(0)?,
                kind: row.get(1)?,
                subject_id: row.get(2)?,
                subject_name: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(blocks)
}

pub fn has_blocks(conn: &Connection, date: NaiveDate) -> Result<bool> {
    Ok(!blocks(conn, date)?.is_empty())
}

/// The first day from `from` on that has blocks.
pub fn study_day_from(conn: &Connection, from: NaiveDate) -> Result<Option<NaiveDate>> {
    first_day(conn, from, true)
}

/// The first day from `from` on that has no blocks and was not skipped.
pub fn free_day_from(conn: &Connection, from: NaiveDate) -> Result<Option<NaiveDate>> {
    first_day(conn, from, false)
}

fn first_day(conn: &Connection, from: NaiveDate, study: bool) -> Result<Option<NaiveDate>> {
    for ahead in 0..SEARCH_DAYS {
        let date = from + Duration::days(ahead);
        let found = if study {
            has_blocks(conn, date)?
        } else {
            change(conn, date)?.is_none() && !has_blocks(conn, date)?
        };
        if found {
            return Ok(Some(date));
        }
    }
    Ok(None)
}

/// How many of `date`'s planned blocks have a session logged.
pub fn blocks_done(conn: &Connection, date: NaiveDate) -> Result<i64> {
    let mut done = 0;
    for block in blocks(conn, date)? {
        if block_done(conn, date, block.block)? {
            done += 1;
        }
    }
    Ok(done)
}

pub fn block_done(conn: &Connection, date: NaiveDate, block: i64) -> Result<bool> {
    let sessions: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sessions WHERE day = ?1 AND block = ?2",
        rusqlite::params![date.to_string(), block],
        |row| row.get(0),
    )?;
    Ok(sessions > 0)
}
