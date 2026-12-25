//! Renaming, reordering and deleting what the other commands add.

use std::fmt::Write as _;

use anyhow::{bail, ensure, Context, Result};
use chrono::NaiveDate;
use clap::{Args, Subcommand};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::{
    commands::Output,
    db,
    model::{name, Difficulty, Role, SessionKind, TestKind},
    rules,
};

/// Where a moved item goes among its neighbours.
#[derive(Debug, Args)]
#[group(required = true, multiple = false)]
pub struct Place {
    /// Put it first.
    #[arg(long)]
    first: bool,
    /// Put it last.
    #[arg(long)]
    last: bool,
    /// Put it just before this one.
    #[arg(long, value_name = "OTHER")]
    before: Option<String>,
    /// Put it just after this one.
    #[arg(long, value_name = "OTHER")]
    after: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum Target<T> {
    First,
    Last,
    Before(T),
    After(T),
}

impl Place {
    /// Reads the place, turning the neighbour's name into its key with `key`.
    fn target<T>(&self, key: impl Fn(&str) -> Result<T>) -> Result<Target<T>> {
        Ok(match (&self.before, &self.after) {
            (Some(other), _) => Target::Before(key(other)?),
            (_, Some(other)) => Target::After(key(other)?),
            _ if self.first => Target::First,
            _ => Target::Last,
        })
    }
}

/// The order after `item` moves to `target`. `order` is the current order.
fn reorder<T: PartialEq + Clone>(order: &[T], item: &T, target: &Target<T>) -> Result<Vec<T>> {
    let mut rest: Vec<T> = order.iter().filter(|key| *key != item).cloned().collect();
    ensure!(
        rest.len() + 1 == order.len(),
        "the item to move is not in the list"
    );
    let index = match target {
        Target::First => 0,
        Target::Last => rest.len(),
        Target::Before(other) | Target::After(other) => {
            ensure!(other != item, "an item cannot be placed next to itself");
            let found = rest
                .iter()
                .position(|key| key == other)
                .context("the neighbour is not in the same list")?;
            found + usize::from(matches!(target, Target::After(_)))
        }
    };
    rest.insert(index, item.clone());
    Ok(rest)
}

fn nothing_given(given: &[bool]) -> Result<()> {
    ensure!(
        given.iter().any(|given| *given),
        "nothing to change: give at least one option (see --help)"
    );
    Ok(())
}

// ---- Subjects --------------------------------------------------------------

pub fn subject_update(
    conn: &Connection,
    id: &str,
    new_name: Option<String>,
    book_title: Option<String>,
    role: Option<Role>,
) -> Result<Output> {
    db::subject_name(conn, id)?;
    nothing_given(&[new_name.is_some(), book_title.is_some(), role.is_some()])?;
    conn.execute(
        "UPDATE subjects SET name = COALESCE(?2, name), book = COALESCE(?3, book),
                role = COALESCE(?4, role)
         WHERE id = ?1",
        params![id, new_name, book_title, role.map(name)],
    )?;
    Ok(Output::new(
        format!("subject {id} updated"),
        json!({ "id": id }),
    ))
}

pub fn subject_move(conn: &Connection, id: &str, place: &Place) -> Result<Output> {
    db::subject_name(conn, id)?;
    let target = place.target(|other| {
        db::subject_name(conn, other)?;
        Ok(other.to_owned())
    })?;
    let order: Vec<String> = conn
        .prepare("SELECT id FROM subjects ORDER BY position")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let order = reorder(&order, &id.to_owned(), &target)?;
    let tx = conn.unchecked_transaction()?;
    for (index, subject) in order.iter().enumerate() {
        tx.execute(
            "UPDATE subjects SET position = ?2 WHERE id = ?1",
            params![subject, index + 1],
        )?;
    }
    tx.commit()?;
    Ok(Output::new(
        format!("subjects are now: {}", order.join(", ")),
        json!({ "order": order }),
    ))
}

pub fn subject_remove(conn: &Connection, id: &str, force: bool) -> Result<Output> {
    db::subject_name(conn, id)?;
    let count =
        |sql: &str| -> rusqlite::Result<i64> { conn.query_row(sql, [id], |row| row.get(0)) };
    let units = count("SELECT COUNT(*) FROM units WHERE subject_id = ?1")?;
    let sessions = count("SELECT COUNT(*) FROM sessions WHERE subject_id = ?1")?;
    ensure!(
        force || sessions == 0,
        "{id} has logged sessions ({sessions}); add --force to delete them with the subject"
    );
    // One command deletes a whole subject, so the store is copied first.
    let backup = db::home()?
        .join("data")
        .join(format!("maths.before-removing-{id}.db"));
    // An earlier copy is replaced only once the new one is complete.
    let partial = backup.with_extension("db.partial");
    if partial.exists() {
        std::fs::remove_file(&partial)
            .with_context(|| format!("replacing {}", partial.display()))?;
    }
    conn.execute("VACUUM INTO ?1", [partial.to_string_lossy()])
        .with_context(|| format!("copying the store to {}", partial.display()))?;
    std::fs::rename(&partial, &backup)
        .with_context(|| format!("replacing {}", backup.display()))?;

    let tx = conn.unchecked_transaction()?;
    for sql in [
        "DELETE FROM exercises WHERE unit_id IN (SELECT id FROM units WHERE subject_id = ?1)",
        "DELETE FROM videos WHERE subject_id = ?1",
        "DELETE FROM units WHERE subject_id = ?1",
        "DELETE FROM tests WHERE subject_id = ?1",
        "DELETE FROM skills WHERE subject_id = ?1",
        "DELETE FROM sessions WHERE subject_id = ?1",
        "DELETE FROM schedule WHERE subject_id = ?1",
        "DELETE FROM day_blocks WHERE subject_id = ?1",
        "UPDATE courses SET subject_id = NULL WHERE subject_id = ?1",
        "DELETE FROM subjects WHERE id = ?1",
    ] {
        tx.execute(sql, [id])?;
    }
    tx.commit()?;
    Ok(Output::new(
        format!(
            "removed subject {id} (sections: {units}, sessions: {sessions}); the store as it was is in {}",
            backup.display()
        ),
        json!({ "id": id, "units": units, "sessions": sessions, "backup": backup }),
    ))
}

// ---- Units -----------------------------------------------------------------

pub fn unit_update(
    conn: &Connection,
    subject: &str,
    label: &str,
    new_label: Option<String>,
    title: Option<String>,
    chapter: Option<String>,
) -> Result<Output> {
    let id = db::unit_id(conn, subject, label)?;
    nothing_given(&[new_label.is_some(), title.is_some(), chapter.is_some()])?;
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE units SET label = COALESCE(?2, label), title = COALESCE(?3, title),
                chapter = COALESCE(?4, chapter)
         WHERE id = ?1",
        params![id, new_label, title, chapter],
    )
    .with_context(|| format!("changing {subject} {label} (is the new label already used?)"))?;
    if let Some(chapter) = &chapter {
        rules::follow_renamed_chapters(&tx, subject, chapter)?;
    }
    tx.commit()?;
    let label = new_label.as_deref().unwrap_or(label);
    Ok(Output::new(
        format!("{subject} {label} updated"),
        json!({ "subject": subject, "label": label }),
    ))
}

pub fn unit_move(conn: &Connection, subject: &str, label: &str, place: &Place) -> Result<Output> {
    let id = db::unit_id(conn, subject, label)?;
    let target = place.target(|other| db::unit_id(conn, subject, other))?;
    let order: Vec<i64> = conn
        .prepare("SELECT id FROM units WHERE subject_id = ?1 ORDER BY position")?
        .query_map([subject], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let order = reorder(&order, &id, &target)?;
    let tx = conn.unchecked_transaction()?;
    for (index, unit) in order.iter().enumerate() {
        tx.execute(
            "UPDATE units SET position = ?2 WHERE id = ?1",
            params![unit, index + 1],
        )?;
    }
    tx.commit()?;
    let position = order.iter().position(|unit| *unit == id).unwrap_or(0) + 1;
    Ok(Output::new(
        format!(
            "{subject} {label} is now section {position} of {}",
            order.len()
        ),
        json!({ "subject": subject, "label": label, "position": position }),
    ))
}

pub fn unit_remove(conn: &Connection, subject: &str, label: &str, force: bool) -> Result<Output> {
    let id = db::unit_id(conn, subject, label)?;
    let (exercises, marked): (i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(status != 'assigned'), 0) FROM exercises WHERE unit_id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    ensure!(
        force || marked == 0,
        "{subject} {label} has marked exercises ({marked}); add --force to delete them with the section"
    );
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM exercises WHERE unit_id = ?1", [id])?;
    tx.execute("UPDATE videos SET unit_id = NULL WHERE unit_id = ?1", [id])?;
    tx.execute("DELETE FROM units WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(Output::new(
        format!("removed {subject} {label} (exercises: {exercises})"),
        json!({ "subject": subject, "label": label, "exercises": exercises }),
    ))
}

// ---- Exercises -------------------------------------------------------------

pub fn exercise_update(
    conn: &Connection,
    subject: &str,
    unit: &str,
    label: &str,
    new_label: Option<String>,
    difficulty: Option<Difficulty>,
) -> Result<Output> {
    let unit_id = db::unit_id(conn, subject, unit)?;
    nothing_given(&[new_label.is_some(), difficulty.is_some()])?;
    let changed = conn
        .execute(
            "UPDATE exercises SET label = COALESCE(?3, label), difficulty = COALESCE(?4, difficulty)
             WHERE unit_id = ?1 AND label = ?2",
            params![unit_id, label, new_label, difficulty.map(name)],
        )
        .with_context(|| format!("changing exercise {label} (is the new label already used?)"))?;
    ensure!(
        changed == 1,
        "no exercise '{label}' in {subject} {unit}; see `maths exercise list {subject} --unit {unit}`"
    );
    let label = new_label.as_deref().unwrap_or(label);
    Ok(Output::new(
        format!("{subject} {unit} exercise {label} updated"),
        json!({ "subject": subject, "unit": unit, "label": label }),
    ))
}

pub fn exercise_unmark(
    conn: &Connection,
    subject: &str,
    unit: &str,
    label: &str,
    today: NaiveDate,
) -> Result<Output> {
    let unit_id = db::unit_id(conn, subject, unit)?;
    let changed = conn.execute(
        "UPDATE exercises SET status = 'assigned', updated_on = ?3 WHERE unit_id = ?1 AND label = ?2",
        params![unit_id, label, today.to_string()],
    )?;
    ensure!(
        changed == 1,
        "no exercise '{label}' in {subject} {unit}; see `maths exercise list {subject} --unit {unit}`"
    );
    Ok(Output::new(
        format!("{subject} {unit} exercise {label} is back to assigned"),
        json!({ "subject": subject, "unit": unit, "label": label, "status": "assigned" }),
    ))
}

// ---- Videos ----------------------------------------------------------------

fn video_subject(conn: &Connection, id: i64) -> Result<String> {
    conn.query_row("SELECT subject_id FROM videos WHERE id = ?1", [id], |row| {
        row.get(0)
    })
    .optional()?
    .with_context(|| format!("no video #{id}; see `maths video list --all`"))
}

/// Links a video to one of its subject's sections, or to none.
pub fn video_unit(conn: &Connection, id: i64, unit: Option<&str>) -> Result<()> {
    let subject = video_subject(conn, id)?;
    let unit_id = unit
        .map(|label| db::unit_id(conn, &subject, label))
        .transpose()?;
    conn.execute(
        "UPDATE videos SET unit_id = ?2 WHERE id = ?1",
        params![id, unit_id],
    )?;
    Ok(())
}

pub fn video_remove(conn: &Connection, id: i64) -> Result<Output> {
    video_subject(conn, id)?;
    conn.execute("DELETE FROM videos WHERE id = ?1", [id])?;
    Ok(Output::new(
        format!("removed video #{id}"),
        json!({ "id": id }),
    ))
}

pub fn video_move(conn: &Connection, id: i64, place: &Place) -> Result<Output> {
    let subject = video_subject(conn, id)?;
    let target = place.target(|other| {
        other
            .trim_start_matches('#')
            .parse::<i64>()
            .with_context(|| format!("'{other}' is not a video id"))
    })?;
    let order: Vec<i64> = conn
        .prepare("SELECT id FROM videos WHERE subject_id = ?1 ORDER BY position")?
        .query_map([&subject], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let order = reorder(&order, &id, &target)
        .with_context(|| format!("moving video #{id} among the videos of {subject}"))?;
    let tx = conn.unchecked_transaction()?;
    for (index, video) in order.iter().enumerate() {
        tx.execute(
            "UPDATE videos SET position = ?2 WHERE id = ?1",
            params![video, index + 1],
        )?;
    }
    tx.commit()?;
    let position = order.iter().position(|video| *video == id).unwrap_or(0) + 1;
    Ok(Output::new(
        format!(
            "video #{id} is now number {position} of {} for {subject}",
            order.len()
        ),
        json!({ "id": id, "position": position, "order": order }),
    ))
}

/// The order of numbered items after `id` moves to `place`; `what` names them in errors.
pub(crate) fn reorder_ids(order: &[i64], id: i64, place: &Place, what: &str) -> Result<Vec<i64>> {
    let target = place.target(|other| {
        other
            .trim_start_matches('#')
            .parse::<i64>()
            .with_context(|| format!("'{other}' is not a {what} id"))
    })?;
    reorder(order, &id, &target)
}

// ---- Tests -----------------------------------------------------------------

pub fn test_update(
    conn: &Connection,
    id: i64,
    title: Option<String>,
    kind: Option<TestKind>,
    subject: Option<String>,
    no_subject: bool,
) -> Result<Output> {
    nothing_given(&[
        title.is_some(),
        kind.is_some(),
        subject.is_some(),
        no_subject,
    ])?;
    if let Some(subject) = &subject {
        db::subject_name(conn, subject)?;
    }
    let changed = conn.execute(
        "UPDATE tests SET title = COALESCE(?2, title), kind = COALESCE(?3, kind),
                subject_id = CASE WHEN ?5 THEN NULL ELSE COALESCE(?4, subject_id) END
         WHERE id = ?1",
        params![id, title, kind.map(name), subject, no_subject],
    )?;
    ensure!(changed == 1, "no test #{id}; see `maths test list --all`");
    Ok(Output::new(
        format!("test #{id} updated"),
        json!({ "id": id }),
    ))
}

pub fn test_reopen(conn: &Connection, id: i64) -> Result<Output> {
    let changed = conn.execute(
        "UPDATE tests SET status = 'upcoming', score = NULL, taken_on = NULL WHERE id = ?1",
        [id],
    )?;
    ensure!(changed == 1, "no test #{id}; see `maths test list --all`");
    Ok(Output::new(
        format!("test #{id} is upcoming again"),
        json!({ "id": id, "status": "upcoming" }),
    ))
}

// ---- Skills ----------------------------------------------------------------

pub fn skill_remove(conn: &Connection, subject: &str, skill: &str) -> Result<Output> {
    db::subject_name(conn, subject)?;
    let changed = conn.execute(
        "DELETE FROM skills WHERE subject_id = ?1 AND name = ?2",
        params![subject, skill],
    )?;
    ensure!(
        changed == 1,
        "no skill '{skill}' in {subject}; see `maths skill list --subject {subject}`"
    );
    Ok(Output::new(
        format!("removed skill {skill} from {subject}"),
        json!({ "subject": subject, "name": skill }),
    ))
}

// ---- Sessions --------------------------------------------------------------

#[derive(Debug, Subcommand)]
pub enum SessionCommand {
    /// List logged sessions, newest first.
    List {
        /// Only this day, YYYY-MM-DD.
        #[arg(long)]
        day: Option<NaiveDate>,
        /// Only this subject, or `review`.
        #[arg(long)]
        subject: Option<String>,
        #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(i64).range(1..))]
        limit: i64,
    },
    /// Change a logged session. Only the options given are changed.
    Update {
        id: i64,
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..=600))]
        minutes: Option<i64>,
        /// Which of the day's blocks it was.
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        block: Option<i64>,
        /// The session belongs to no block.
        #[arg(long, conflicts_with = "block")]
        no_block: bool,
        /// YYYY-MM-DD.
        #[arg(long)]
        day: Option<NaiveDate>,
        #[arg(long, value_enum)]
        kind: Option<SessionKind>,
        #[arg(long)]
        note: Option<String>,
    },
    /// Delete a session. Same as `maths unlog`.
    Remove { id: i64 },
}

pub fn session(conn: &Connection, command: SessionCommand) -> Result<Output> {
    match command {
        SessionCommand::List {
            day,
            subject,
            limit,
        } => {
            let review = subject.as_deref() == Some("review");
            if let Some(subject) = subject.as_deref().filter(|_| !review) {
                db::subject_name(conn, subject)?;
            }
            let mut stmt = conn.prepare(
                "SELECT id, day, block, subject_id, minutes, kind, note FROM sessions
                 WHERE (?1 IS NULL OR day = ?1)
                   AND (?2 IS NULL OR subject_id = ?2 OR (?3 AND subject_id IS NULL))
                 ORDER BY day DESC, id DESC LIMIT ?4",
            )?;
            let day = day.map(|day| day.to_string());
            let mut rows = stmt.query(params![day, subject, review, limit])?;
            let mut text = String::new();
            let mut list = Vec::new();
            while let Some(row) = rows.next()? {
                let id: i64 = row.get(0)?;
                let day: String = row.get(1)?;
                let block: Option<i64> = row.get(2)?;
                let subject: Option<String> = row.get(3)?;
                let minutes: i64 = row.get(4)?;
                let (kind, note): (String, String) = (row.get(5)?, row.get(6)?);
                let _ = writeln!(
                    text,
                    "#{id:<4} {day} block {} [{}] {minutes} min {kind} {note}",
                    block.map_or_else(|| "-".to_owned(), |block| block.to_string()),
                    subject.as_deref().unwrap_or("review"),
                );
                list.push(json!({
                    "id": id, "day": day, "block": block, "subject_id": subject,
                    "minutes": minutes, "kind": kind, "note": note
                }));
            }
            if text.is_empty() {
                text.push_str("no sessions");
            }
            Ok(Output::new(text, Value::Array(list)))
        }
        SessionCommand::Update {
            id,
            minutes,
            block,
            no_block,
            day,
            kind,
            note,
        } => {
            nothing_given(&[
                minutes.is_some(),
                block.is_some(),
                no_block,
                day.is_some(),
                kind.is_some(),
                note.is_some(),
            ])?;
            let subject: Option<Option<String>> = conn
                .query_row(
                    "SELECT subject_id FROM sessions WHERE id = ?1",
                    [id],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(subject) = subject else {
                bail!("no session #{id}; see `maths session list`");
            };
            if let Some(kind) = kind {
                ensure!(
                    (kind == SessionKind::Review) == subject.is_none(),
                    "a review session has no subject, and a subject's session is study or tutor"
                );
            }
            conn.execute(
                "UPDATE sessions SET minutes = COALESCE(?2, minutes),
                        block = CASE WHEN ?4 THEN NULL ELSE COALESCE(?3, block) END,
                        day = COALESCE(?5, day), kind = COALESCE(?6, kind), note = COALESCE(?7, note)
                 WHERE id = ?1",
                params![
                    id,
                    minutes,
                    block,
                    no_block,
                    day.map(|day| day.to_string()),
                    kind.map(name),
                    note
                ],
            )?;
            Ok(Output::new(
                format!("session #{id} updated"),
                json!({ "session_id": id }),
            ))
        }
        SessionCommand::Remove { id } => crate::commands::unlog(conn, id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reorder_moves_an_item_to_each_kind_of_place() {
        let order = ["a", "b", "c", "d"];
        fn moved(item: &'static str, target: Target<&'static str>) -> Vec<&'static str> {
            reorder(&["a", "b", "c", "d"], &item, &target).unwrap()
        }
        assert_eq!(moved("c", Target::First), ["c", "a", "b", "d"]);
        assert_eq!(moved("a", Target::Last), ["b", "c", "d", "a"]);
        assert_eq!(moved("d", Target::Before("b")), ["a", "d", "b", "c"]);
        assert_eq!(moved("a", Target::After("c")), ["b", "c", "a", "d"]);
        // Already in place: nothing changes.
        assert_eq!(moved("b", Target::After("a")), order);
    }

    #[test]
    fn reorder_rejects_a_neighbour_from_another_list() {
        let order = ["a", "b"];
        assert!(reorder(&order, &"a", &Target::Before("z")).is_err());
        assert!(reorder(&order, &"a", &Target::After("a")).is_err());
        assert!(reorder(&order, &"z", &Target::First).is_err());
    }
}
