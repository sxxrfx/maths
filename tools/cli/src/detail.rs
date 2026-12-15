//! Everything the app's subject and deadline pages list: units, exercises, skills, videos, tests.

use anyhow::Result;
use rusqlite::Connection;
use serde::Serialize;

use crate::dashboard::youtube_thumbnail;

#[derive(Debug, Serialize)]
pub struct Detail {
    pub subjects: Vec<SubjectDetail>,
    /// Tests already taken, newest first.
    pub past_tests: Vec<PastTest>,
}

#[derive(Debug, Serialize)]
pub struct SubjectDetail {
    pub id: String,
    pub units: Vec<UnitDetail>,
    pub skills: Vec<SkillLevel>,
    pub videos: Vec<VideoDetail>,
}

#[derive(Debug, Serialize)]
pub struct UnitDetail {
    pub label: String,
    pub title: String,
    pub chapter: String,
    pub status: String,
    pub done_on: Option<String>,
    /// Ticked as read, though its exercises may still be open.
    pub read: bool,
    pub exercises: Vec<ExerciseDetail>,
}

#[derive(Debug, Serialize)]
pub struct ExerciseDetail {
    pub label: String,
    pub difficulty: String,
    pub status: String,
    pub due_on: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SkillLevel {
    pub name: String,
    pub level: i64,
}

#[derive(Debug, Serialize)]
pub struct VideoDetail {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub minutes: Option<i64>,
    pub status: String,
    /// The section the video goes with, if it was queued for one.
    pub unit_label: Option<String>,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PastTest {
    pub id: i64,
    pub subject_id: Option<String>,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub score: Option<String>,
    pub taken_on: Option<String>,
}

/// Loads the full detail for every active subject.
///
/// # Errors
///
/// Returns an error if a query fails.
pub fn build(conn: &Connection) -> Result<Detail> {
    let ids: Vec<String> = conn
        .prepare("SELECT id FROM subjects WHERE status = 'active' ORDER BY position")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;

    let mut subjects = Vec::with_capacity(ids.len());
    for id in ids {
        subjects.push(SubjectDetail {
            units: units(conn, &id)?,
            skills: skills(conn, &id)?,
            videos: videos(conn, &id)?,
            id,
        });
    }
    Ok(Detail {
        subjects,
        past_tests: past_tests(conn)?,
    })
}

fn units(conn: &Connection, subject: &str) -> Result<Vec<UnitDetail>> {
    let mut stmt = conn.prepare(
        "SELECT id, label, title, chapter, status, done_on, read_on IS NOT NULL FROM units
         WHERE subject_id = ?1 ORDER BY position",
    )?;
    let mut units: Vec<(i64, UnitDetail)> = stmt
        .query_map([subject], |row| {
            Ok((
                row.get(0)?,
                UnitDetail {
                    label: row.get(1)?,
                    title: row.get(2)?,
                    chapter: row.get(3)?,
                    status: row.get(4)?,
                    done_on: row.get(5)?,
                    read: row.get(6)?,
                    exercises: Vec::new(),
                },
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;

    // One pass over the subject's exercises instead of a query per unit.
    let mut stmt = conn.prepare(
        "SELECT e.unit_id, e.label, e.difficulty, e.status, e.due_on
         FROM exercises e JOIN units u ON u.id = e.unit_id
         WHERE u.subject_id = ?1 ORDER BY e.id",
    )?;
    let mut rows = stmt.query([subject])?;
    while let Some(row) = rows.next()? {
        let unit_id: i64 = row.get(0)?;
        if let Some((_, unit)) = units.iter_mut().find(|(id, _)| *id == unit_id) {
            unit.exercises.push(ExerciseDetail {
                label: row.get(1)?,
                difficulty: row.get(2)?,
                status: row.get(3)?,
                due_on: row.get(4)?,
            });
        }
    }
    Ok(units.into_iter().map(|(_, unit)| unit).collect())
}

fn skills(conn: &Connection, subject: &str) -> Result<Vec<SkillLevel>> {
    let skills = conn
        .prepare("SELECT name, level FROM skills WHERE subject_id = ?1 ORDER BY name")?
        .query_map([subject], |row| {
            Ok(SkillLevel {
                name: row.get(0)?,
                level: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(skills)
}

fn videos(conn: &Connection, subject: &str) -> Result<Vec<VideoDetail>> {
    let videos = conn
        .prepare(
            "SELECT v.id, v.title, v.url, v.minutes, v.status, v.image_url, u.label
             FROM videos v LEFT JOIN units u ON u.id = v.unit_id
             WHERE v.subject_id = ?1 ORDER BY v.position",
        )?
        .query_map([subject], |row| {
            let url: String = row.get(2)?;
            let image: Option<String> = row.get(5)?;
            Ok(VideoDetail {
                id: row.get(0)?,
                title: row.get(1)?,
                thumbnail_url: image.or_else(|| youtube_thumbnail(&url)),
                url,
                minutes: row.get(3)?,
                status: row.get(4)?,
                unit_label: row.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(videos)
}

fn past_tests(conn: &Connection) -> Result<Vec<PastTest>> {
    let tests = conn
        .prepare(
            "SELECT id, subject_id, title, kind, status, score, taken_on FROM tests
             WHERE status != 'upcoming' ORDER BY taken_on DESC, id DESC",
        )?
        .query_map([], |row| {
            Ok(PastTest {
                id: row.get(0)?,
                subject_id: row.get(1)?,
                title: row.get(2)?,
                kind: row.get(3)?,
                status: row.get(4)?,
                score: row.get(5)?,
                taken_on: row.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(tests)
}
