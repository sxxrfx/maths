//! `maths course`: the whole curriculum, from the subjects being read now to the last phase.

use std::fmt::Write as _;

use anyhow::{ensure, Context, Result};
use clap::Subcommand;
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::json;

use crate::{
    commands::Output,
    db,
    model::{name, CourseStatus, Strand},
};

const PHASES: [&str; 5] = [
    "Foundations",
    "Undergraduate core",
    "Upper undergraduate",
    "Graduate core",
    "Advanced graduate",
];

#[derive(Debug, Subcommand)]
pub enum CourseCommand {
    /// Add a course to the curriculum.
    Add {
        /// Short id, e.g. `real-analysis`.
        id: String,
        title: String,
        /// 1 Foundations, 2 Undergraduate core, 3 Upper undergraduate, 4 Graduate core, 5 Advanced graduate.
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..=5))]
        phase: i64,
        #[arg(long, value_enum)]
        strand: Strand,
        /// The Harvard course it matches, e.g. `Math 122`.
        #[arg(long, default_value = "")]
        harvard: String,
        #[arg(long, default_value = "")]
        book: String,
        #[arg(long, default_value = "")]
        note: String,
        /// The subject that studies this course, once it has one.
        #[arg(long)]
        subject: Option<String>,
        #[arg(long, value_enum, default_value_t = CourseStatus::Later)]
        status: CourseStatus,
    },
    /// Change a course. Only the options given are changed.
    Set {
        id: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..=5))]
        phase: Option<i64>,
        #[arg(long, value_enum)]
        strand: Option<Strand>,
        #[arg(long)]
        harvard: Option<String>,
        #[arg(long)]
        book: Option<String>,
        #[arg(long)]
        note: Option<String>,
        #[arg(long)]
        subject: Option<String>,
        #[arg(long, value_enum)]
        status: Option<CourseStatus>,
    },
    /// List the curriculum by phase.
    List,
    /// Delete a course.
    Remove { id: String },
}

#[derive(Debug, Serialize)]
pub struct Course {
    pub id: String,
    pub title: String,
    pub phase: i64,
    pub phase_title: &'static str,
    pub strand: String,
    pub harvard: String,
    pub book: String,
    pub note: String,
    pub subject_id: Option<String>,
    /// `now`, `next`, `later` or `done`. A course with a subject follows the subject.
    pub status: String,
    pub units_done: i64,
    pub units_total: i64,
}

pub fn run(conn: &Connection, command: CourseCommand) -> Result<Output> {
    match command {
        CourseCommand::Add {
            id,
            title,
            phase,
            strand,
            harvard,
            book,
            note,
            subject,
            status,
        } => {
            if let Some(subject) = &subject {
                db::subject_name(conn, subject)?;
            }
            conn.execute(
                "INSERT INTO courses
                     (id, title, phase, strand, harvard, book, note, subject_id, status, position)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9,
                         (SELECT COALESCE(MAX(position), 0) + 1 FROM courses))",
                params![
                    id,
                    title,
                    phase,
                    name(strand),
                    harvard,
                    book,
                    note,
                    subject,
                    name(status)
                ],
            )
            .with_context(|| format!("adding course '{id}' (does it already exist?)"))?;
            Ok(Output {
                text: format!("added course {id}"),
                json: json!({ "id": id }),
            })
        }
        CourseCommand::Set {
            id,
            title,
            phase,
            strand,
            harvard,
            book,
            note,
            subject,
            status,
        } => {
            if let Some(subject) = &subject {
                db::subject_name(conn, subject)?;
            }
            let changed = conn.execute(
                "UPDATE courses SET
                     title = COALESCE(?2, title), phase = COALESCE(?3, phase),
                     strand = COALESCE(?4, strand), harvard = COALESCE(?5, harvard),
                     book = COALESCE(?6, book), note = COALESCE(?7, note),
                     subject_id = COALESCE(?8, subject_id), status = COALESCE(?9, status)
                 WHERE id = ?1",
                params![
                    id,
                    title,
                    phase,
                    strand.map(name),
                    harvard,
                    book,
                    note,
                    subject,
                    status.map(name)
                ],
            )?;
            ensure!(changed == 1, "no course '{id}'; see `maths course list`");
            Ok(Output {
                text: format!("updated course {id}"),
                json: json!({ "id": id }),
            })
        }
        CourseCommand::Remove { id } => {
            let changed = conn.execute("DELETE FROM courses WHERE id = ?1", [&id])?;
            ensure!(changed == 1, "no course '{id}'; see `maths course list`");
            Ok(Output {
                text: format!("removed course {id}"),
                json: json!({ "id": id }),
            })
        }
        CourseCommand::List => {
            let courses = list(conn)?;
            let mut text = String::new();
            let mut phase = 0;
            for course in &courses {
                // Writing to a String cannot fail.
                if course.phase != phase {
                    phase = course.phase;
                    let _ = writeln!(text, "\nPhase {phase}: {}", course.phase_title);
                }
                let progress = if course.units_total > 0 {
                    format!(" · {}/{} sections", course.units_done, course.units_total)
                } else {
                    String::new()
                };
                let harvard = if course.harvard.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", course.harvard)
                };
                let _ = writeln!(
                    text,
                    "  {:<5} {:<22} {}{harvard}{progress}",
                    course.status, course.id, course.title
                );
            }
            Ok(Output {
                text: text.trim_start().to_owned(),
                json: serde_json::to_value(&courses)?,
            })
        }
    }
}

pub fn list(conn: &Connection) -> Result<Vec<Course>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.title, c.phase, c.strand, c.harvard, c.book, c.note, c.subject_id,
                c.status, s.status,
                (SELECT COUNT(*) FROM units u WHERE u.subject_id = c.subject_id),
                (SELECT COUNT(*) FROM units u
                  WHERE u.subject_id = c.subject_id AND u.status = 'done')
         FROM courses c LEFT JOIN subjects s ON s.id = c.subject_id
         ORDER BY c.phase, c.position",
    )?;
    let courses = stmt
        .query_map([], |row| {
            let phase: i64 = row.get(2)?;
            let stored: String = row.get(8)?;
            let subject_status: Option<String> = row.get(9)?;
            let status = match subject_status.as_deref() {
                Some("active") => "now".to_owned(),
                Some("done") => "done".to_owned(),
                Some(_) => "next".to_owned(),
                None => stored,
            };
            Ok(Course {
                id: row.get(0)?,
                title: row.get(1)?,
                phase,
                phase_title: usize::try_from(phase - 1)
                    .ok()
                    .and_then(|index| PHASES.get(index))
                    .copied()
                    .unwrap_or(""),
                strand: row.get(3)?,
                harvard: row.get(4)?,
                book: row.get(5)?,
                note: row.get(6)?,
                subject_id: row.get(7)?,
                status,
                units_total: row.get(10)?,
                units_done: row.get(11)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(courses)
}
