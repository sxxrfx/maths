//! Subcommand definitions and their handlers.

use std::fmt::Write as _;

use anyhow::{bail, ensure, Context, Result};
use chrono::{Datelike, Duration, NaiveDate};
use clap::{Args, Subcommand};
use rusqlite::{params, Connection};
use serde_json::{json, Value};

use crate::{
    db::{self, BLOCK_MINUTES},
    edit::{self, Place},
    model::{
        name, Day, Difficulty, ExerciseResult, Role, SessionKind, SubjectStatus, TestKind,
        TestOutcome,
    },
    plan, rules,
};

/// The word used in place of a subject id for a review block.
const REVIEW: &str = "review";

/// What a command reports: text for people, JSON for agents and the app.
#[derive(Debug)]
pub struct Output {
    pub text: String,
    pub json: Value,
}

impl Output {
    pub(crate) fn new(text: String, json: Value) -> Self {
        Self { text, json }
    }
}

#[derive(Debug, Args)]
pub struct LogArgs {
    /// Subject id, or `review` for a review block.
    subject: String,
    /// Minutes studied.
    #[arg(default_value_t = BLOCK_MINUTES, value_parser = clap::value_parser!(i64).range(1..=600))]
    minutes: i64,
    /// Which of today's blocks this was (1, 2 or 3).
    #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
    block: Option<i64>,
    /// `tutor` for a Socratic session; review blocks are always `review`.
    #[arg(long, value_enum, default_value_t = SessionKind::Study)]
    kind: SessionKind,
    #[arg(long, default_value = "")]
    note: String,
    /// Day studied, YYYY-MM-DD. Defaults to today.
    #[arg(long)]
    day: Option<NaiveDate>,
}

#[derive(Debug, Subcommand)]
pub enum SubjectCommand {
    /// Add a subject.
    Add {
        /// Short id used in every other command, e.g. `la`.
        id: String,
        name: String,
        #[arg(long, default_value = "")]
        book: String,
        #[arg(long, value_enum, default_value_t = Role::Main)]
        role: Role,
        #[arg(long, value_enum, default_value_t = SubjectStatus::Active)]
        status: SubjectStatus,
    },
    /// List all subjects.
    List,
    /// Mark a subject active, queued or done.
    Status {
        id: String,
        #[arg(value_enum)]
        status: SubjectStatus,
    },
    /// Set the book cover image shown in the app. Omit the link to clear it.
    Cover { id: String, url: Option<String> },
    /// Set where the book is: a file path or a web link. `maths setup` opens it. Omit to clear.
    Book { id: String, file: Option<String> },
    /// Set the T3 Code tutor thread for the subject, from the thread's link. Omit to clear.
    Thread { id: String, link: Option<String> },
    /// Change a subject's name, book title or weight. Only the options given are changed.
    Update {
        id: String,
        #[arg(long)]
        name: Option<String>,
        /// The book as the app names it, e.g. `Velleman, How to Prove It (3rd ed.)`.
        #[arg(long)]
        book_title: Option<String>,
        #[arg(long, value_enum)]
        role: Option<Role>,
    },
    /// Move a subject in the order the app lists them.
    Move {
        id: String,
        #[command(flatten)]
        place: Place,
    },
    /// Delete a subject with its sections, exercises, videos, tests, skills and blocks.
    Remove {
        id: String,
        /// Delete its logged sessions too.
        #[arg(long)]
        force: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum UnitCommand {
    /// Add a chapter or section to the end of a subject.
    Add {
        subject: String,
        /// Section number as printed in the book, e.g. `3B`.
        label: String,
        title: String,
        /// Chapter or part the unit belongs to.
        #[arg(long, default_value = "")]
        chapter: String,
    },
    /// List a subject's units with their exercise counts.
    List { subject: String },
    /// Mark a unit as in progress.
    Start { subject: String, label: String },
    /// Tick a unit as read. It stays open until its exercises finish it.
    Read {
        subject: String,
        label: String,
        /// Take the tick back.
        #[arg(long)]
        undo: bool,
    },
    /// Mark a unit as finished.
    Done { subject: String, label: String },
    /// Put a unit back to not started.
    Todo { subject: String, label: String },
    /// Set the page of the book file a unit starts on, as the PDF viewer counts pages.
    Page {
        subject: String,
        label: String,
        /// Omit to clear the page.
        #[arg(value_parser = clap::value_parser!(i64).range(1..))]
        page: Option<i64>,
    },
    /// Change a unit's label, title or chapter. Only the options given are changed.
    Update {
        subject: String,
        label: String,
        /// The new label, e.g. `3B`.
        #[arg(long = "label", value_name = "LABEL")]
        new_label: Option<String>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        chapter: Option<String>,
    },
    /// Move a unit in the order the subject is studied.
    Move {
        subject: String,
        label: String,
        #[command(flatten)]
        place: Place,
    },
    /// Delete a unit and its exercises. Its videos stay, linked to no unit.
    Remove {
        subject: String,
        label: String,
        /// Delete it even when some of its exercises are marked.
        #[arg(long)]
        force: bool,
    },
    /// Group units under a chapter or part title.
    Chapter {
        subject: String,
        title: String,
        #[arg(required = true)]
        labels: Vec<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum ExerciseCommand {
    /// Assign exercises from a unit.
    Add {
        subject: String,
        unit: String,
        /// Exercise numbers as printed in the book.
        #[arg(required = true)]
        labels: Vec<String>,
        #[arg(long, value_enum, default_value_t = Difficulty::Medium)]
        difficulty: Difficulty,
        /// Homework deadline, YYYY-MM-DD.
        #[arg(long)]
        due: Option<NaiveDate>,
    },
    /// Record how an exercise went.
    Mark {
        subject: String,
        unit: String,
        label: String,
        #[arg(value_enum)]
        result: ExerciseResult,
    },
    /// List assigned exercises.
    List {
        subject: String,
        #[arg(long)]
        unit: Option<String>,
    },
    /// Set the homework deadline for a unit's exercises, or clear it.
    Due {
        subject: String,
        unit: String,
        /// YYYY-MM-DD. Omit to clear the deadline.
        date: Option<NaiveDate>,
    },
    /// Remove an exercise assigned by mistake.
    Remove {
        subject: String,
        unit: String,
        label: String,
    },
    /// Change an exercise's label or difficulty. Only the options given are changed.
    Update {
        subject: String,
        unit: String,
        label: String,
        #[arg(long = "label", value_name = "LABEL")]
        new_label: Option<String>,
        #[arg(long, value_enum)]
        difficulty: Option<Difficulty>,
    },
    /// Put a marked exercise back to assigned.
    Unmark {
        subject: String,
        unit: String,
        label: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum VideoCommand {
    /// Queue a video for a subject.
    Add {
        subject: String,
        title: String,
        #[arg(long)]
        url: String,
        /// Unit label the video goes with.
        #[arg(long)]
        unit: Option<String>,
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        minutes: Option<i64>,
    },
    /// List unwatched videos.
    List {
        #[arg(long)]
        subject: Option<String>,
        /// Include watched videos.
        #[arg(long)]
        all: bool,
    },
    /// Mark a video watched.
    Done { id: i64 },
    /// Put a watched video back in the queue.
    Todo { id: i64 },
    /// Change a video's details.
    Update {
        id: i64,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        url: Option<String>,
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        minutes: Option<i64>,
        /// Thumbnail image; YouTube links get one automatically.
        #[arg(long)]
        image: Option<String>,
        /// Unit label the video goes with.
        #[arg(long)]
        unit: Option<String>,
        /// The video goes with no unit.
        #[arg(long, conflicts_with = "unit")]
        no_unit: bool,
    },
    /// Move a video in its subject's queue. `--before` and `--after` take a video id.
    Move {
        id: i64,
        #[command(flatten)]
        place: Place,
    },
    /// Delete a video.
    Remove { id: i64 },
}

#[derive(Debug, Subcommand)]
pub enum TestCommand {
    /// Schedule a test.
    Add {
        title: String,
        #[arg(long)]
        subject: Option<String>,
        #[arg(long, value_enum, default_value_t = TestKind::Chapter)]
        kind: TestKind,
        /// Due date, YYYY-MM-DD. Omit for "when the chapter is finished".
        #[arg(long)]
        due: Option<NaiveDate>,
    },
    /// List upcoming tests.
    List {
        /// Include tests already taken.
        #[arg(long)]
        all: bool,
    },
    /// Record a test's outcome.
    Result {
        id: i64,
        #[arg(value_enum)]
        outcome: TestOutcome,
        /// Free text, e.g. `4/5` or `7 of 10`.
        #[arg(long)]
        score: Option<String>,
    },
    /// Set a test's due date, or clear it.
    Due {
        id: i64,
        /// YYYY-MM-DD. Omit to clear the date.
        date: Option<NaiveDate>,
    },
    /// Delete a test added by mistake.
    Remove { id: i64 },
    /// Change a test's title, kind or subject. Only the options given are changed.
    Update {
        id: i64,
        #[arg(long)]
        title: Option<String>,
        #[arg(long, value_enum)]
        kind: Option<TestKind>,
        #[arg(long)]
        subject: Option<String>,
        /// The test belongs to no subject.
        #[arg(long, conflicts_with = "subject")]
        no_subject: bool,
    },
    /// Take back a test's result, so it is upcoming again.
    Reopen { id: i64 },
    /// Schedule the tests the rules call for: one per finished chapter, plus review tests.
    Sync,
}

#[derive(Debug, Subcommand)]
pub enum SkillCommand {
    /// Set a tutor skill level (0 to 5).
    Set {
        subject: String,
        name: String,
        #[arg(value_parser = clap::value_parser!(i64).range(0..=5))]
        level: i64,
    },
    /// List skill levels.
    List {
        #[arg(long)]
        subject: Option<String>,
    },
    /// Delete a skill.
    Remove { subject: String, name: String },
}

#[derive(Debug, Subcommand)]
pub enum ScheduleCommand {
    /// Show the weekly template.
    Show,
    /// Put a subject (or `review`) in a block.
    Set {
        #[arg(value_enum)]
        day: Day,
        #[arg(value_parser = clap::value_parser!(i64).range(1..=6))]
        block: i64,
        /// Subject id, or `review`.
        target: String,
        /// `tutor` makes this block a Socratic session.
        #[arg(long, value_enum, default_value_t = SessionKind::Study)]
        kind: SessionKind,
    },
    /// Empty a block.
    Clear {
        #[arg(value_enum)]
        day: Day,
        block: i64,
    },
    /// Study on 3 to 7 days a week: 3 is Mon, Wed and Fri; 4 is Mon to Thu; 5 is Mon to
    /// Fri; 6 adds Sat; 7 is every day. The week's days keep their blocks in order: a
    /// shorter week sets the last ones aside, and a longer one brings them back, then
    /// repeats the week from Monday.
    Days {
        #[arg(value_parser = clap::value_parser!(u8).range(3..=7))]
        count: u8,
    },
    /// Ease in: one block a day the first week, two the next, and so on until every
    /// block is back. The courses keep the order the week lays them out in, so the blocks
    /// left out hand theirs on to the next ones. Starts this week unless `--from` names
    /// another.
    Ramp {
        /// A day in the week to start; it starts on that week's Monday.
        #[arg(long, conflicts_with = "off")]
        from: Option<NaiveDate>,
        /// Stop easing in: every day has all its blocks again.
        #[arg(long)]
        off: bool,
    },
}

pub fn log(conn: &Connection, args: LogArgs, today: NaiveDate) -> Result<Output> {
    let (subject, kind) = if args.subject == REVIEW {
        (None, SessionKind::Review)
    } else {
        ensure!(
            args.kind != SessionKind::Review,
            "a review block has no subject: use `maths log review`"
        );
        db::subject_name(conn, &args.subject)?;
        (Some(args.subject.as_str()), args.kind)
    };
    let day = args.day.unwrap_or(today);
    conn.execute(
        "INSERT INTO sessions (subject_id, day, block, minutes, kind, note)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            subject,
            day.to_string(),
            args.block,
            args.minutes,
            name(kind),
            args.note
        ],
    )?;
    let id = conn.last_insert_rowid();
    Ok(Output::new(
        format!(
            "logged {} min of {} on {day}",
            args.minutes,
            subject.unwrap_or(REVIEW)
        ),
        json!({ "session_id": id, "day": day.to_string(), "minutes": args.minutes }),
    ))
}

/// Deletes a session logged by mistake.
pub fn unlog(conn: &Connection, id: i64) -> Result<Output> {
    let changed = conn.execute("DELETE FROM sessions WHERE id = ?1", [id])?;
    ensure!(
        changed == 1,
        "no session #{id}; ids are in `maths calendar --json`"
    );
    Ok(Output::new(
        format!("removed session #{id}"),
        json!({ "session_id": id }),
    ))
}

fn set_or_cleared(set: bool) -> &'static str {
    if set {
        "set"
    } else {
        "cleared"
    }
}

pub fn subject(conn: &Connection, command: SubjectCommand) -> Result<Output> {
    match command {
        SubjectCommand::Update {
            id,
            name,
            book_title,
            role,
        } => edit::subject_update(conn, &id, name, book_title, role),
        SubjectCommand::Move { id, place } => edit::subject_move(conn, &id, &place),
        SubjectCommand::Remove { id, force } => edit::subject_remove(conn, &id, force),
        SubjectCommand::Book { id, file } => {
            db::subject_name(conn, &id)?;
            conn.execute(
                "UPDATE subjects SET book_file = ?2 WHERE id = ?1",
                params![id, file],
            )?;
            Ok(Output::new(
                format!("book file {} for {id}", set_or_cleared(file.is_some())),
                json!({ "id": id, "book_file": file }),
            ))
        }
        SubjectCommand::Thread { id, link } => {
            db::subject_name(conn, &id)?;
            let link = link.as_deref().map(crate::setup::thread_link).transpose()?;
            conn.execute(
                "UPDATE subjects SET thread = ?2 WHERE id = ?1",
                params![id, link],
            )?;
            Ok(Output::new(
                format!("tutor thread {} for {id}", set_or_cleared(link.is_some())),
                json!({ "id": id, "thread": link }),
            ))
        }
        SubjectCommand::Cover { id, url } => {
            db::subject_name(conn, &id)?;
            conn.execute(
                "UPDATE subjects SET cover_url = ?2 WHERE id = ?1",
                params![id, url],
            )?;
            Ok(Output::new(
                format!("cover {} for {id}", set_or_cleared(url.is_some())),
                json!({ "id": id, "cover_url": url }),
            ))
        }
        SubjectCommand::Add {
            id,
            name: subject_name,
            book,
            role,
            status,
        } => {
            conn.execute(
                "INSERT INTO subjects (id, name, book, role, status, position)
                 VALUES (?1, ?2, ?3, ?4, ?5, (SELECT COALESCE(MAX(position), 0) + 1 FROM subjects))",
                params![id, subject_name, book, name(role), name(status)],
            )
            .with_context(|| format!("adding subject '{id}' (does it already exist?)"))?;
            Ok(Output::new(
                format!("added subject {id}"),
                json!({ "id": id }),
            ))
        }
        SubjectCommand::List => {
            let mut stmt = conn.prepare(
                "SELECT id, name, book, role, status, book_file, thread,
                        (SELECT COUNT(*) FROM units WHERE subject_id = subjects.id),
                        (SELECT COUNT(*) FROM units WHERE subject_id = subjects.id AND page IS NOT NULL)
                 FROM subjects ORDER BY position",
            )?;
            let mut rows = stmt.query([])?;
            let mut text = String::new();
            let mut list = Vec::new();
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let subject_name: String = row.get(1)?;
                let book: String = row.get(2)?;
                let role: String = row.get(3)?;
                let status: String = row.get(4)?;
                let book_file: Option<String> = row.get(5)?;
                let thread: Option<String> = row.get(6)?;
                let units: i64 = row.get(7)?;
                let units_with_page: i64 = row.get(8)?;
                let _ = writeln!(
                    text,
                    "{id:<8} {status:<7} {role:<5} {subject_name} · {book}"
                );
                list.push(json!({
                    "id": id, "name": subject_name, "book": book, "role": role, "status": status,
                    "book_file": book_file, "thread": thread,
                    "units": units, "units_with_page": units_with_page
                }));
            }
            Ok(Output::new(text, Value::Array(list)))
        }
        SubjectCommand::Status { id, status } => {
            db::subject_name(conn, &id)?;
            conn.execute(
                "UPDATE subjects SET status = ?2 WHERE id = ?1",
                params![id, name(status)],
            )?;
            Ok(Output::new(
                format!("{id} is now {}", name(status)),
                json!({ "id": id, "status": name(status) }),
            ))
        }
    }
}

pub fn unit(conn: &Connection, command: UnitCommand, today: NaiveDate) -> Result<Output> {
    match command {
        UnitCommand::Page {
            subject,
            label,
            page,
        } => {
            let id = db::unit_id(conn, &subject, &label)?;
            conn.execute(
                "UPDATE units SET page = ?2 WHERE id = ?1",
                params![id, page],
            )?;
            Ok(Output::new(
                match page {
                    Some(page) => format!("{subject} {label} starts on page {page}"),
                    None => format!("{subject} {label} has no page"),
                },
                json!({ "subject": subject, "label": label, "page": page }),
            ))
        }
        UnitCommand::Update {
            subject,
            label,
            new_label,
            title,
            chapter,
        } => edit::unit_update(conn, &subject, &label, new_label, title, chapter),
        UnitCommand::Move {
            subject,
            label,
            place,
        } => edit::unit_move(conn, &subject, &label, &place),
        UnitCommand::Remove {
            subject,
            label,
            force,
        } => edit::unit_remove(conn, &subject, &label, force),
        UnitCommand::Todo { subject, label } => {
            let id = db::unit_id(conn, &subject, &label)?;
            conn.execute(
                "UPDATE units SET status = 'todo', done_on = NULL, read_on = NULL WHERE id = ?1",
                [id],
            )?;
            Ok(Output::new(
                format!("{subject} {label} not started"),
                json!({ "subject": subject, "label": label, "status": "todo" }),
            ))
        }
        UnitCommand::Chapter {
            subject,
            title,
            labels,
        } => {
            let tx = conn.unchecked_transaction()?;
            for label in &labels {
                let id = db::unit_id(&tx, &subject, label)?;
                tx.execute(
                    "UPDATE units SET chapter = ?2 WHERE id = ?1",
                    params![id, title],
                )?;
            }
            rules::follow_renamed_chapters(&tx, &subject, &title)?;
            tx.commit()?;
            Ok(Output::new(
                format!("{} units of {subject} are in \"{title}\"", labels.len()),
                json!({ "subject": subject, "chapter": title, "labels": labels }),
            ))
        }
        UnitCommand::Add {
            subject,
            label,
            title,
            chapter,
        } => {
            db::subject_name(conn, &subject)?;
            conn.execute(
                "INSERT INTO units (subject_id, label, title, chapter, position)
                 VALUES (?1, ?2, ?3, ?4,
                         (SELECT COALESCE(MAX(position), 0) + 1 FROM units WHERE subject_id = ?1))",
                params![subject, label, title, chapter],
            )
            .with_context(|| {
                format!("adding unit '{label}' to '{subject}' (does it already exist?)")
            })?;
            Ok(Output::new(
                format!("added {subject} {label}"),
                json!({ "subject": subject, "label": label }),
            ))
        }
        UnitCommand::List { subject } => {
            db::subject_name(conn, &subject)?;
            let mut stmt = conn.prepare(
                "SELECT u.label, u.title, u.status,
                        (SELECT COUNT(*) FROM exercises e WHERE e.unit_id = u.id),
                        (SELECT COUNT(*) FROM exercises e
                          WHERE e.unit_id = u.id AND e.status = 'unaided'),
                        u.read_on IS NOT NULL
                 FROM units u WHERE u.subject_id = ?1 ORDER BY u.position",
            )?;
            let mut rows = stmt.query([&subject])?;
            let mut text = String::new();
            let mut list = Vec::new();
            while let Some(row) = rows.next()? {
                let (label, title, status, total, unaided): (String, String, String, i64, i64) = (
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                );
                let read: bool = row.get(5)?;
                // A section that was read but still has exercises open is under way.
                let mark = match status.as_str() {
                    "done" => "x",
                    "doing" => "~",
                    _ if read => "~",
                    _ => " ",
                };
                let _ = writeln!(
                    text,
                    "[{mark}] {label:<5} {title} · {unaided}/{total} unaided"
                );
                list.push(json!({
                    "label": label, "title": title, "status": status,
                    "exercises_total": total, "exercises_unaided": unaided, "read": read
                }));
            }
            Ok(Output::new(text, Value::Array(list)))
        }
        UnitCommand::Start { subject, label } => {
            let id = db::unit_id(conn, &subject, &label)?;
            conn.execute(
                "UPDATE units SET status = 'doing', done_on = NULL WHERE id = ?1",
                [id],
            )?;
            Ok(Output::new(
                format!("{subject} {label} in progress"),
                json!({ "subject": subject, "label": label, "status": "doing" }),
            ))
        }
        UnitCommand::Read {
            subject,
            label,
            undo,
        } => {
            let id = db::unit_id(conn, &subject, &label)?;
            let read_on = (!undo).then(|| today.to_string());
            conn.execute(
                "UPDATE units SET read_on = ?2 WHERE id = ?1",
                params![id, read_on],
            )?;
            Ok(Output::new(
                format!(
                    "{subject} {label} {}",
                    if undo { "not read" } else { "read" }
                ),
                json!({ "subject": subject, "label": label, "read": !undo }),
            ))
        }
        UnitCommand::Done { subject, label } => {
            let id = db::unit_id(conn, &subject, &label)?;
            conn.execute(
                // A section already done keeps its day, which its chapter's test is counted from.
                "UPDATE units SET done_on = CASE WHEN status = 'done' THEN COALESCE(done_on, ?2)
                                                 ELSE ?2 END,
                        status = 'done', read_on = COALESCE(read_on, ?2)
                 WHERE id = ?1",
                params![id, today.to_string()],
            )?;
            // Finishing a chapter's last section is what schedules its test.
            let tests = rules::sync(conn, today)?;
            let mut text = format!("{subject} {label} done");
            for test in &tests {
                let _ = write!(
                    text,
                    "\ntest #{} {} on {}",
                    test.id, test.title, test.due_on
                );
            }
            Ok(Output::new(
                text,
                json!({
                    "subject": subject, "label": label, "status": "done", "tests_scheduled": tests
                }),
            ))
        }
    }
}

pub fn exercise(conn: &Connection, command: ExerciseCommand, today: NaiveDate) -> Result<Output> {
    match command {
        ExerciseCommand::Update {
            subject,
            unit,
            label,
            new_label,
            difficulty,
        } => edit::exercise_update(conn, &subject, &unit, &label, new_label, difficulty),
        ExerciseCommand::Unmark {
            subject,
            unit,
            label,
        } => edit::exercise_unmark(conn, &subject, &unit, &label, today),
        ExerciseCommand::Due {
            subject,
            unit,
            date,
        } => {
            let unit_id = db::unit_id(conn, &subject, &unit)?;
            let due = date.map(|date| date.to_string());
            let changed = conn.execute(
                "UPDATE exercises SET due_on = ?2 WHERE unit_id = ?1",
                params![unit_id, due],
            )?;
            ensure!(
                changed > 0,
                "no exercises assigned in {subject} {unit}; assign some first"
            );
            Ok(Output::new(
                match &due {
                    Some(day) => format!("{subject} {unit} homework due {day}"),
                    None => format!("{subject} {unit} homework has no deadline"),
                },
                json!({ "subject": subject, "unit": unit, "due_on": due }),
            ))
        }
        ExerciseCommand::Remove {
            subject,
            unit,
            label,
        } => {
            let unit_id = db::unit_id(conn, &subject, &unit)?;
            let changed = conn.execute(
                "DELETE FROM exercises WHERE unit_id = ?1 AND label = ?2",
                params![unit_id, label],
            )?;
            ensure!(
                changed == 1,
                "exercise {label} is not assigned in {subject} {unit}"
            );
            Ok(Output::new(
                format!("removed {subject} {unit} exercise {label}"),
                json!({ "subject": subject, "unit": unit, "label": label }),
            ))
        }
        ExerciseCommand::Add {
            subject,
            unit,
            labels,
            difficulty,
            due,
        } => {
            let unit_id = db::unit_id(conn, &subject, &unit)?;
            let due = due.map(|date| date.to_string());
            let tx = conn.unchecked_transaction()?;
            for label in &labels {
                tx.execute(
                    "INSERT INTO exercises (unit_id, label, difficulty, updated_on, due_on)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![unit_id, label, name(difficulty), today.to_string(), due],
                )
                .with_context(|| {
                    format!("assigning {subject} {unit} exercise {label} (already assigned?)")
                })?;
            }
            tx.commit()?;
            Ok(Output::new(
                format!("assigned {} exercises in {subject} {unit}", labels.len()),
                json!({ "subject": subject, "unit": unit, "labels": labels }),
            ))
        }
        ExerciseCommand::Mark {
            subject,
            unit,
            label,
            result,
        } => {
            let unit_id = db::unit_id(conn, &subject, &unit)?;
            let changed = conn.execute(
                "UPDATE exercises SET status = ?3, updated_on = ?4 WHERE unit_id = ?1 AND label = ?2",
                params![unit_id, label, name(result), today.to_string()],
            )?;
            if changed == 0 {
                bail!(
                    "exercise {label} is not assigned in {subject} {unit}; \
                     assign it with `maths exercise add {subject} {unit} {label}`"
                );
            }
            Ok(Output::new(
                format!("{subject} {unit} exercise {label}: {}", name(result)),
                json!({ "subject": subject, "unit": unit, "label": label, "status": name(result) }),
            ))
        }
        ExerciseCommand::List { subject, unit } => {
            db::subject_name(conn, &subject)?;
            let unit_id = unit
                .as_deref()
                .map(|label| db::unit_id(conn, &subject, label))
                .transpose()?;
            let mut stmt = conn.prepare(
                "SELECT u.label, e.label, e.difficulty, e.status
                 FROM exercises e JOIN units u ON u.id = e.unit_id
                 WHERE u.subject_id = ?1 AND (?2 IS NULL OR u.id = ?2)
                 ORDER BY u.position, e.id",
            )?;
            let mut rows = stmt.query(params![subject, unit_id])?;
            let mut text = String::new();
            let mut list = Vec::new();
            while let Some(row) = rows.next()? {
                let (unit_label, label, difficulty, status): (String, String, String, String) =
                    (row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?);
                let _ = writeln!(text, "{unit_label:<5} {label:<6} {difficulty:<8} {status}");
                list.push(json!({
                    "unit": unit_label, "label": label, "difficulty": difficulty, "status": status
                }));
            }
            Ok(Output::new(text, Value::Array(list)))
        }
    }
}

pub fn video(conn: &Connection, command: VideoCommand, today: NaiveDate) -> Result<Output> {
    match command {
        VideoCommand::Todo { id } => {
            let changed = conn.execute(
                "UPDATE videos SET status = 'todo', done_on = NULL WHERE id = ?1",
                [id],
            )?;
            ensure!(changed == 1, "no video #{id}; see `maths video list --all`");
            Ok(Output::new(
                format!("video #{id} back in the queue"),
                json!({ "id": id, "status": "todo" }),
            ))
        }
        VideoCommand::Move { id, place } => edit::video_move(conn, id, &place),
        VideoCommand::Remove { id } => edit::video_remove(conn, id),
        VideoCommand::Update {
            id,
            title,
            url,
            minutes,
            image,
            unit,
            no_unit,
        } => {
            if unit.is_some() || no_unit {
                edit::video_unit(conn, id, unit.as_deref())?;
            }
            let changed = conn.execute(
                "UPDATE videos SET title = COALESCE(?2, title), url = COALESCE(?3, url),
                        minutes = COALESCE(?4, minutes), image_url = COALESCE(?5, image_url)
                 WHERE id = ?1",
                params![id, title, url, minutes, image],
            )?;
            ensure!(changed == 1, "no video #{id}; see `maths video list --all`");
            Ok(Output::new(
                format!("video #{id} updated"),
                json!({ "id": id }),
            ))
        }
        VideoCommand::Add {
            subject,
            title,
            url,
            unit,
            minutes,
        } => {
            db::subject_name(conn, &subject)?;
            let unit_id = unit
                .as_deref()
                .map(|label| db::unit_id(conn, &subject, label))
                .transpose()?;
            conn.execute(
                "INSERT INTO videos (subject_id, unit_id, title, url, minutes, position)
                 VALUES (?1, ?2, ?3, ?4, ?5,
                         (SELECT COALESCE(MAX(position), 0) + 1 FROM videos WHERE subject_id = ?1))",
                params![subject, unit_id, title, url, minutes],
            )?;
            let id = conn.last_insert_rowid();
            Ok(Output::new(
                format!("queued video #{id}"),
                json!({ "id": id }),
            ))
        }
        VideoCommand::List { subject, all } => {
            if let Some(id) = &subject {
                db::subject_name(conn, id)?;
            }
            let mut stmt = conn.prepare(
                "SELECT id, subject_id, title, url, status FROM videos
                 WHERE (?1 IS NULL OR subject_id = ?1) AND (?2 OR status = 'todo')
                 ORDER BY subject_id, position",
            )?;
            let mut rows = stmt.query(params![subject, all])?;
            let mut text = String::new();
            let mut list = Vec::new();
            while let Some(row) = rows.next()? {
                let (id, subject_id, title, url, status): (i64, String, String, String, String) = (
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                );
                let mark = if status == "done" { "x" } else { " " };
                let _ = writeln!(text, "[{mark}] #{id:<4} [{subject_id}] {title} · {url}");
                list.push(json!({
                    "id": id, "subject_id": subject_id, "title": title, "url": url, "status": status
                }));
            }
            Ok(Output::new(text, Value::Array(list)))
        }
        VideoCommand::Done { id } => {
            let changed = conn.execute(
                "UPDATE videos SET status = 'done', done_on = ?2 WHERE id = ?1",
                params![id, today.to_string()],
            )?;
            ensure!(changed == 1, "no video #{id}; see `maths video list`");
            Ok(Output::new(
                format!("video #{id} watched"),
                json!({ "id": id, "status": "done" }),
            ))
        }
    }
}

pub fn test(conn: &Connection, command: TestCommand, today: NaiveDate) -> Result<Output> {
    match command {
        TestCommand::Update {
            id,
            title,
            kind,
            subject,
            no_subject,
        } => edit::test_update(conn, id, title, kind, subject, no_subject),
        TestCommand::Reopen { id } => edit::test_reopen(conn, id),
        TestCommand::Due { id, date } => {
            let due = date.map(|date| date.to_string());
            let changed = conn.execute(
                "UPDATE tests SET due_on = ?2 WHERE id = ?1",
                params![id, due],
            )?;
            ensure!(changed == 1, "no test #{id}; see `maths test list --all`");
            Ok(Output::new(
                format!(
                    "test #{id} due {}",
                    due.as_deref().unwrap_or("with no date")
                ),
                json!({ "id": id, "due_on": due }),
            ))
        }
        TestCommand::Sync => {
            let tests = rules::sync(conn, today)?;
            let mut text = String::new();
            for test in &tests {
                let _ = writeln!(text, "test #{} {} on {}", test.id, test.title, test.due_on);
            }
            if text.is_empty() {
                text.push_str("nothing to schedule");
            }
            Ok(Output::new(text, json!({ "tests_scheduled": tests })))
        }
        TestCommand::Remove { id } => {
            let changed = conn.execute("DELETE FROM tests WHERE id = ?1", [id])?;
            ensure!(changed == 1, "no test #{id}; see `maths test list --all`");
            Ok(Output::new(
                format!("removed test #{id}"),
                json!({ "id": id }),
            ))
        }
        TestCommand::Add {
            title,
            subject,
            kind,
            due,
        } => {
            if let Some(id) = &subject {
                db::subject_name(conn, id)?;
            }
            conn.execute(
                "INSERT INTO tests (subject_id, title, kind, due_on) VALUES (?1, ?2, ?3, ?4)",
                params![subject, title, name(kind), due.map(|date| date.to_string())],
            )?;
            let id = conn.last_insert_rowid();
            Ok(Output::new(
                format!("added test #{id}"),
                json!({ "id": id }),
            ))
        }
        TestCommand::List { all } => {
            let mut stmt = conn.prepare(
                "SELECT id, subject_id, title, kind, due_on, status, score, chapter, auto FROM tests
                 WHERE ?1 OR status = 'upcoming'
                 ORDER BY due_on IS NULL, due_on, id",
            )?;
            let mut rows = stmt.query([all])?;
            let mut text = String::new();
            let mut list = Vec::new();
            while let Some(row) = rows.next()? {
                let id: i64 = row.get(0)?;
                let subject: Option<String> = row.get(1)?;
                let (title, kind): (String, String) = (row.get(2)?, row.get(3)?);
                let due: Option<String> = row.get(4)?;
                let status: String = row.get(5)?;
                let score: Option<String> = row.get(6)?;
                let _ = writeln!(
                    text,
                    "#{id:<3} [{}] {title} ({kind}) · {} · {status}{}",
                    subject.as_deref().unwrap_or("general"),
                    due.as_deref().unwrap_or("no date"),
                    score
                        .as_deref()
                        .map(|score| format!(" {score}"))
                        .unwrap_or_default()
                );
                list.push(json!({
                    "id": id, "subject_id": subject, "title": title, "kind": kind,
                    "due_on": due, "status": status, "score": score,
                    "chapter": row.get::<_, Option<String>>(7)?, "auto": row.get::<_, bool>(8)?
                }));
            }
            Ok(Output::new(text, Value::Array(list)))
        }
        TestCommand::Result { id, outcome, score } => {
            let changed = conn.execute(
                "UPDATE tests SET status = ?2, score = ?3, taken_on = ?4 WHERE id = ?1",
                params![id, name(outcome), score, today.to_string()],
            )?;
            ensure!(changed == 1, "no test #{id}; see `maths test list --all`");
            Ok(Output::new(
                format!("test #{id}: {}", name(outcome)),
                json!({ "id": id, "status": name(outcome) }),
            ))
        }
    }
}

pub fn skill(conn: &Connection, command: SkillCommand, today: NaiveDate) -> Result<Output> {
    match command {
        SkillCommand::Remove { subject, name } => edit::skill_remove(conn, &subject, &name),
        SkillCommand::Set {
            subject,
            name: skill_name,
            level,
        } => {
            db::subject_name(conn, &subject)?;
            conn.execute(
                "INSERT INTO skills (subject_id, name, level, updated_on) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (subject_id, name)
                 DO UPDATE SET level = excluded.level, updated_on = excluded.updated_on",
                params![subject, skill_name, level, today.to_string()],
            )?;
            Ok(Output::new(
                format!("{subject} · {skill_name}: level {level}/5"),
                json!({ "subject": subject, "name": skill_name, "level": level }),
            ))
        }
        SkillCommand::List { subject } => {
            if let Some(id) = &subject {
                db::subject_name(conn, id)?;
            }
            let mut stmt = conn.prepare(
                "SELECT subject_id, name, level, updated_on FROM skills
                 WHERE ?1 IS NULL OR subject_id = ?1 ORDER BY subject_id, rowid",
            )?;
            let mut rows = stmt.query([subject])?;
            let mut text = String::new();
            let mut list = Vec::new();
            while let Some(row) = rows.next()? {
                let (subject_id, skill_name, level, updated): (String, String, i64, String) =
                    (row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?);
                let _ = writeln!(
                    text,
                    "{subject_id:<8} {level}/5  {skill_name} (set {updated})"
                );
                list.push(json!({
                    "subject_id": subject_id, "name": skill_name, "level": level, "updated_on": updated
                }));
            }
            Ok(Output::new(text, Value::Array(list)))
        }
    }
}

pub fn schedule(conn: &Connection, command: ScheduleCommand, today: NaiveDate) -> Result<Output> {
    match command {
        ScheduleCommand::Show => {
            let mut stmt = conn.prepare(
                "SELECT weekday, block, subject_id, kind FROM schedule ORDER BY weekday, block",
            )?;
            let mut rows = stmt.query([])?;
            let mut text = String::new();
            let mut list = Vec::new();
            while let Some(row) = rows.next()? {
                let (weekday, block): (usize, i64) = (row.get(0)?, row.get(1)?);
                let subject: Option<String> = row.get(2)?;
                let kind: String = row.get(3)?;
                let day = Day::ALL[weekday - 1];
                let _ = writeln!(
                    text,
                    "{} block {block}: {} ({kind})",
                    day.short_name(),
                    subject.as_deref().unwrap_or(REVIEW)
                );
                list.push(json!({
                    "day": name(day), "block": block, "subject_id": subject, "kind": kind
                }));
            }
            Ok(Output::new(text, Value::Array(list)))
        }
        ScheduleCommand::Set {
            day,
            block,
            target,
            kind,
        } => {
            let (subject, kind) = if target == REVIEW {
                (None, SessionKind::Review)
            } else {
                ensure!(
                    kind != SessionKind::Review,
                    "a review block has no subject: use `maths schedule set <day> <block> review`"
                );
                db::subject_name(conn, &target)?;
                (Some(target.as_str()), kind)
            };
            conn.execute(
                "INSERT INTO schedule (weekday, block, subject_id, kind) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (weekday, block)
                 DO UPDATE SET subject_id = excluded.subject_id, kind = excluded.kind",
                params![day.number(), block, subject, name(kind)],
            )?;
            Ok(Output::new(
                format!(
                    "{} block {block}: {target} ({})",
                    day.short_name(),
                    name(kind)
                ),
                json!({ "day": name(day), "block": block, "subject_id": subject, "kind": name(kind) }),
            ))
        }
        ScheduleCommand::Clear { day, block } => {
            conn.execute(
                "DELETE FROM schedule WHERE weekday = ?1 AND block = ?2",
                params![day.number(), block],
            )?;
            Ok(Output::new(
                format!("{} block {block} cleared", day.short_name()),
                json!({ "day": name(day), "block": block }),
            ))
        }
        ScheduleCommand::Days { count } => study_days(conn, count),
        ScheduleCommand::Ramp { from, off } => ramp(conn, from.unwrap_or(today), off),
    }
}

fn ramp(conn: &Connection, from: NaiveDate, off: bool) -> Result<Output> {
    if off {
        conn.execute("DELETE FROM settings WHERE key = ?1", [plan::RAMP_KEY])?;
        return Ok(Output::new(
            "every study day has all its blocks again".to_owned(),
            json!({ "ramp": null }),
        ));
    }
    let monday = from - Duration::days(i64::from(from.weekday().num_days_from_monday()));
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![plan::RAMP_KEY, monday.to_string()],
    )?;
    let Some(ramp) = plan::ramp(conn, monday)? else {
        conn.execute("DELETE FROM settings WHERE key = ?1", [plan::RAMP_KEY])?;
        bail!("no study day has more than one block, so there is nothing to ease into");
    };
    let date = |text: &str| {
        text.parse::<NaiveDate>().map_or_else(
            |_| text.to_owned(),
            |day| day.format("%a %-d %b").to_string(),
        )
    };
    Ok(Output::new(
        format!(
            "easing in from {}: 1 block a day that week, one more each week, all {} from {}; the courses keep their order",
            date(&ramp.from),
            ramp.weeks,
            date(&ramp.full_from)
        ),
        serde_json::to_value(&ramp)?,
    ))
}

/// Where the days a shorter week set aside are kept, to come back in a longer one.
const SPARE_DAYS_KEY: &str = "schedule.spare";

/// One study day's blocks: block number, subject (none for review) and kind.
type DayPlan = Vec<(i64, Option<String>, String)>;

/// The weekdays a week of `count` study days uses.
fn study_weekdays(count: u8) -> &'static [Day] {
    match count {
        ..=3 => &[Day::Mon, Day::Wed, Day::Fri],
        4 => &[Day::Mon, Day::Tue, Day::Wed, Day::Thu],
        5 => &[Day::Mon, Day::Tue, Day::Wed, Day::Thu, Day::Fri],
        6 => &[Day::Mon, Day::Tue, Day::Wed, Day::Thu, Day::Fri, Day::Sat],
        _ => &Day::ALL,
    }
}

/// Lays the week's day plans, then the ones set aside, onto `days` days in order, and
/// repeats them from the start when there are too few. Returns each day's plan and the
/// plans left over.
fn spread(plans: Vec<DayPlan>, spare: Vec<DayPlan>, days: usize) -> (Vec<DayPlan>, Vec<DayPlan>) {
    let mut all: Vec<DayPlan> = plans.into_iter().chain(spare).collect();
    let distinct = all.len();
    for index in 0..days.saturating_sub(distinct) {
        all.push(all[index % distinct].clone());
    }
    let left = all.split_off(days.min(all.len()));
    (all, left)
}

fn study_days(conn: &Connection, count: u8) -> Result<Output> {
    let mut plans: Vec<DayPlan> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT weekday, block, subject_id, kind FROM schedule ORDER BY weekday, block",
        )?;
        let mut rows = stmt.query([])?;
        let mut last = None;
        while let Some(row) = rows.next()? {
            let weekday: u32 = row.get(0)?;
            if last != Some(weekday) {
                plans.push(Vec::new());
                last = Some(weekday);
            }
            if let Some(plan) = plans.last_mut() {
                plan.push((row.get(1)?, row.get(2)?, row.get(3)?));
            }
        }
    }
    ensure!(
        !plans.is_empty(),
        "the weekly plan is empty: fill a block first with `maths schedule set`"
    );
    let spare: Vec<DayPlan> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [SPARE_DAYS_KEY],
            |row| row.get::<_, String>(0),
        )
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let weekdays = study_weekdays(count);
    let (week, left) = spread(plans, spare, weekdays.len());

    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM schedule", [])?;
    for (day, plan) in weekdays.iter().zip(&week) {
        for (block, subject, kind) in plan {
            tx.execute(
                "INSERT INTO schedule (weekday, block, subject_id, kind) VALUES (?1, ?2, ?3, ?4)",
                params![day.number(), block, subject, kind],
            )?;
        }
    }
    tx.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![SPARE_DAYS_KEY, serde_json::to_string(&left)?],
    )?;
    tx.commit()?;

    let names: Vec<&str> = weekdays.iter().map(|day| day.short_name()).collect();
    let mut text = format!("Studying {count} days a week: {}\n", names.join(", "));
    let blocks: usize = week.iter().map(Vec::len).sum();
    let _ = writeln!(text, "{blocks} blocks a week");
    if !left.is_empty() {
        let _ = writeln!(
            text,
            "{} day{} set aside, back when the week is longer",
            left.len(),
            if left.len() == 1 { "" } else { "s" }
        );
    }
    Ok(Output::new(
        text,
        json!({
            "count": count,
            "days": weekdays.iter().map(|day| name(*day)).collect::<Vec<_>>(),
            "blocks": blocks,
            "set_aside": left.len(),
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(subject: &str) -> DayPlan {
        vec![(1, Some(subject.to_owned()), "study".to_owned())]
    }

    fn subjects(plans: &[DayPlan]) -> Vec<&str> {
        plans
            .iter()
            .map(|plan| plan[0].1.as_deref().unwrap_or("review"))
            .collect()
    }

    #[test]
    fn a_shorter_week_sets_the_last_days_aside_and_a_longer_one_brings_them_back() {
        let week: Vec<DayPlan> = ["a", "b", "c", "d", "e"].map(plan).to_vec();
        let (four, left) = spread(week, Vec::new(), 4);
        assert_eq!(subjects(&four), ["a", "b", "c", "d"]);
        assert_eq!(subjects(&left), ["e"]);
        let (five, left) = spread(four, left, 5);
        assert_eq!(subjects(&five), ["a", "b", "c", "d", "e"]);
        assert!(left.is_empty());
    }

    #[test]
    fn a_week_longer_than_its_plans_repeats_them_from_monday() {
        let week: Vec<DayPlan> = ["a", "b", "c"].map(plan).to_vec();
        let (seven, left) = spread(week, Vec::new(), 7);
        assert_eq!(subjects(&seven), ["a", "b", "c", "a", "b", "c", "a"]);
        assert!(left.is_empty());
    }

    #[test]
    fn each_count_names_its_weekdays() {
        let days = |count| {
            study_weekdays(count)
                .iter()
                .map(|day| day.short_name())
                .collect::<Vec<_>>()
        };
        assert_eq!(days(3), ["Mon", "Wed", "Fri"]);
        assert_eq!(days(4), ["Mon", "Tue", "Wed", "Thu"]);
        assert_eq!(days(7).len(), 7);
    }

    #[test]
    fn the_week_is_rewritten_in_the_store() {
        let conn = Connection::open_in_memory().expect("in-memory store");
        conn.execute_batch(
            "CREATE TABLE schedule (weekday INTEGER, block INTEGER, subject_id TEXT, kind TEXT,
                 PRIMARY KEY (weekday, block));
             CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO schedule VALUES (1, 1, 'a', 'study'), (2, 1, 'b', 'study'),
                 (3, 1, 'c', 'study'), (4, 1, 'd', 'study'), (5, 1, NULL, 'review');",
        )
        .expect("schema");
        let weekdays = |conn: &Connection| -> Vec<u32> {
            let mut stmt = conn
                .prepare("SELECT weekday FROM schedule ORDER BY weekday")
                .expect("query");
            stmt.query_map([], |row| row.get(0))
                .expect("rows")
                .map(|day| day.expect("day"))
                .collect()
        };
        study_days(&conn, 3).expect("three days");
        assert_eq!(weekdays(&conn), [1, 3, 5]);
        study_days(&conn, 5).expect("five days");
        assert_eq!(weekdays(&conn), [1, 2, 3, 4, 5]);
        let review: Option<String> = conn
            .query_row(
                "SELECT subject_id FROM schedule WHERE weekday = 5",
                [],
                |row| row.get(0),
            )
            .expect("Friday");
        assert_eq!(review, None, "Friday's review came back");
    }
}
