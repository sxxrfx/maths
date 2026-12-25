//! Which blocks are planned on a date. The weekly template, or a changed day's own blocks,
//! lays out the courses in order; the blocks the ramp-up leaves out and the ones pushed
//! back hand their courses on, so every later block takes a course from further back.

use anyhow::Result;
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::model::Day;

/// How far ahead to look for a study day or a free day.
const SEARCH_DAYS: i64 = 28;

/// The Monday the ramp-up started: one block a day that week, two the next, and so on.
pub const RAMP_KEY: &str = "schedule.ramp";

/// How far back or ahead a course that moved is looked for.
const SHIFT_SEARCH_DAYS: i64 = 366;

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
    /// The day makes up the open blocks of a day moved to it, and so holds exactly the
    /// courses that day held.
    pub catch_up: bool,
}

/// The change recorded for `date`, if any.
///
/// A moved day keeps its open blocks in place; a pushed one hands them on. That tells a
/// catch-up day from one a push reached, as both name the day their blocks came from.
pub fn change(conn: &Connection, date: NaiveDate) -> Result<Option<DayChange>> {
    let change = conn
        .prepare_cached(
            "SELECT c.kind, c.other_day, c.note, EXISTS (
                 SELECT 1 FROM day_changes d JOIN day_blocks b ON b.day = d.day
                 WHERE d.kind = 'skip' AND d.other_day = c.day
                   AND (c.kind = 'skip' OR c.other_day = d.day)
                   AND NOT EXISTS (SELECT 1 FROM sessions se
                                   WHERE se.day = b.day AND se.block = b.block)
                   AND NOT EXISTS (SELECT 1 FROM block_shifts sh
                                   WHERE sh.day = b.day AND sh.block = b.block AND sh.shift > 0))
             FROM day_changes c WHERE c.day = ?1",
        )?
        .query_row([date.to_string()], |row| {
            Ok(DayChange {
                kind: row.get(0)?,
                other_day: row.get(1)?,
                note: row.get(2)?,
                catch_up: row.get(3)?,
            })
        })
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

/// The Monday the ramp-up started, if it is on.
pub fn ramp_start(conn: &Connection) -> Result<Option<NaiveDate>> {
    let start: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [RAMP_KEY],
            |row| row.get(0),
        )
        .optional()?;
    Ok(start.and_then(|text| text.parse().ok()))
}

/// The weeks the ramp-up limits: from its Monday to the Monday every block is back.
#[derive(Debug, Clone, Copy)]
struct RampSpan {
    start: NaiveDate,
    full_from: NaiveDate,
}

impl RampSpan {
    /// How many blocks a day it allows on `date`: the week's number, counting the week it
    /// started as 1. `None` outside its weeks.
    fn limit(self, date: NaiveDate) -> Option<usize> {
        if date < self.start || date >= self.full_from {
            return None;
        }
        usize::try_from((date - self.start).num_days() / 7 + 1).ok()
    }
}

/// The most blocks any day of the weekly template has.
fn template_width(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(MAX(blocks), 0) FROM (SELECT COUNT(*) AS blocks FROM schedule GROUP BY weekday)",
        [],
        |row| row.get(0),
    )?)
}

fn ramp_span(conn: &Connection) -> Result<Option<RampSpan>> {
    let Some(start) = ramp_start(conn)? else {
        return Ok(None);
    };
    let weeks = template_width(conn)?;
    if weeks < 2 {
        return Ok(None);
    }
    Ok(Some(RampSpan {
        start,
        full_from: start + Duration::weeks(weeks - 1),
    }))
}

/// Blocks the ramp-up left out before `date`. Their courses went on to later blocks.
fn ramped_out_before(conn: &Connection, span: RampSpan, date: NaiveDate) -> Result<i64> {
    let mut count = 0;
    let mut day = span.start;
    while day < date.min(span.full_from) {
        if let Some(limit) = span.limit(day) {
            count += queued_blocks(conn, day)?.len().saturating_sub(limit);
        }
        day += Duration::days(1);
    }
    Ok(i64::try_from(count)?)
}

/// Where the ramp-up stands on a day, while it still limits the plan.
#[derive(Debug, Clone, Serialize)]
pub struct Ramp {
    /// The Monday it started.
    pub from: String,
    /// The week it is in, from 1; 0 before it starts.
    pub week: i64,
    /// Weeks until every block is back: the most blocks any day has.
    pub weeks: i64,
    /// The Monday every block is back.
    pub full_from: String,
}

/// The ramp-up seen from `today`; `None` when it is off or every block is back.
pub fn ramp(conn: &Connection, today: NaiveDate) -> Result<Option<Ramp>> {
    let Some(start) = ramp_start(conn)? else {
        return Ok(None);
    };
    let weeks = template_width(conn)?;
    let full_from = start + Duration::weeks(weeks - 1);
    if weeks < 2 || today >= full_from {
        return Ok(None);
    }
    Ok(Some(Ramp {
        from: start.to_string(),
        week: if today < start {
            0
        } else {
            (today - start).num_days() / 7 + 1
        },
        weeks,
        full_from: full_from.to_string(),
    }))
}

/// A mark that moves courses along from one block on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shift {
    day: NaiveDate,
    block: i64,
    /// 1: the block was pushed back; its course and every later one wait a block.
    /// -1: the block's course was already done; it and every later block take the next one.
    by: i64,
}

impl Shift {
    /// How far it moves the course of block `block` on `date`.
    fn on(self, date: NaiveDate, block: i64) -> i64 {
        let applies = match self.day.cmp(&date) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Equal if self.by > 0 => self.block < block,
            std::cmp::Ordering::Equal => self.block <= block,
            std::cmp::Ordering::Greater => false,
        };
        if applies {
            self.by
        } else {
            0
        }
    }
}

/// The blocks planned on `date`, each with the course it holds once the courses of the
/// blocks the ramp-up leaves out and of pushed-back blocks have moved on. Those blocks are
/// left out, unless they were completed anyway.
pub fn blocks(conn: &Connection, date: NaiveDate) -> Result<Vec<PlannedBlock>> {
    let base = base_blocks(conn, date)?;
    if let Some(change) = change(conn, date)? {
        if change.kind == "skip" {
            let logged = logged(conn, date)?;
            return Ok(base
                .iter()
                .filter_map(|slot| logged.iter().find(|done| done.block == slot.block))
                .cloned()
                .collect());
        }
        if change.catch_up {
            let logged = logged(conn, date)?;
            return Ok(base
                .into_iter()
                .map(|slot| {
                    let done = logged.iter().find(|done| done.block == slot.block);
                    done.cloned().unwrap_or(slot)
                })
                .collect());
        }
    }
    let shifts = shifts_through(conn, date)?;
    let span = ramp_span(conn)?;
    let limit = span.and_then(|span| span.limit(date));
    let ramped_out = match span {
        Some(span) => ramped_out_before(conn, span, date)?,
        None => 0,
    };
    if shifts.is_empty() && ramped_out == 0 && limit.is_none() {
        return Ok(base);
    }
    let logged = logged(conn, date)?;
    let mut blocks = Vec::with_capacity(base.len());
    for (index, slot) in base.iter().enumerate() {
        // A completed block shows what was studied in it, whatever moved around it since.
        if let Some(done) = logged.iter().find(|done| done.block == slot.block) {
            blocks.push(done.clone());
            continue;
        }
        let pushed = shifts
            .iter()
            .any(|shift| shift.day == date && shift.block == slot.block && shift.by > 0);
        if pushed || limit.is_some_and(|limit| index >= limit) {
            continue;
        }
        let behind = ramped_out
            + shifts
                .iter()
                .map(|shift| shift.on(date, slot.block))
                .sum::<i64>();
        let course = course_at(conn, date, &base, index, behind)?;
        blocks.push(PlannedBlock {
            block: slot.block,
            ..course
        });
    }
    Ok(blocks)
}

/// Blocks pushed back on `date`, whose courses moved to the next block.
pub fn pushed(conn: &Connection, date: NaiveDate) -> Result<Vec<i64>> {
    let mut stmt =
        conn.prepare("SELECT block FROM block_shifts WHERE day = ?1 AND shift > 0 ORDER BY block")?;
    let blocks = stmt
        .query_map([date.to_string()], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(blocks)
}

/// What was logged in each of `date`'s blocks: the first session of each.
fn logged(conn: &Connection, date: NaiveDate) -> Result<Vec<PlannedBlock>> {
    let mut stmt = conn.prepare(
        "SELECT se.block, se.kind, se.subject_id, s.name
         FROM sessions se LEFT JOIN subjects s ON s.id = se.subject_id
         WHERE se.day = ?1 AND se.block IS NOT NULL ORDER BY se.id",
    )?;
    let mut blocks: Vec<PlannedBlock> = Vec::new();
    let rows = stmt.query_map([date.to_string()], |row| {
        Ok(PlannedBlock {
            block: row.get(0)?,
            kind: row.get(1)?,
            subject_id: row.get(2)?,
            subject_name: row.get(3)?,
        })
    })?;
    for row in rows {
        let row = row?;
        if !blocks.iter().any(|block| block.block == row.block) {
            blocks.push(row);
        }
    }
    Ok(blocks)
}

/// Every shift up to the end of `date`, in order.
fn shifts_through(conn: &Connection, date: NaiveDate) -> Result<Vec<Shift>> {
    let mut stmt = conn.prepare(
        "SELECT day, block, shift FROM block_shifts WHERE day <= ?1 ORDER BY day, block",
    )?;
    let rows = stmt
        .query_map([date.to_string()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(day, block, by)| {
            Some(Shift {
                day: day.parse().ok()?,
                block,
                by,
            })
        })
        .collect())
}

/// The course laid out `behind` blocks before `base[index]`, counting through earlier days'
/// blocks as laid out before anything moved; a negative `behind` counts forward instead.
fn course_at(
    conn: &Connection,
    date: NaiveDate,
    base: &[PlannedBlock],
    index: usize,
    behind: i64,
) -> Result<PlannedBlock> {
    let steps = usize::try_from(behind.unsigned_abs())?;
    if behind >= 0 {
        if let Some(earlier) = index.checked_sub(steps) {
            return Ok(base[earlier].clone());
        }
        let mut left = steps - index;
        for back in 1..=SHIFT_SEARCH_DAYS {
            let day = queued_blocks(conn, date - Duration::days(back))?;
            if left <= day.len() {
                return Ok(day[day.len() - left].clone());
            }
            left -= day.len();
        }
    } else {
        if let Some(later) = base.get(index + steps) {
            return Ok(later.clone());
        }
        let mut left = index + steps + 1 - base.len();
        for ahead in 1..=SHIFT_SEARCH_DAYS {
            let day = queued_blocks(conn, date + Duration::days(ahead))?;
            if left <= day.len() {
                return Ok(day[left - 1].clone());
            }
            left -= day.len();
        }
    }
    Ok(base[index].clone())
}

/// The blocks of `date` as laid out before any course moved: the weekly template, unless
/// the day was changed, when its own blocks replace the template's.
pub fn base_blocks(conn: &Connection, date: NaiveDate) -> Result<Vec<PlannedBlock>> {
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

/// The blocks `date` adds to the order later courses are counted through. A skipped day
/// still counts, so letting it go changes no other day; a catch-up day holds courses that
/// were already counted on the day they were missed.
fn queued_blocks(conn: &Connection, date: NaiveDate) -> Result<Vec<PlannedBlock>> {
    if catches_up(conn, date)? {
        return Ok(Vec::new());
    }
    base_blocks(conn, date)
}

/// Whether `date` makes up a day moved to it.
pub fn catches_up(conn: &Connection, date: NaiveDate) -> Result<bool> {
    Ok(change(conn, date)?.is_some_and(|change| change.catch_up))
}

fn query(conn: &Connection, sql: &str, key: &str) -> Result<Vec<PlannedBlock>> {
    let mut stmt = conn.prepare_cached(sql)?;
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
            // A day whose blocks were all pushed back still holds them.
            change(conn, date)?.is_none() && base_blocks(conn, date)?.is_empty()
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
