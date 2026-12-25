//! `maths resource`: the books, lectures and notes each course can be learnt from, which
//! of them the learner chose, and whether a copy of each is on this Mac.

use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{ensure, Context, Result};
use clap::{Subcommand, ValueEnum};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    commands::Output,
    courses, db,
    edit::{self, Place},
    model::name,
};

/// Files dropped here are filed under their course by `maths resource scan`.
const INBOX: &str = "inbox";

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Kind {
    Book,
    /// A lecture series on video.
    Video,
    /// Lecture notes.
    Notes,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Level {
    Gentle,
    Standard,
    Demanding,
}

/// What the departments that assign a book use it for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Use {
    Main,
    Alternative,
    Problems,
    Reference,
}

/// What happens to the file given to `maths resource file`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Filing {
    /// Copy it into the course's folder under `resources`.
    Copy,
    /// Move it into the course's folder under `resources`.
    Move,
    /// Leave it where it is and remember the path.
    Keep,
}

#[derive(Debug, Subcommand)]
pub enum ResourceCommand {
    /// Every course's books and lectures, and whether each chosen one is on this Mac.
    List {
        /// Only this course.
        #[arg(long)]
        course: Option<String>,
    },
    /// What the courses being studied, and the ones up next, still lack.
    Check,
    /// Add a book, a lecture series or notes to a course.
    Add {
        /// Course id, see `maths course list`.
        course: String,
        title: String,
        #[arg(long, default_value = "")]
        author: String,
        #[arg(long, default_value = "")]
        edition: String,
        #[arg(long, value_enum, default_value_t = Kind::Book)]
        kind: Kind,
        #[arg(long, value_enum)]
        level: Option<Level>,
        #[arg(long = "use", value_enum, default_value_t = Use::Alternative)]
        role: Use,
        /// One sentence on who it suits.
        #[arg(long, default_value = "")]
        why: String,
        /// A legal free copy, or where the lectures are.
        #[arg(long)]
        url: Option<String>,
        /// Mark it as one of the learner's choices.
        #[arg(long)]
        chosen: bool,
    },
    /// Change a resource. Only the options given are changed; an empty --url clears it.
    Update {
        id: i64,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        author: Option<String>,
        #[arg(long)]
        edition: Option<String>,
        #[arg(long, value_enum)]
        kind: Option<Kind>,
        #[arg(long, value_enum)]
        level: Option<Level>,
        #[arg(long = "use", value_enum)]
        role: Option<Use>,
        #[arg(long)]
        why: Option<String>,
        #[arg(long)]
        url: Option<String>,
        /// Move it to another course.
        #[arg(long)]
        course: Option<String>,
    },
    /// Delete a resource from the list. Its file, if any, is left on disk.
    Remove { id: i64 },
    /// Mark a resource as one the learner will use.
    Choose { id: i64 },
    /// Take a resource off the learner's choices.
    Drop { id: i64 },
    /// Make this the book the course's plan follows. It is chosen too.
    Follow { id: i64 },
    /// Attach the copy on this Mac. Omit the path to detach it.
    File {
        id: i64,
        path: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t = Filing::Copy)]
        filing: Filing,
    },
    /// Record that a department assigns this resource.
    Cite {
        id: i64,
        university: String,
        /// The department's course, e.g. `18.100A Real Analysis`.
        #[arg(long, default_value = "")]
        course: String,
        /// The page that names it.
        #[arg(long, default_value = "")]
        url: String,
    },
    /// Remove a department from a resource.
    Uncite { id: i64, university: String },
    /// Reorder a resource within its course.
    Move {
        id: i64,
        #[command(flatten)]
        place: Place,
    },
    /// Attach files found in the resources folder to the books they belong to.
    Scan,
    /// Load books and lectures from a JSON file. Entries already present are updated.
    Import { file: PathBuf },
}

/// A department that assigns a resource.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Citation {
    pub university: String,
    #[serde(default)]
    pub course: String,
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Resource {
    pub id: i64,
    pub kind: String,
    pub author: String,
    pub title: String,
    pub edition: String,
    pub level: Option<String>,
    /// `main`, `alternative`, `problems` or `reference`.
    #[serde(rename = "use")]
    pub role: String,
    pub why: String,
    pub url: Option<String>,
    /// The copy on this Mac, whether or not it is still there.
    pub file: Option<String>,
    /// `have`, `online`, `lost` (the file is gone) or `none`.
    pub state: &'static str,
    pub chosen: bool,
    /// The book the course's plan follows.
    pub plan: bool,
    /// `missing` when it is needed now, `soon` when the course is up next.
    pub warning: Option<&'static str>,
    pub used_at: Vec<Citation>,
}

/// One thing a course being studied should have.
#[derive(Debug, Clone, Serialize)]
pub struct Check {
    /// `book`, `sections`, `pages`, `thread` or `lectures`.
    pub what: &'static str,
    pub ok: bool,
    /// `warn` blocks studying, `note` only makes it less convenient.
    pub level: &'static str,
    pub text: String,
    /// The command that settles it.
    pub fix: String,
}

#[derive(Debug, Serialize)]
pub struct CourseResources {
    pub id: String,
    pub title: String,
    pub phase: i64,
    pub phase_title: &'static str,
    pub strand: String,
    /// `now`, `next`, `later` or `done`.
    pub status: String,
    pub subject_id: Option<String>,
    /// Where this course's files are kept.
    pub folder: String,
    pub resources: Vec<Resource>,
    /// Only for a course being studied.
    pub checks: Vec<Check>,
    pub videos_queued: i64,
    pub videos_watched: i64,
}

/// Something missing, for the dashboard and the app's reminders.
#[derive(Debug, Clone, Serialize)]
pub struct Problem {
    pub course_id: String,
    pub course_title: String,
    pub resource_id: Option<i64>,
    /// `missing` (needed now) or `soon` (the course is up next).
    pub level: &'static str,
    pub what: &'static str,
    pub text: String,
    pub fix: String,
}

#[derive(Debug, Default, Serialize)]
pub struct Summary {
    pub chosen: i64,
    pub have: i64,
    pub online: i64,
    pub missing: i64,
    pub soon: i64,
}

#[derive(Debug, Serialize)]
pub struct Library {
    pub folder: String,
    pub inbox: String,
    pub summary: Summary,
    pub problems: Vec<Problem>,
    pub courses: Vec<CourseResources>,
}

pub fn run(conn: &Connection, command: ResourceCommand) -> Result<Output> {
    match command {
        ResourceCommand::List { course } => {
            if let Some(course) = &course {
                course_title(conn, course)?;
            }
            let mut library = build(conn)?;
            if let Some(course) = &course {
                library.courses.retain(|item| &item.id == course);
            }
            Ok(Output::new(
                list_text(&library),
                serde_json::to_value(&library)?,
            ))
        }
        ResourceCommand::Check => {
            let library = build(conn)?;
            Ok(Output::new(
                check_text(&library),
                json!({ "summary": library.summary, "problems": library.problems }),
            ))
        }
        ResourceCommand::Add {
            course,
            title,
            author,
            edition,
            kind,
            level,
            role,
            why,
            url,
            chosen,
        } => {
            course_title(conn, &course)?;
            ensure!(!title.trim().is_empty(), "the title is empty");
            conn.execute(
                "INSERT INTO resources
                     (course_id, kind, author, title, edition, level, role, why, url, chosen, position)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                         (SELECT COALESCE(MAX(position), 0) + 1 FROM resources WHERE course_id = ?1))",
                params![
                    course,
                    name(kind),
                    author.trim(),
                    title.trim(),
                    edition.trim(),
                    level.map(name),
                    name(role),
                    why.trim(),
                    url.filter(|url| !url.trim().is_empty()),
                    chosen
                ],
            )
            .with_context(|| format!("adding '{title}' to {course} (is it there already?)"))?;
            let id = conn.last_insert_rowid();
            Ok(Output::new(
                format!("added resource #{id} to {course}"),
                json!({ "id": id, "course": course }),
            ))
        }
        ResourceCommand::Update {
            id,
            title,
            author,
            edition,
            kind,
            level,
            role,
            why,
            url,
            course,
        } => {
            ensure!(
                title.is_some()
                    || author.is_some()
                    || edition.is_some()
                    || kind.is_some()
                    || level.is_some()
                    || role.is_some()
                    || why.is_some()
                    || url.is_some()
                    || course.is_some(),
                "nothing to change; give at least one option"
            );
            ensure!(
                title
                    .as_deref()
                    .is_none_or(|title| !title.trim().is_empty()),
                "a resource needs a title"
            );
            found(conn, id)?;
            if let Some(course) = &course {
                course_title(conn, course)?;
            }
            let clear_url = url.as_deref().is_some_and(|url| url.trim().is_empty());
            let tx = conn.unchecked_transaction()?;
            tx.execute(
                "UPDATE resources SET
                     title = COALESCE(?2, title), author = COALESCE(?3, author),
                     edition = COALESCE(?4, edition), kind = COALESCE(?5, kind),
                     level = COALESCE(?6, level), role = COALESCE(?7, role),
                     why = COALESCE(?8, why),
                     url = CASE WHEN ?10 THEN NULL ELSE COALESCE(?9, url) END
                 WHERE id = ?1",
                params![
                    id,
                    title,
                    author,
                    edition,
                    kind.map(name),
                    level.map(name),
                    role.map(name),
                    why,
                    url,
                    clear_url
                ],
            )
            .context("another resource of this course has that author and title")?;
            if let Some(course) = &course {
                // The plan book belongs to the course it leaves, so the mark stays behind.
                tx.execute(
                    "UPDATE resources SET course_id = ?2, plan = 0,
                         position = (SELECT COALESCE(MAX(position), 0) + 1 FROM resources
                                     WHERE course_id = ?2)
                     WHERE id = ?1 AND course_id <> ?2",
                    params![id, course],
                )
                .context("that course already lists this author and title")?;
            }
            tx.commit()?;
            Ok(Output::new(
                format!("updated resource #{id}"),
                json!({ "id": id }),
            ))
        }
        ResourceCommand::Remove { id } => {
            let row = found(conn, id)?;
            conn.execute("DELETE FROM resources WHERE id = ?1", [id])?;
            Ok(Output::new(
                format!("removed resource #{id}, {}", row.label()),
                json!({ "id": id, "file_left": row.file }),
            ))
        }
        ResourceCommand::Choose { id } => choose(conn, id, true),
        ResourceCommand::Drop { id } => choose(conn, id, false),
        ResourceCommand::Follow { id } => {
            let row = found(conn, id)?;
            ensure!(
                row.kind == "book",
                "#{id} is not a book; the plan can only follow a book"
            );
            let tx = conn.unchecked_transaction()?;
            // The file of a studied course's plan book lives on the subject, so the old
            // plan book takes its file back before the mark moves.
            if let Some(subject) = &row.subject_id {
                tx.execute(
                    "UPDATE resources
                     SET file = (SELECT book_file FROM subjects WHERE id = ?2)
                     WHERE course_id = ?1 AND plan = 1",
                    params![row.course_id, subject],
                )?;
                tx.execute(
                    "UPDATE subjects SET book_file = (SELECT file FROM resources WHERE id = ?2)
                     WHERE id = ?1",
                    params![subject, id],
                )?;
            }
            tx.execute(
                "UPDATE resources SET plan = (id = ?2) WHERE course_id = ?1",
                params![row.course_id, id],
            )?;
            if row.subject_id.is_some() {
                tx.execute("UPDATE resources SET file = NULL WHERE id = ?1", [id])?;
            }
            tx.execute("UPDATE resources SET chosen = 1 WHERE id = ?1", [id])?;
            tx.commit()?;
            let note = if row.subject_id.is_some() {
                ". The sections listed for the subject are unchanged; reload them if the book differs"
            } else {
                ""
            };
            Ok(Output::new(
                format!(
                    "the plan for {} now follows {}{note}",
                    row.course_id,
                    row.label()
                ),
                json!({ "id": id, "course": row.course_id }),
            ))
        }
        ResourceCommand::File { id, path, filing } => file(conn, id, path.as_deref(), filing),
        ResourceCommand::Cite {
            id,
            university,
            course,
            url,
        } => {
            found(conn, id)?;
            ensure!(!university.trim().is_empty(), "the university is empty");
            conn.execute(
                "INSERT INTO resource_uses (resource_id, university, course, url)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (resource_id, university) DO UPDATE
                     SET course = excluded.course, url = excluded.url",
                params![id, university.trim(), course.trim(), url.trim()],
            )?;
            Ok(Output::new(
                format!("resource #{id} is used at {}", university.trim()),
                json!({ "id": id, "university": university.trim() }),
            ))
        }
        ResourceCommand::Uncite { id, university } => {
            found(conn, id)?;
            let changed = conn.execute(
                "DELETE FROM resource_uses WHERE resource_id = ?1 AND university = ?2",
                params![id, university.trim()],
            )?;
            ensure!(
                changed == 1,
                "resource #{id} has no entry for '{}'",
                university.trim()
            );
            Ok(Output::new(
                format!("removed {} from resource #{id}", university.trim()),
                json!({ "id": id }),
            ))
        }
        ResourceCommand::Move { id, place } => {
            let row = found(conn, id)?;
            let order: Vec<i64> = conn
                .prepare("SELECT id FROM resources WHERE course_id = ?1 ORDER BY position, id")?
                .query_map([&row.course_id], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let order = edit::reorder_ids(&order, id, &place, "resource")
                .with_context(|| format!("moving resource #{id} within {}", row.course_id))?;
            let tx = conn.unchecked_transaction()?;
            for (index, resource) in order.iter().enumerate() {
                tx.execute(
                    "UPDATE resources SET position = ?2 WHERE id = ?1",
                    params![resource, index + 1],
                )?;
            }
            tx.commit()?;
            let position = order.iter().position(|other| *other == id).unwrap_or(0) + 1;
            Ok(Output::new(
                format!(
                    "resource #{id} is now number {position} of {} for {}",
                    order.len(),
                    row.course_id
                ),
                json!({ "id": id, "position": position, "order": order }),
            ))
        }
        ResourceCommand::Scan => scan(conn),
        ResourceCommand::Import { file } => import(conn, &file),
    }
}

// ---- Reading ---------------------------------------------------------------

/// The stored row of one resource, with the course it belongs to.
struct Row {
    course_id: String,
    subject_id: Option<String>,
    kind: String,
    author: String,
    title: String,
    edition: String,
    /// Where the copy is, read from the subject for a studied course's plan book.
    file: Option<String>,
    plan: bool,
}

impl Row {
    fn label(&self) -> String {
        label(&self.author, &self.title)
    }

    /// True when the file is kept on the subject, where `maths setup` reads it.
    fn file_on_subject(&self) -> bool {
        self.plan && self.subject_id.is_some()
    }
}

fn label(author: &str, title: &str) -> String {
    if author.is_empty() {
        title.to_owned()
    } else {
        format!("{author}, {title}")
    }
}

/// The file of a resource: a studied course's plan book keeps it on the subject.
const FILE_SQL: &str = "CASE WHEN r.plan = 1 AND c.subject_id IS NOT NULL
                             THEN s.book_file ELSE r.file END";

fn found(conn: &Connection, id: i64) -> Result<Row> {
    conn.query_row(
        &format!(
            "SELECT r.course_id, c.subject_id, r.kind, r.author, r.title, r.edition, {FILE_SQL},
                    r.plan
             FROM resources r JOIN courses c ON c.id = r.course_id
                  LEFT JOIN subjects s ON s.id = c.subject_id
             WHERE r.id = ?1"
        ),
        [id],
        |row| {
            Ok(Row {
                course_id: row.get(0)?,
                subject_id: row.get(1)?,
                kind: row.get(2)?,
                author: row.get(3)?,
                title: row.get(4)?,
                edition: row.get(5)?,
                file: row.get(6)?,
                plan: row.get(7)?,
            })
        },
    )
    .optional()?
    .with_context(|| format!("no resource #{id}; see `maths resource list`"))
}

fn course_title(conn: &Connection, id: &str) -> Result<String> {
    conn.query_row("SELECT title FROM courses WHERE id = ?1", [id], |row| {
        row.get(0)
    })
    .optional()?
    .with_context(|| format!("no course '{id}'; see `maths course list`"))
}

pub fn folder() -> Result<PathBuf> {
    Ok(db::home()?.join("resources"))
}

/// Whether `file` is a link rather than a path on this Mac.
fn is_link(file: &str) -> bool {
    file.starts_with("http://") || file.starts_with("https://")
}

fn state(file: Option<&str>, url: Option<&str>) -> &'static str {
    match file {
        Some(file) if is_link(file) => "online",
        Some(file) if Path::new(file).is_file() => "have",
        Some(_) => "lost",
        None if url.is_some() => "online",
        None => "none",
    }
}

/// Everything the Resources page shows.
pub fn build(conn: &Connection) -> Result<Library> {
    let root = folder()?;
    let mut citations: BTreeMap<i64, Vec<Citation>> = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT resource_id, university, course, url FROM resource_uses
         ORDER BY resource_id, university",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        citations.entry(row.get(0)?).or_default().push(Citation {
            university: row.get(1)?,
            course: row.get(2)?,
            url: row.get(3)?,
        });
    }

    let mut by_course: BTreeMap<String, Vec<Resource>> = BTreeMap::new();
    let mut stmt = conn.prepare(&format!(
        "SELECT r.id, r.course_id, r.kind, r.author, r.title, r.edition, r.level, r.role, r.why,
                r.url, {FILE_SQL}, r.chosen, r.plan
         FROM resources r JOIN courses c ON c.id = r.course_id
              LEFT JOIN subjects s ON s.id = c.subject_id
         ORDER BY r.course_id, r.position, r.id"
    ))?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        let course: String = row.get(1)?;
        let kind: String = row.get(2)?;
        let url: Option<String> = row.get(9)?;
        let file: Option<String> = row.get(10)?;
        by_course.entry(course).or_default().push(Resource {
            id,
            state: state(file.as_deref(), url.as_deref()),
            kind,
            author: row.get(3)?,
            title: row.get(4)?,
            edition: row.get(5)?,
            level: row.get(6)?,
            role: row.get(7)?,
            why: row.get(8)?,
            url,
            file,
            chosen: row.get(11)?,
            plan: row.get(12)?,
            warning: None,
            used_at: citations.remove(&id).unwrap_or_default(),
        });
    }

    let mut library = Library {
        folder: root.display().to_string(),
        inbox: root.join(INBOX).display().to_string(),
        summary: Summary::default(),
        problems: Vec::new(),
        courses: Vec::new(),
    };
    for course in courses::list(conn)? {
        let mut resources = by_course.remove(&course.id).unwrap_or_default();
        for resource in &mut resources {
            if !resource.chosen {
                continue;
            }
            library.summary.chosen += 1;
            let absent = matches!(resource.state, "lost" | "none");
            match resource.state {
                "have" => library.summary.have += 1,
                "online" => library.summary.online += 1,
                _ => {}
            }
            // A chosen book is needed once its course is studied; the plan book of the
            // course up next is worth getting ahead of time. A file that has gone is
            // always worth saying.
            resource.warning = match (course.status.as_str(), absent) {
                ("now", true) => Some("missing"),
                ("next", true) if resource.plan => Some("soon"),
                (_, true) if resource.state == "lost" => Some("missing"),
                _ => None,
            };
            if let Some(level) = resource.warning {
                if level == "missing" {
                    library.summary.missing += 1;
                } else {
                    library.summary.soon += 1;
                }
                let name = label(&resource.author, &resource.title);
                library.problems.push(Problem {
                    course_id: course.id.clone(),
                    course_title: course.title.clone(),
                    resource_id: Some(resource.id),
                    level,
                    what: "book",
                    text: if resource.state == "lost" {
                        format!("The file for {name} is no longer where it was")
                    } else if level == "soon" {
                        format!("No copy of {name} yet; {} is up next", course.title)
                    } else {
                        format!("No copy of {name} on this Mac")
                    },
                    fix: format!("maths resource file {} <path>", resource.id),
                });
            }
        }
        let (checks, queued, watched) = match (&course.subject_id, course.status.as_str()) {
            (Some(subject), "now") => checks(conn, subject, &resources)?,
            _ => (Vec::new(), 0, 0),
        };
        for check in checks
            .iter()
            .filter(|check| !check.ok && check.level == "warn")
        {
            // A missing plan book is already listed from the resource itself.
            if check.what == "book"
                && resources
                    .iter()
                    .any(|item| item.plan && item.warning.is_some())
            {
                continue;
            }
            library.summary.missing += 1;
            library.problems.push(Problem {
                course_id: course.id.clone(),
                course_title: course.title.clone(),
                resource_id: None,
                level: "missing",
                what: check.what,
                text: if check.what == "book" {
                    format!("{}, for {}", check.text, course.title)
                } else {
                    check.text.clone()
                },
                fix: check.fix.clone(),
            });
        }
        library.courses.push(CourseResources {
            folder: root.join(&course.id).display().to_string(),
            id: course.id,
            title: course.title,
            phase: course.phase,
            phase_title: course.phase_title,
            strand: course.strand,
            status: course.status,
            subject_id: course.subject_id,
            resources,
            checks,
            videos_queued: queued,
            videos_watched: watched,
        });
    }
    library
        .problems
        .sort_by_key(|problem| u8::from(problem.level != "missing"));
    Ok(library)
}

/// What a subject being studied has been given, and what it still lacks.
fn checks(
    conn: &Connection,
    subject: &str,
    resources: &[Resource],
) -> Result<(Vec<Check>, i64, i64)> {
    let (book_file, thread): (Option<String>, Option<String>) = conn.query_row(
        "SELECT book_file, thread FROM subjects WHERE id = ?1",
        [subject],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let (sections, paged): (i64, i64) = conn.query_row(
        "SELECT COUNT(*), COUNT(page) FROM units WHERE subject_id = ?1",
        [subject],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let (queued, watched): (i64, i64) = conn.query_row(
        "SELECT COUNT(*) FILTER (WHERE status = 'todo'), COUNT(*) FILTER (WHERE status = 'done')
         FROM videos WHERE subject_id = ?1",
        [subject],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let plan = resources.iter().find(|resource| resource.plan);
    let book_state = match plan {
        Some(resource) => resource.state,
        None => state(book_file.as_deref(), None),
    };
    let mut list = Vec::new();
    list.push(Check {
        what: "book",
        ok: matches!(book_state, "have" | "online"),
        level: "warn",
        text: match book_state {
            "have" => "Book on this Mac".to_owned(),
            "online" => "Book opens from its link".to_owned(),
            "lost" => "The book's file is no longer where it was".to_owned(),
            _ => "No copy of the book on this Mac".to_owned(),
        },
        fix: match plan {
            Some(resource) => format!("maths resource file {} <path>", resource.id),
            None => format!("maths subject book {subject} <path>"),
        },
    });
    list.push(Check {
        what: "sections",
        ok: sections > 0,
        level: "warn",
        text: if sections > 0 {
            format!("{sections} sections listed")
        } else {
            "No sections listed, so nothing can be planned".to_owned()
        },
        fix: format!("maths unit add {subject} <label> <title>"),
    });
    // Page numbers only matter for a PDF, which opens at the section's page.
    let pdf = book_file
        .as_deref()
        .is_some_and(|file| file.to_lowercase().ends_with(".pdf"));
    if pdf && sections > 0 {
        list.push(Check {
            what: "pages",
            ok: paged == sections,
            level: "note",
            text: if paged == sections {
                "Every section opens at its page".to_owned()
            } else {
                format!("{paged} of {sections} sections have a page to open at")
            },
            fix: format!("maths unit page {subject} <label> <page>"),
        });
    }
    list.push(Check {
        what: "thread",
        ok: thread.is_some(),
        level: "note",
        text: if thread.is_some() {
            "Tutor thread linked".to_owned()
        } else {
            "No tutor thread linked".to_owned()
        },
        fix: format!("maths subject thread {subject} <link>"),
    });
    let series = resources
        .iter()
        .filter(|resource| resource.chosen && resource.kind != "book")
        .count();
    list.push(Check {
        what: "lectures",
        ok: queued + watched > 0 || series > 0,
        level: "note",
        text: if queued + watched > 0 {
            format!("{queued} lecture videos queued, {watched} watched")
        } else if series > 0 {
            "A lecture series is chosen, with no videos queued from it".to_owned()
        } else {
            "No lectures queued".to_owned()
        },
        fix: format!("maths video add {subject} <title> <url>"),
    });
    Ok((list, queued, watched))
}

fn mark(resource: &Resource) -> &'static str {
    match (resource.warning, resource.chosen, resource.state) {
        (Some(_), _, _) => "!",
        (None, true, "have") => "✓",
        (None, true, _) => "~",
        _ => " ",
    }
}

fn describe(resource: &Resource) -> String {
    let mut parts = Vec::new();
    if resource.plan {
        parts.push("the plan follows it".to_owned());
    } else if resource.chosen {
        parts.push("chosen".to_owned());
    }
    if resource.kind != "book" {
        parts.push(resource.kind.clone());
    }
    if let Some(level) = &resource.level {
        parts.push(level.clone());
    }
    parts.push(
        match (resource.state, resource.chosen) {
            ("have", _) => "on this Mac",
            ("lost", _) => "file gone",
            ("online", _) if resource.kind == "book" => "free online",
            ("online", _) => "online",
            (_, true) => "no copy",
            _ => "",
        }
        .to_owned(),
    );
    parts.retain(|part| !part.is_empty());
    parts.join(" · ")
}

fn list_text(library: &Library) -> String {
    let mut text = String::new();
    // Writing to a String cannot fail.
    for course in &library.courses {
        let _ = writeln!(text, "{} ({}) · {}", course.title, course.id, course.status);
        if course.resources.is_empty() {
            let _ = writeln!(text, "    nothing listed");
        }
        for resource in &course.resources {
            let edition = if resource.edition.is_empty() {
                String::new()
            } else {
                format!(" ({})", resource.edition)
            };
            let _ = writeln!(
                text,
                "  {} #{:<3} {}{edition}",
                mark(resource),
                resource.id,
                label(&resource.author, &resource.title)
            );
            let places: Vec<&str> = resource
                .used_at
                .iter()
                .map(|use_| use_.university.as_str())
                .collect();
            let detail = [describe(resource), places.join(", ")]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            if !detail.is_empty() {
                let _ = writeln!(text, "         {detail}");
            }
        }
        for check in course.checks.iter().filter(|check| !check.ok) {
            let _ = writeln!(
                text,
                "    {} {}",
                if check.level == "warn" { "!" } else { "-" },
                check.text
            );
        }
    }
    let _ = write!(
        text,
        "\n{} chosen: {} on this Mac, {} online, {} missing. Files live in {}",
        library.summary.chosen,
        library.summary.have,
        library.summary.online,
        library.summary.missing,
        library.folder
    );
    text
}

fn check_text(library: &Library) -> String {
    if library.problems.is_empty() {
        return "nothing is missing for the courses being studied".to_owned();
    }
    let mut text = String::new();
    for problem in &library.problems {
        // Writing to a String cannot fail.
        let _ = writeln!(
            text,
            "{} {}: {}\n    {}",
            if problem.level == "missing" { "!" } else { "-" },
            problem.course_title,
            problem.text,
            problem.fix
        );
    }
    text
}

// ---- Writing ---------------------------------------------------------------

fn choose(conn: &Connection, id: i64, chosen: bool) -> Result<Output> {
    let row = found(conn, id)?;
    ensure!(
        chosen || !row.plan,
        "the plan for {} follows #{id}; make it follow another book first with `maths resource follow`",
        row.course_id
    );
    conn.execute(
        "UPDATE resources SET chosen = ?2 WHERE id = ?1",
        params![id, chosen],
    )?;
    Ok(Output::new(
        format!(
            "{} {}",
            if chosen { "chose" } else { "dropped" },
            row.label()
        ),
        json!({ "id": id, "chosen": chosen }),
    ))
}

/// Characters a file name cannot hold on macOS, or that read badly in one.
fn file_safe(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|ch| match ch {
            '/' | ':' | '\\' => ',',
            ch if ch.is_control() => ' ',
            ch => ch,
        })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `Author - Title (edition).ext`, the name a resource's file is kept under.
fn file_name(row: &Row, extension: &str) -> String {
    let mut name = if row.author.is_empty() {
        file_safe(&row.title)
    } else {
        format!("{} - {}", file_safe(&row.author), file_safe(&row.title))
    };
    // Only the edition itself: research notes such as "(reprinted 1974)" stay out of the name.
    let edition = row.edition.split('(').next().unwrap_or("").trim();
    if !edition.is_empty() {
        let _ = write!(name, " ({})", file_safe(edition));
    }
    if extension.is_empty() {
        name
    } else {
        format!("{name}.{extension}")
    }
}

fn store_file(conn: &Connection, id: i64, row: &Row, file: Option<&str>) -> Result<()> {
    match (&row.subject_id, row.file_on_subject()) {
        (Some(subject), true) => conn.execute(
            "UPDATE subjects SET book_file = ?2 WHERE id = ?1",
            params![subject, file],
        )?,
        _ => conn.execute(
            "UPDATE resources SET file = ?2 WHERE id = ?1",
            params![id, file],
        )?,
    };
    Ok(())
}

/// Puts `source` in the course's folder under the resource's name and returns where it is.
fn file_away(row: &Row, source: &Path, filing: Filing) -> Result<PathBuf> {
    let source = fs::canonicalize(source)
        .with_context(|| format!("{} is not a file that can be read", source.display()))?;
    ensure!(source.is_file(), "{} is not a file", source.display());
    let root = folder()?;
    let folder = root.join(&row.course_id);
    // A file already in the course's folder is in its place.
    if filing == Filing::Keep || source.parent() == fs::canonicalize(&folder).ok().as_deref() {
        return Ok(source);
    }
    fs::create_dir_all(&folder).with_context(|| format!("creating {}", folder.display()))?;
    let extension = source
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("");
    let target = folder.join(file_name(row, extension));
    ensure!(
        !target.exists(),
        "{} is already there; remove it, or attach it with `--filing keep`",
        target.display()
    );
    if filing == Filing::Move && fs::rename(&source, &target).is_ok() {
        return Ok(target);
    }
    // Copied beside its place first, so a full disk or a pulled cable leaves no broken book there.
    let partial = target.with_extension("partial");
    fs::copy(&source, &partial)
        .and_then(|_| fs::rename(&partial, &target))
        .inspect_err(|_| drop(fs::remove_file(&partial)))
        .with_context(|| format!("copying {} to {}", source.display(), target.display()))?;
    if filing == Filing::Move {
        fs::remove_file(&source)
            .with_context(|| format!("removing {} after copying it", source.display()))?;
    }
    Ok(target)
}

fn file(conn: &Connection, id: i64, path: Option<&Path>, filing: Filing) -> Result<Output> {
    let row = found(conn, id)?;
    let Some(path) = path else {
        store_file(conn, id, &row, None)?;
        return Ok(Output::new(
            format!("detached the file from {}", row.label()),
            json!({ "id": id, "file": null, "file_left": row.file }),
        ));
    };
    let target = file_away(&row, path, filing)?;
    let stored = target.display().to_string();
    store_file(conn, id, &row, Some(&stored))?;
    conn.execute("UPDATE resources SET chosen = 1 WHERE id = ?1", [id])?;
    Ok(Output::new(
        format!("{} is at {stored}", row.label()),
        json!({ "id": id, "file": stored }),
    ))
}

/// Lowercase words of letters and digits, for matching a file name to a book.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Words too common in book titles to tell one book from another.
const COMMON: [&str; 12] = [
    "introduction",
    "course",
    "first",
    "with",
    "theory",
    "edition",
    "volume",
    "part",
    "from",
    "principles",
    "elements",
    "lectures",
];

/// How well a file name fits a book: 0 when it does not name the author.
fn fit(file_words: &[String], author: &str, title: &str) -> usize {
    let surnames = words(author);
    let Some(surname) = surnames.iter().find(|word| word.len() > 2) else {
        return 0;
    };
    if !file_words.contains(surname) {
        return 0;
    }
    words(title)
        .iter()
        .filter(|word| word.len() >= 4 && !COMMON.contains(&word.as_str()))
        .filter(|word| file_words.contains(word))
        .count()
}

fn scan(conn: &Connection) -> Result<Output> {
    let root = folder()?;
    fs::create_dir_all(root.join(INBOX))
        .with_context(|| format!("creating {}", root.join(INBOX).display()))?;
    let library = build(conn)?;
    let mut attached: Vec<PathBuf> = library
        .courses
        .iter()
        .flat_map(|course| &course.resources)
        .filter_map(|resource| resource.file.as_deref())
        .filter_map(|file| fs::canonicalize(file).ok())
        .collect();

    let mut linked = Vec::new();
    let mut unknown = Vec::new();
    // Books given a file by this scan, so a second file cannot claim the same book.
    let mut taken: Vec<i64> = Vec::new();
    let mut folders: Vec<PathBuf> = fs::read_dir(&root)
        .with_context(|| format!("reading {}", root.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir())
        .collect();
    folders.sort();
    for folder in folders {
        let Some(folder_name) = folder.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let inbox = folder_name == INBOX;
        let mut files: Vec<PathBuf> = fs::read_dir(&folder)?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_file())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| !name.starts_with('.'))
            })
            .collect();
        files.sort();
        for path in files {
            let real = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if attached.contains(&real) {
                continue;
            }
            let file_words = words(
                path.file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or(""),
            );
            // A file in a course's folder can only be one of that course's books.
            let mut fits: Vec<(usize, i64)> = library
                .courses
                .iter()
                .filter(|course| inbox || course.id == folder_name)
                .flat_map(|course| &course.resources)
                .filter(|resource| resource.kind == "book" && resource.state != "have")
                .filter(|resource| !taken.contains(&resource.id))
                .map(|resource| {
                    (
                        fit(&file_words, &resource.author, &resource.title),
                        resource.id,
                    )
                })
                .filter(|(score, _)| *score > 0)
                .collect();
            fits.sort_by(|left, right| right.0.cmp(&left.0));
            let best = match fits.as_slice() {
                [only] => Some(only.1),
                [first, second, ..] if first.0 > second.0 => Some(first.1),
                _ => None,
            };
            let Some(id) = best else {
                unknown.push(path.display().to_string());
                continue;
            };
            let row = found(conn, id)?;
            let filing = if inbox { Filing::Move } else { Filing::Keep };
            let target = file_away(&row, &path, filing)?;
            let stored = target.display().to_string();
            store_file(conn, id, &row, Some(&stored))?;
            conn.execute("UPDATE resources SET chosen = 1 WHERE id = ?1", [id])?;
            taken.push(id);
            attached.push(fs::canonicalize(&target).unwrap_or(target));
            linked.push(json!({ "id": id, "book": row.label(), "file": stored }));
        }
    }

    let mut text = String::new();
    // Writing to a String cannot fail.
    for item in &linked {
        let _ = writeln!(
            text,
            "attached {} to #{} {}",
            item["file"].as_str().unwrap_or(""),
            item["id"],
            item["book"].as_str().unwrap_or("")
        );
    }
    for path in &unknown {
        let _ = writeln!(
            text,
            "no book matches {path}; attach it with `maths resource file <id> <path>`"
        );
    }
    if text.is_empty() {
        text = format!("nothing new in {}", root.display());
    }
    Ok(Output::new(
        text,
        json!({ "attached": linked, "unmatched": unknown }),
    ))
}

// ---- Import ----------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct ImportFile {
    courses: Vec<ImportCourse>,
}

#[derive(Debug, Deserialize)]
struct ImportCourse {
    id: String,
    #[serde(default)]
    books: Vec<ImportBook>,
    #[serde(default)]
    lectures: Vec<ImportLecture>,
}

#[derive(Debug, Deserialize)]
struct ImportBook {
    #[serde(default)]
    author: String,
    title: String,
    #[serde(default)]
    edition: String,
    level: Option<String>,
    #[serde(default)]
    role: String,
    #[serde(default)]
    why: String,
    free_url: Option<String>,
    #[serde(default)]
    used_at: Vec<Citation>,
    /// The learner's own choices, when the file records them.
    #[serde(default)]
    chosen: bool,
    #[serde(default)]
    plan: bool,
}

#[derive(Debug, Deserialize)]
struct ImportLecture {
    title: String,
    #[serde(default)]
    provider: String,
    url: Option<String>,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    why: String,
    #[serde(default)]
    chosen: bool,
}

/// Adds or updates one resource by course, author and title, and returns its id.
#[allow(clippy::too_many_arguments)]
fn upsert(
    conn: &Connection,
    course: &str,
    kind: &str,
    author: &str,
    title: &str,
    edition: &str,
    level: Option<&str>,
    role: &str,
    why: &str,
    url: Option<&str>,
) -> Result<(i64, bool)> {
    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM resources WHERE course_id = ?1 AND author = ?2 AND title = ?3",
            params![course, author, title],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = existing {
        conn.execute(
            "UPDATE resources SET kind = ?2, edition = ?3, level = ?4, role = ?5, why = ?6, url = ?7
             WHERE id = ?1",
            params![id, kind, edition, level, role, why, url],
        )?;
        return Ok((id, false));
    }
    conn.execute(
        "INSERT INTO resources (course_id, kind, author, title, edition, level, role, why, url, position)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9,
                 (SELECT COALESCE(MAX(position), 0) + 1 FROM resources WHERE course_id = ?1))",
        params![course, kind, author, title, edition, level, role, why, url],
    )
    .with_context(|| format!("adding '{title}' to {course}"))?;
    Ok((conn.last_insert_rowid(), true))
}

fn import(conn: &Connection, file: &Path) -> Result<Output> {
    let text = fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    let data: ImportFile = serde_json::from_str(&text)
        .with_context(|| format!("{} is not the expected JSON", file.display()))?;
    let tx = conn.unchecked_transaction()?;
    let (mut added, mut updated) = (0, 0);
    let mut unknown = Vec::new();
    for course in &data.courses {
        if course_title(&tx, &course.id).is_err() {
            unknown.push(course.id.clone());
            continue;
        }
        for book in &course.books {
            let level = book
                .level
                .as_deref()
                .filter(|level| matches!(*level, "gentle" | "standard" | "demanding"));
            let role = match book.role.as_str() {
                role @ ("main" | "problems" | "reference") => role,
                _ => "alternative",
            };
            let (id, new) = upsert(
                &tx,
                &course.id,
                "book",
                book.author.trim(),
                book.title.trim(),
                book.edition.trim(),
                level,
                role,
                book.why.trim(),
                book.free_url.as_deref().filter(|url| !url.is_empty()),
            )?;
            if new {
                added += 1;
            } else {
                updated += 1;
            }
            tx.execute("DELETE FROM resource_uses WHERE resource_id = ?1", [id])?;
            for citation in &book.used_at {
                tx.execute(
                    "INSERT INTO resource_uses (resource_id, university, course, url)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT (resource_id, university) DO UPDATE
                         SET course = course || '; ' || excluded.course",
                    params![id, citation.university, citation.course, citation.url],
                )?;
            }
            // The file's choices only add: importing again never drops what the learner chose.
            if book.chosen || book.plan {
                tx.execute("UPDATE resources SET chosen = 1 WHERE id = ?1", [id])?;
            }
            if book.plan {
                let has_plan: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM resources WHERE course_id = ?1 AND plan = 1)",
                    [&course.id],
                    |row| row.get(0),
                )?;
                if !has_plan {
                    tx.execute("UPDATE resources SET plan = 1 WHERE id = ?1", [id])?;
                }
            }
        }
        for lecture in &course.lectures {
            let kind = if lecture.kind == "notes" {
                "notes"
            } else {
                "video"
            };
            let (id, new) = upsert(
                &tx,
                &course.id,
                kind,
                lecture.provider.trim(),
                lecture.title.trim(),
                "",
                None,
                "alternative",
                lecture.why.trim(),
                lecture.url.as_deref().filter(|url| !url.is_empty()),
            )?;
            if new {
                added += 1;
            } else {
                updated += 1;
            }
            if lecture.chosen {
                tx.execute("UPDATE resources SET chosen = 1 WHERE id = ?1", [id])?;
            }
        }
    }
    tx.commit()?;
    let mut text = format!("imported {added} new resources, updated {updated}");
    if !unknown.is_empty() {
        let _ = write!(text, "; skipped unknown courses: {}", unknown.join(", "));
    }
    Ok(Output::new(
        text,
        json!({ "added": added, "updated": updated, "unknown_courses": unknown }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_words(name: &str) -> Vec<String> {
        words(name)
    }

    #[test]
    fn a_file_fits_the_book_it_names() {
        let file = file_words("Axler - Linear Algebra Done Right (4th ed)");
        assert_eq!(fit(&file, "Axler", "Linear Algebra Done Right"), 4);
        assert_eq!(fit(&file, "Treil", "Linear Algebra Done Wrong"), 0);
    }

    #[test]
    fn a_file_needs_a_title_word_as_well_as_the_author() {
        let file = file_words("Axler - Measure, Integration & Real Analysis");
        assert_eq!(fit(&file, "Axler", "Linear Algebra Done Right"), 0);
        assert_eq!(
            fit(&file, "Axler", "Measure, Integration & Real Analysis"),
            4
        );
    }

    #[test]
    fn common_title_words_do_not_count() {
        let file = file_words("Rudin Principles Introduction Course");
        assert_eq!(fit(&file, "Rudin", "Principles of a First Course"), 0);
    }

    #[test]
    fn a_resource_is_filed_under_author_title_and_edition() {
        let row = Row {
            course_id: "calc".to_owned(),
            subject_id: None,
            kind: "book".to_owned(),
            author: "Spivak".to_owned(),
            title: "Calculus: A/B".to_owned(),
            edition: "4th, 2008".to_owned(),
            file: None,
            plan: false,
        };
        assert_eq!(
            file_name(&row, "pdf"),
            "Spivak - Calculus, A,B (4th, 2008).pdf"
        );
    }

    #[test]
    fn a_link_is_online_and_a_missing_path_is_lost() {
        assert_eq!(state(Some("https://example.org/book.pdf"), None), "online");
        assert_eq!(state(Some("/nonexistent/book.pdf"), None), "lost");
        assert_eq!(state(None, Some("https://example.org")), "online");
        assert_eq!(state(None, None), "none");
    }
}
