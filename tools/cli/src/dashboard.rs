//! The one view every reader shares: today's blocks, what is up next, tests, weekly totals.

use std::fmt::Write as _;

use anyhow::Result;
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::{
    db::BLOCK_MINUTES,
    model::Day,
    plan::{self, DayChange},
    rules::{self, Rules},
};

/// How many unwatched videos to surface per subject.
const VIDEOS_PER_SUBJECT: usize = 2;
/// How far back the streak count looks before giving up.
const STREAK_LOOKBACK_DAYS: i64 = 400;

#[derive(Debug, Serialize)]
pub struct Dashboard {
    pub date: String,
    pub weekday: String,
    pub blocks: Vec<Block>,
    /// Set when today was skipped, added or moved.
    pub change: Option<DayChange>,
    /// Today's blocks pushed back, whose courses moved to the next block.
    pub pushed: Vec<i64>,
    /// Where the ramp-up stands, while it still limits the plan.
    pub ramp: Option<plan::Ramp>,
    /// Set only on a day with no blocks.
    pub next_study_day: Option<String>,
    /// The first day from today on with nothing planned, for an extra or moved day.
    pub next_free_day: Option<String>,
    /// Recent study days with blocks left unfinished, oldest first.
    pub missed: Vec<MissedDay>,
    pub rules: Rules,
    pub subjects: Vec<SubjectProgress>,
    pub videos: Vec<VideoItem>,
    pub tests: Vec<TestItem>,
    /// Units with a deadline and exercises still to attempt.
    pub homework: Vec<HomeworkItem>,
    pub week: Week,
    pub streak_days: u32,
    /// The day of the first logged session. Study days before it are not missed: the plan had not started.
    pub started_on: Option<String>,
    /// Books and other material the courses being studied, or up next, still lack.
    pub resources: Vec<crate::resources::Problem>,
}

#[derive(Debug, Serialize)]
pub struct Block {
    pub block: i64,
    pub kind: String,
    pub subject_id: Option<String>,
    pub subject_name: Option<String>,
    pub done: bool,
    pub minutes_logged: i64,
    pub reading: Option<UnitRef>,
    pub exercises_open: i64,
    /// Exercises assigned for the section being read, and how many are not yet attempted.
    pub unit_exercises: i64,
    pub unit_exercises_left: i64,
    /// The earliest deadline among the section's unattempted exercises.
    pub unit_exercises_due: Option<String>,
    /// The video for this block: one watched today, else the section's, else the next in the queue.
    pub video: Option<VideoItem>,
    pub video_watched: bool,
}

#[derive(Debug, Serialize)]
pub struct MissedDay {
    pub date: String,
    pub weekday: String,
    pub planned: i64,
    pub done: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnitRef {
    pub label: String,
    pub title: String,
    /// Ticked as read, though its exercises may still be open.
    pub read: bool,
}

#[derive(Debug, Serialize)]
pub struct SubjectProgress {
    pub id: String,
    pub name: String,
    pub book: String,
    pub cover_url: Option<String>,
    pub role: String,
    pub units_done: i64,
    pub units_total: i64,
    pub current_unit: Option<UnitRef>,
    pub exercises_total: i64,
    pub exercises_unaided: i64,
    pub exercises_hint: i64,
    pub exercises_unsolved: i64,
    /// Assigned but not yet attempted.
    pub exercises_open: i64,
    /// Average tutor level over the subject's skills, 0 to 5.
    pub skill_level: Option<f64>,
    pub minutes_total: i64,
    pub minutes_week: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct VideoItem {
    pub id: i64,
    pub subject_id: String,
    pub subject_name: String,
    pub title: String,
    pub url: String,
    pub minutes: Option<i64>,
    pub unit_label: Option<String>,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct HomeworkItem {
    pub subject_id: String,
    pub subject_name: String,
    pub unit_label: String,
    pub unit_title: String,
    pub due_on: String,
    /// Negative when overdue.
    pub days_left: Option<i64>,
    pub open: i64,
    pub total: i64,
}

#[derive(Debug, Serialize)]
pub struct TestItem {
    pub id: i64,
    pub subject_id: Option<String>,
    pub subject_name: Option<String>,
    pub title: String,
    pub kind: String,
    pub due_on: Option<String>,
    /// Negative once the date has passed.
    pub days_left: Option<i64>,
    /// The chapter it covers, when a rule scheduled it or dated it.
    pub chapter: Option<String>,
    /// True when a rule added it.
    pub auto: bool,
    /// The last day it can be taken before it counts as overdue.
    pub open_until: Option<String>,
    /// `undated`, `scheduled`, `open` (its date has come) or `overdue`.
    pub state: String,
}

#[derive(Debug, Serialize)]
pub struct Week {
    pub minutes: i64,
    pub target_minutes: i64,
    pub blocks_done: i64,
    pub blocks_planned: i64,
    pub days: Vec<WeekDay>,
}

#[derive(Debug, Serialize)]
pub struct WeekDay {
    pub day: String,
    pub date: String,
    pub minutes: i64,
    pub planned: bool,
    pub today: bool,
    /// `skip` or `extra` when the day departs from the template.
    pub change: Option<String>,
}

/// Builds the dashboard for `today`.
///
/// # Errors
///
/// Returns an error if a query fails.
pub fn build(conn: &Connection, today: NaiveDate) -> Result<Dashboard> {
    let week_start = today - Duration::days(i64::from(today.weekday().num_days_from_monday()));
    let subjects = subjects(conn, week_start)?;
    let all_videos = videos(conn)?;
    let blocks = blocks(conn, today, &subjects, &all_videos)?;
    let next_study_day = if blocks.is_empty() {
        plan::study_day_from(conn, today + Duration::days(1))?
            .map(|date| Day::from(date.weekday()).long_name().to_owned())
    } else {
        None
    };
    let rules = rules::load(conn)?;

    let mut videos: Vec<VideoItem> = Vec::new();
    for subject in &subjects {
        let next = all_videos
            .iter()
            .filter(|video| video.subject_id == subject.id)
            .take(VIDEOS_PER_SUBJECT);
        videos.extend(next.cloned());
    }

    Ok(Dashboard {
        date: today.to_string(),
        weekday: Day::from(today.weekday()).long_name().to_owned(),
        blocks,
        change: plan::change(conn, today)?,
        pushed: plan::pushed(conn, today)?,
        ramp: plan::ramp(conn, today)?,
        next_study_day,
        next_free_day: plan::free_day_from(conn, today)?.map(|date| date.to_string()),
        missed: missed(conn, today, rules.missed_days)?,
        rules,
        subjects,
        videos,
        tests: tests(conn, today, rules.test_window)?,
        homework: homework(conn, today)?,
        week: week(conn, week_start, today)?,
        streak_days: streak(conn, today)?,
        started_on: first_session(conn)?.map(|day| day.to_string()),
        resources: crate::resources::build(conn)?.problems,
    })
}

fn subjects(conn: &Connection, week_start: NaiveDate) -> Result<Vec<SubjectProgress>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, book, role, cover_url FROM subjects
         WHERE status = 'active' ORDER BY position",
    )?;
    let rows: Vec<(String, String, String, String, Option<String>)> = stmt
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;

    let mut subjects = Vec::with_capacity(rows.len());
    for (id, name, book, role, cover_url) in rows {
        let (units_total, units_done): (i64, i64) = conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(status = 'done'), 0) FROM units WHERE subject_id = ?1",
            [&id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let current_unit = conn
            .query_row(
                "SELECT label, title, read_on IS NOT NULL FROM units
                 WHERE subject_id = ?1 AND status != 'done'
                 ORDER BY position LIMIT 1",
                [&id],
                |row| {
                    Ok(UnitRef {
                        label: row.get(0)?,
                        title: row.get(1)?,
                        read: row.get(2)?,
                    })
                },
            )
            .optional()?;
        let (total, unaided, hint, unsolved): (i64, i64, i64, i64) = conn.query_row(
            "SELECT COUNT(*),
                    COALESCE(SUM(e.status = 'unaided'), 0),
                    COALESCE(SUM(e.status = 'hint'), 0),
                    COALESCE(SUM(e.status = 'unsolved'), 0)
             FROM exercises e JOIN units u ON u.id = e.unit_id WHERE u.subject_id = ?1",
            [&id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?;
        let skill_level: Option<f64> = conn.query_row(
            "SELECT AVG(level) FROM skills WHERE subject_id = ?1",
            [&id],
            |row| row.get(0),
        )?;
        let (minutes_total, minutes_week): (i64, i64) = conn.query_row(
            "SELECT COALESCE(SUM(minutes), 0),
                    COALESCE(SUM(CASE WHEN day >= ?2 THEN minutes END), 0)
             FROM sessions WHERE subject_id = ?1",
            params![id, week_start.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        subjects.push(SubjectProgress {
            id,
            name,
            book,
            cover_url,
            role,
            units_done,
            units_total,
            current_unit,
            exercises_total: total,
            exercises_unaided: unaided,
            exercises_hint: hint,
            exercises_unsolved: unsolved,
            exercises_open: total - unaided - hint - unsolved,
            skill_level,
            minutes_total,
            minutes_week,
        });
    }
    Ok(subjects)
}

/// Unwatched videos of active subjects, in watching order.
fn videos(conn: &Connection) -> Result<Vec<VideoItem>> {
    let mut stmt = conn.prepare(
        "SELECT v.id, v.subject_id, s.name, v.title, v.url, v.minutes, u.label, v.image_url
         FROM videos v
         JOIN subjects s ON s.id = v.subject_id
         LEFT JOIN units u ON u.id = v.unit_id
         WHERE v.status = 'todo' AND s.status = 'active'
         ORDER BY s.position, v.position",
    )?;
    let videos = stmt
        .query_map([], video_item)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(videos)
}

/// Reads a video from columns id, subject, subject name, title, url, minutes, unit label, image.
fn video_item(row: &rusqlite::Row) -> rusqlite::Result<VideoItem> {
    let url: String = row.get(4)?;
    let image: Option<String> = row.get(7)?;
    Ok(VideoItem {
        id: row.get(0)?,
        subject_id: row.get(1)?,
        subject_name: row.get(2)?,
        title: row.get(3)?,
        thumbnail_url: image.or_else(|| youtube_thumbnail(&url)),
        url,
        minutes: row.get(5)?,
        unit_label: row.get(6)?,
    })
}

/// The latest video of a subject marked watched today.
fn watched_today(conn: &Connection, subject: &str, today: NaiveDate) -> Result<Option<VideoItem>> {
    let video = conn
        .query_row(
            "SELECT v.id, v.subject_id, s.name, v.title, v.url, v.minutes, u.label, v.image_url
             FROM videos v
             JOIN subjects s ON s.id = v.subject_id
             LEFT JOIN units u ON u.id = v.unit_id
             WHERE v.subject_id = ?1 AND v.status = 'done' AND v.done_on = ?2
             ORDER BY v.position DESC LIMIT 1",
            params![subject, today.to_string()],
            video_item,
        )
        .optional()?;
    Ok(video)
}

fn blocks(
    conn: &Connection,
    today: NaiveDate,
    subjects: &[SubjectProgress],
    videos: &[VideoItem],
) -> Result<Vec<Block>> {
    let mut blocks = Vec::new();
    for planned in plan::blocks(conn, today)? {
        let (minutes_logged, sessions): (i64, i64) = conn.query_row(
            "SELECT COALESCE(SUM(minutes), 0), COUNT(*) FROM sessions
             WHERE day = ?1 AND block = ?2",
            params![today.to_string(), planned.block],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        blocks.push(Block {
            block: planned.block,
            kind: planned.kind,
            subject_id: planned.subject_id,
            subject_name: planned.subject_name,
            done: sessions > 0,
            minutes_logged,
            reading: None,
            exercises_open: 0,
            unit_exercises: 0,
            unit_exercises_left: 0,
            unit_exercises_due: None,
            video: None,
            video_watched: false,
        });
    }
    for block in &mut blocks {
        let Some(id) = block.subject_id.as_deref() else {
            continue;
        };
        if let Some(subject) = subjects.iter().find(|subject| subject.id == id) {
            block.reading = subject.current_unit.clone();
            block.exercises_open = subject.exercises_open;
        }
        if let Some(unit) = &block.reading {
            (
                block.unit_exercises,
                block.unit_exercises_left,
                block.unit_exercises_due,
            ) = conn.query_row(
                "SELECT COUNT(*), COALESCE(SUM(e.status = 'assigned'), 0),
                        MIN(CASE WHEN e.status = 'assigned' THEN e.due_on END)
                 FROM exercises e JOIN units u ON u.id = e.unit_id
                 WHERE u.subject_id = ?1 AND u.label = ?2",
                params![id, unit.label],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?;
        }
        // A video ticked today stays on the block, so the tick can be seen and taken back.
        let watched = watched_today(conn, id, today)?;
        block.video_watched = watched.is_some();
        let label = block.reading.as_ref().map(|unit| unit.label.as_str());
        let queued = |video: &&VideoItem| video.subject_id == id;
        block.video = watched
            .or_else(|| {
                videos
                    .iter()
                    .find(|video| {
                        queued(video) && label.is_some() && video.unit_label.as_deref() == label
                    })
                    .cloned()
            })
            .or_else(|| videos.iter().find(queued).cloned());
    }
    Ok(blocks)
}

/// Study days in the last `days` days with blocks left unfinished.
///
/// Nothing before the first logged session counts: the plan had not started.
fn missed(conn: &Connection, today: NaiveDate, days: i64) -> Result<Vec<MissedDay>> {
    let Some(first) = first_session(conn)? else {
        return Ok(Vec::new());
    };
    let mut missed = Vec::new();
    for back in (1..=days).rev() {
        let date = today - Duration::days(back);
        if date < first {
            continue;
        }
        let planned = i64::try_from(plan::blocks(conn, date)?.len())?;
        let done = plan::blocks_done(conn, date)?;
        if done < planned {
            missed.push(MissedDay {
                date: date.to_string(),
                weekday: Day::from(date.weekday()).long_name().to_owned(),
                planned,
                done,
            });
        }
    }
    Ok(missed)
}

/// The day of the first logged session, if any.
fn first_session(conn: &Connection) -> Result<Option<NaiveDate>> {
    let first: Option<String> =
        conn.query_row("SELECT MIN(day) FROM sessions", [], |row| row.get(0))?;
    Ok(first.and_then(|text| text.parse::<NaiveDate>().ok()))
}

fn tests(conn: &Connection, today: NaiveDate, window: i64) -> Result<Vec<TestItem>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.subject_id, s.name, t.title, t.kind, t.due_on, t.chapter, t.auto
         FROM tests t LEFT JOIN subjects s ON s.id = t.subject_id
         WHERE t.status = 'upcoming'
         ORDER BY t.due_on IS NULL, t.due_on, t.id",
    )?;
    let tests = stmt
        .query_map([], |row| {
            let due_on: Option<String> = row.get(5)?;
            let days_left = due_on.as_deref().and_then(|text| days_until(text, today));
            let state = match days_left {
                None => "undated",
                Some(days) if days > 0 => "scheduled",
                Some(days) if days >= -window => "open",
                Some(_) => "overdue",
            };
            let open_until = due_on
                .as_deref()
                .and_then(|text| text.parse::<NaiveDate>().ok())
                .map(|due| (due + Duration::days(window)).to_string());
            Ok(TestItem {
                id: row.get(0)?,
                subject_id: row.get(1)?,
                subject_name: row.get(2)?,
                title: row.get(3)?,
                kind: row.get(4)?,
                due_on,
                days_left,
                chapter: row.get(6)?,
                auto: row.get(7)?,
                open_until,
                state: state.to_owned(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(tests)
}

/// The preview image YouTube serves for a watch link, if `url` is one.
pub fn youtube_thumbnail(url: &str) -> Option<String> {
    let rest = url
        .split_once("youtube.com/watch?")
        .and_then(|(_, query)| query.split('&').find_map(|pair| pair.strip_prefix("v=")))
        .or_else(|| url.split_once("youtu.be/").map(|(_, rest)| rest))?;
    let id: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    (!id.is_empty()).then(|| format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"))
}

fn days_until(due_on: &str, today: NaiveDate) -> Option<i64> {
    due_on
        .parse::<NaiveDate>()
        .ok()
        .map(|due| (due - today).num_days())
}

fn homework(conn: &Connection, today: NaiveDate) -> Result<Vec<HomeworkItem>> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.name, u.label, u.title, e.due_on,
                COALESCE(SUM(e.status = 'assigned'), 0) AS open, COUNT(*)
         FROM exercises e
         JOIN units u ON u.id = e.unit_id
         JOIN subjects s ON s.id = u.subject_id
         WHERE e.due_on IS NOT NULL AND s.status = 'active'
         GROUP BY u.id, e.due_on HAVING open > 0
         ORDER BY e.due_on, s.position, u.position",
    )?;
    let homework = stmt
        .query_map([], |row| {
            let due_on: String = row.get(4)?;
            Ok(HomeworkItem {
                subject_id: row.get(0)?,
                subject_name: row.get(1)?,
                unit_label: row.get(2)?,
                unit_title: row.get(3)?,
                days_left: days_until(&due_on, today),
                due_on,
                open: row.get(5)?,
                total: row.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(homework)
}

fn week(conn: &Connection, week_start: NaiveDate, today: NaiveDate) -> Result<Week> {
    let week_end = week_start + Duration::days(6);
    let range = params![week_start.to_string(), week_end.to_string()];
    let minutes: i64 = conn.query_row(
        "SELECT COALESCE(SUM(minutes), 0) FROM sessions WHERE day BETWEEN ?1 AND ?2",
        range,
        |row| row.get(0),
    )?;
    let blocks_done: i64 = conn.query_row(
        "SELECT COUNT(*) FROM (SELECT DISTINCT day, block FROM sessions
          WHERE day BETWEEN ?1 AND ?2 AND block IS NOT NULL)",
        range,
        |row| row.get(0),
    )?;
    let mut blocks_planned = 0;

    let mut days = Vec::with_capacity(7);
    for (offset, day) in (0_i64..).zip(Day::ALL) {
        let date = week_start + Duration::days(offset);
        let minutes: i64 = conn.query_row(
            "SELECT COALESCE(SUM(minutes), 0) FROM sessions WHERE day = ?1",
            [date.to_string()],
            |row| row.get(0),
        )?;
        let planned = i64::try_from(plan::blocks(conn, date)?.len())?;
        blocks_planned += planned;
        days.push(WeekDay {
            day: day.short_name().to_owned(),
            date: date.to_string(),
            minutes,
            planned: planned > 0,
            today: date == today,
            change: plan::change(conn, date)?.map(|change| change.kind),
        });
    }
    Ok(Week {
        minutes,
        target_minutes: blocks_planned * BLOCK_MINUTES,
        blocks_done,
        blocks_planned,
        days,
    })
}

/// Counts study days in a row, ending today or on the last planned day.
///
/// Unplanned days neither extend nor break the streak, and neither does today
/// while it is still unstudied.
fn streak(conn: &Connection, today: NaiveDate) -> Result<u32> {
    let mut streak = 0;
    for back in 0..STREAK_LOOKBACK_DAYS {
        let date = today - Duration::days(back);
        let studied: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sessions WHERE day = ?1",
            [date.to_string()],
            |row| row.get(0),
        )?;
        if studied > 0 {
            streak += 1;
        } else if back > 0 && plan::has_blocks(conn, date)? {
            break;
        }
    }
    Ok(streak)
}

/// Formats minutes as `3h 20m`.
pub fn hours(minutes: i64) -> String {
    format!("{}h {:02}m", minutes / 60, minutes % 60)
}

impl Dashboard {
    /// Plain-text rendering for terminals and agents that don't want JSON.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        // Writing to a String cannot fail.
        let _ = self.write_text(&mut out);
        out
    }

    fn write_text(&self, out: &mut String) -> std::fmt::Result {
        writeln!(out, "{} {}", self.weekday, self.date)?;
        writeln!(
            out,
            "Week: {} of {} · {}/{} blocks · streak {} day{}",
            hours(self.week.minutes),
            hours(self.week.target_minutes),
            self.week.blocks_done,
            self.week.blocks_planned,
            self.streak_days,
            if self.streak_days == 1 { "" } else { "s" }
        )?;
        if let Some(ramp) = &self.ramp {
            if ramp.week > 0 {
                writeln!(
                    out,
                    "Easing in: week {} of {}, {} block{} a day; all {} from {}",
                    ramp.week,
                    ramp.weeks,
                    ramp.week,
                    if ramp.week == 1 { "" } else { "s" },
                    ramp.weeks,
                    ramp.full_from
                )?;
            }
        }

        writeln!(out, "\nBlocks today")?;
        if self.blocks.is_empty() {
            let next = self.next_study_day.as_deref().unwrap_or("none scheduled");
            writeln!(out, "  none (next study day: {next})")?;
        }
        for block in &self.pushed {
            writeln!(out, "  [>] {block} pushed back to the next block")?;
        }
        for block in &self.blocks {
            let mark = if block.done { "x" } else { " " };
            let subject = block.subject_name.as_deref().unwrap_or("Review");
            write!(
                out,
                "  [{mark}] {} {:<6} {subject}",
                block.block, block.kind
            )?;
            if let Some(unit) = &block.reading {
                write!(out, " · read {} {}", unit.label, unit.title)?;
            }
            if block.exercises_open > 0 {
                write!(out, " · {} exercises open", block.exercises_open)?;
            }
            writeln!(out)?;
        }

        writeln!(out, "\nSubjects")?;
        for subject in &self.subjects {
            let next = subject.current_unit.as_ref().map_or_else(
                || "finished".to_owned(),
                |unit| format!("next {}", unit.label),
            );
            let level = subject
                .skill_level
                .map_or_else(|| "–".to_owned(), |level| format!("{level:.1}/5"));
            writeln!(
                out,
                "  {:<8} {:<30} {}/{} units · {next} · exercises {}/{} unaided, {} open · level {level} · {}",
                subject.id,
                subject.name,
                subject.units_done,
                subject.units_total,
                subject.exercises_unaided,
                subject.exercises_total,
                subject.exercises_open,
                hours(subject.minutes_total)
            )?;
        }

        writeln!(out, "\nVideos up next")?;
        for video in &self.videos {
            writeln!(
                out,
                "  #{} [{}] {} · {}",
                video.id, video.subject_id, video.title, video.url
            )?;
        }

        writeln!(out, "\nUpcoming tests")?;
        for test in &self.tests {
            let due = match (&test.due_on, test.days_left, &test.open_until) {
                (Some(date), _, Some(until)) if test.state == "open" => {
                    format!("due {date} (open, take it by {until})")
                }
                (Some(date), Some(days), _) => format!("due {date} ({})", relative(days)),
                _ => "no date".to_owned(),
            };
            let subject = test.subject_id.as_deref().unwrap_or("general");
            writeln!(
                out,
                "  #{} [{subject}] {} ({}) · {due}",
                test.id, test.title, test.kind
            )?;
        }

        writeln!(out, "\nHomework due")?;
        for item in &self.homework {
            let days = item
                .days_left
                .map_or_else(String::new, |days| format!(" ({})", relative(days)));
            writeln!(
                out,
                "  [{}] {} {} · due {}{days} · {} of {} open",
                item.subject_id,
                item.unit_label,
                item.unit_title,
                item.due_on,
                item.open,
                item.total
            )?;
        }

        if !self.resources.is_empty() {
            writeln!(out, "\nResources to get")?;
            for problem in &self.resources {
                writeln!(
                    out,
                    "  {} [{}] {} · {}",
                    if problem.level == "missing" { "!" } else { "-" },
                    problem.course_id,
                    problem.text,
                    problem.fix
                )?;
            }
        }
        Ok(())
    }
}

/// `today`, `tomorrow`, `in 3 days`, `2 days late`.
fn relative(days: i64) -> String {
    match days {
        0 => "today".to_owned(),
        1 => "tomorrow".to_owned(),
        -1 => "1 day late".to_owned(),
        days if days < 0 => format!("{} days late", -days),
        days => format!("in {days} days"),
    }
}
