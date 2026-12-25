//! A month grid of study days, sessions and deadlines.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection};
use serde::Serialize;

use crate::plan::{self, DayChange, PlannedBlock};

/// Six weeks, so every month fits whatever weekday it starts on.
const GRID_DAYS: i64 = 42;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

#[derive(Debug, Serialize)]
pub struct Calendar {
    /// `YYYY-MM`.
    pub month: String,
    pub title: String,
    pub days: Vec<CalendarDay>,
}

#[derive(Debug, Serialize)]
pub struct CalendarDay {
    pub date: String,
    pub day: u32,
    pub in_month: bool,
    pub today: bool,
    pub minutes: i64,
    pub planned: Vec<PlannedBlock>,
    /// Set when the day was skipped, added or moved.
    pub change: Option<DayChange>,
    /// Blocks pushed back, whose courses moved to the next block.
    pub pushed: Vec<i64>,
    pub sessions: Vec<Session>,
    pub tests: Vec<DayTest>,
    pub homework: Vec<DayHomework>,
}

#[derive(Debug, Serialize)]
pub struct Session {
    pub id: i64,
    pub subject_id: Option<String>,
    pub subject_name: Option<String>,
    pub kind: String,
    pub block: Option<i64>,
    pub minutes: i64,
    pub note: String,
}

#[derive(Debug, Serialize)]
pub struct DayTest {
    pub id: i64,
    pub title: String,
    pub subject_id: Option<String>,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct DayHomework {
    pub subject_id: String,
    pub subject_name: String,
    pub unit_label: String,
    pub open: i64,
    pub total: i64,
}

/// Parses `YYYY-MM` into the first day of that month.
pub fn parse_month(text: &str) -> Result<NaiveDate> {
    format!("{text}-01")
        .parse()
        .with_context(|| format!("'{text}' is not a month; use YYYY-MM"))
}

/// Builds the grid for the month containing `month_day`.
///
/// # Errors
///
/// Returns an error if a query fails.
pub fn build(conn: &Connection, month_day: NaiveDate, today: NaiveDate) -> Result<Calendar> {
    let first = month_day.with_day(1).expect("every month has a day 1");
    let start = first - Duration::days(i64::from(first.weekday().num_days_from_monday()));
    let end = start + Duration::days(GRID_DAYS - 1);
    let range = [start.to_string(), end.to_string()];

    let mut sessions: BTreeMap<String, Vec<Session>> = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT se.day, se.id, se.subject_id, s.name, se.kind, se.block, se.minutes, se.note
         FROM sessions se LEFT JOIN subjects s ON s.id = se.subject_id
         WHERE se.day BETWEEN ?1 AND ?2 ORDER BY se.day, se.block, se.id",
    )?;
    let mut rows = stmt.query(params![range[0], range[1]])?;
    while let Some(row) = rows.next()? {
        sessions.entry(row.get(0)?).or_default().push(Session {
            id: row.get(1)?,
            subject_id: row.get(2)?,
            subject_name: row.get(3)?,
            kind: row.get(4)?,
            block: row.get(5)?,
            minutes: row.get(6)?,
            note: row.get(7)?,
        });
    }

    let mut tests: BTreeMap<String, Vec<DayTest>> = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT due_on, id, title, subject_id, status FROM tests
         WHERE due_on BETWEEN ?1 AND ?2 ORDER BY id",
    )?;
    let mut rows = stmt.query(params![range[0], range[1]])?;
    while let Some(row) = rows.next()? {
        tests.entry(row.get(0)?).or_default().push(DayTest {
            id: row.get(1)?,
            title: row.get(2)?,
            subject_id: row.get(3)?,
            status: row.get(4)?,
        });
    }

    let mut homework: BTreeMap<String, Vec<DayHomework>> = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT e.due_on, s.id, s.name, u.label,
                COALESCE(SUM(e.status = 'assigned'), 0), COUNT(*)
         FROM exercises e
         JOIN units u ON u.id = e.unit_id
         JOIN subjects s ON s.id = u.subject_id
         WHERE e.due_on BETWEEN ?1 AND ?2
         GROUP BY e.due_on, u.id ORDER BY s.position, u.position",
    )?;
    let mut rows = stmt.query(params![range[0], range[1]])?;
    while let Some(row) = rows.next()? {
        homework.entry(row.get(0)?).or_default().push(DayHomework {
            subject_id: row.get(1)?,
            subject_name: row.get(2)?,
            unit_label: row.get(3)?,
            open: row.get(4)?,
            total: row.get(5)?,
        });
    }

    let mut days = Vec::new();
    for offset in 0..GRID_DAYS {
        let date = start + Duration::days(offset);
        let key = date.to_string();
        let sessions = sessions.remove(&key).unwrap_or_default();
        days.push(CalendarDay {
            day: date.day(),
            in_month: date.month() == first.month(),
            today: date == today,
            minutes: sessions.iter().map(|session| session.minutes).sum(),
            planned: plan::blocks(conn, date)?,
            change: plan::change(conn, date)?,
            pushed: plan::pushed(conn, date)?,
            sessions,
            tests: tests.remove(&key).unwrap_or_default(),
            homework: homework.remove(&key).unwrap_or_default(),
            date: key,
        });
    }

    Ok(Calendar {
        month: first.format("%Y-%m").to_string(),
        title: format!("{} {}", MONTHS[first.month0() as usize], first.year()),
        days,
    })
}

impl Calendar {
    /// One line per day of the month that has anything on it.
    pub fn to_text(&self) -> String {
        use std::fmt::Write as _;

        let mut out = format!("{}\n", self.title);
        for day in self.days.iter().filter(|day| day.in_month) {
            let mut parts = Vec::new();
            if day.minutes > 0 {
                parts.push(format!("studied {}", crate::dashboard::hours(day.minutes)));
            } else if !day.planned.is_empty() {
                let count = day.planned.len();
                parts.push(format!(
                    "{count} block{} planned",
                    if count == 1 { "" } else { "s" }
                ));
            }
            for test in &day.tests {
                parts.push(format!(
                    "test #{} {} ({})",
                    test.id, test.title, test.status
                ));
            }
            for item in &day.homework {
                parts.push(format!(
                    "homework {} {} ({} of {} open)",
                    item.subject_id, item.unit_label, item.open, item.total
                ));
            }
            if parts.is_empty() {
                continue;
            }
            let mark = if day.today { "*" } else { " " };
            // Writing to a String cannot fail.
            let _ = writeln!(out, "{mark} {}  {}", day.date, parts.join(" · "));
        }
        out
    }
}
