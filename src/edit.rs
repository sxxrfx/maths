//! `add`, `set` and `remove`: every kind of thing in the plan is changed the same way, by
//! naming it and giving `field=value`. The record's rules refuse values that make no sense.

use std::path::Path;

use crate::{
    args, books,
    day::Day,
    launch,
    record::{Exercise, Record, Row, next},
    shelf,
    store::{Result, refuse},
};

struct Kind {
    name: &'static str,
    fields: &'static str,
}

impl Kind {
    fn has(&self, field: &str) -> bool {
        self.fields.split(' ').any(|name| name == field)
    }
}

const KINDS: [Kind; 9] = [
    Kind {
        name: "subject",
        fields: "id name book file thread status role cover position front",
    },
    Kind {
        name: "section",
        fields: "subject label title chapter page status read_on done_on position needs",
    },
    Kind {
        name: "exercise",
        fields: "label difficulty result due_on",
    },
    Kind {
        name: "video",
        fields: "subject section title url minutes image status done_on position",
    },
    Kind {
        name: "skill",
        fields: "name level",
    },
    Kind {
        name: "session",
        fields: "day minutes kind note",
    },
    Kind {
        name: "exam",
        fields: "subject chapter title kind due_on status score taken_on",
    },
    Kind {
        name: "course",
        fields: "id title phase strand harvard book note subject status position",
    },
    Kind {
        name: "book",
        fields: "course kind author title edition level role why url file cover chosen plan position",
    },
];

/// The names `add`, `set` and `remove` take, with their fields, for the help text.
pub fn help() -> String {
    let line = |kind: &Kind| format!("  {:<9} {}\n", kind.name, kind.fields);
    KINDS.iter().map(line).collect()
}

fn kind(name: &str) -> Result<&'static Kind> {
    let name = if name == "check" { "exam" } else { name };
    match KINDS.iter().find(|kind| kind.name == name) {
        Some(kind) => Ok(kind),
        None => refuse(format!(
            "There is no \"{name}\". Choose one of:\n{}",
            help()
        )),
    }
}

/// What tells one row from the others: some of its fields and their values.
type Marks = Vec<(&'static str, String)>;

fn is(row: &dyn Row, marks: &Marks) -> bool {
    marks.iter().all(|(field, value)| row.get(field) == *value)
}

/// The row a key names: an id, or `subject/section` and `subject/section/exercise`.
fn find(record: &mut Record, kind: &Kind, key: &str) -> Result<Marks> {
    let marks = match kind.name {
        "section" => vec![("id", section(record, key)?.to_string())],
        "exercise" => {
            let Some((place, label)) = key.rsplit_once('/') else {
                return refuse("Name an exercise as subject/section/exercise, such as la/1A/3.");
            };
            let section = section(record, place)?.to_string();
            vec![("section", section), ("label", label.into())]
        }
        "skill" => {
            let Some((subject, name)) = key.split_once('/') else {
                return refuse("Name a skill as subject/skill, such as \"la/Span\".");
            };
            vec![("subject", subject.into()), ("name", name.into())]
        }
        _ => vec![("id", key.into())],
    };
    if record.rows(kind.name).iter().any(|row| is(*row, &marks)) {
        Ok(marks)
    } else {
        refuse(format!("There is no {} {key}.", kind.name))
    }
}

/// The id of the section `subject/label` names.
pub fn section(record: &Record, key: &str) -> Result<i64> {
    let Some((subject, label)) = key.split_once('/') else {
        return refuse(format!(
            "Name a section as subject/section, such as la/1A, not {key}."
        ));
    };
    let mut sections = record.sections.iter();
    match sections.find(|row| row.subject == subject && row.label == label) {
        Some(section) => Ok(section.id),
        None => refuse(format!("{subject} has no section {label}.")),
    }
}

/// Reads `field=value` words. An empty value clears the field.
fn fields(kind: &Kind, words: &[String]) -> Result<Vec<(&'static str, String)>> {
    let all = || kind.fields.replace(' ', ", ");
    if words.is_empty() {
        return refuse(format!("Give field=value. A {} has: {}", kind.name, all()));
    }
    words
        .iter()
        .map(|word| {
            let Some((name, value)) = word.split_once('=') else {
                return refuse(format!("\"{word}\" is not field=value."));
            };
            let Some(name) = kind.fields.split(' ').find(|field| *field == name) else {
                return refuse(format!("A {} has no {name}. It has: {}", kind.name, all()));
            };
            Ok((name, checked(name, value)?))
        })
        .collect()
}

fn checked(name: &str, value: &str) -> Result<String> {
    if value.is_empty() {
        return Ok(String::new());
    }
    match name {
        "thread" => return launch::thread_link(value),
        "url" => launch::web_link(value)?,
        "file" => {
            launch::book_file(value)?;
            if !(value.contains("://") || value.starts_with('/') && Path::new(value).is_file()) {
                return refuse(format!("There is no file at {value}. Give the full path."));
            }
        }
        "day" | "due_on" | "done_on" | "read_on" | "taken_on" if Day::parse(value).is_none() => {
            return refuse(format!("{value} is not a date such as 2026-12-25."));
        }
        "page" | "position" | "minutes" | "phase" | "chosen" | "plan" | "front" => {
            args::number(value)?;
        }
        _ => {}
    }
    Ok(value.into())
}

/// The section a name means. One with no subject in front is in `own`.
fn near(record: &Record, own: &str, name: &str) -> Result<i64> {
    if name.contains('/') {
        section(record, name)
    } else {
        section(record, &format!("{own}/{name}"))
    }
}

/// The sections a `needs` list names.
fn known(record: &Record, own: &str, needs: &str) -> Result<Vec<i64>> {
    let needs = needs.split_whitespace();
    needs.map(|need| near(record, own, need)).collect()
}

pub fn set(record: &mut Record, name: &str, key: &str, words: &[String]) -> Result<String> {
    let kind = kind(name)?;
    if kind.name == "book" {
        books::set(record, key, fields(kind, words)?)?;
        return Ok(format!("Changed book {key}."));
    }
    let mut marks = find(record, kind, key)?;
    let mut fields = fields(kind, words)?;
    with_cover(record, Some(key), kind, &mut fields)?;
    let given = |wanted: &str| fields.iter().any(|(name, _)| *name == wanted);
    if kind.name == "subject" && given("file") && !given("front") {
        // Another file has other pages in front, and the app looks again.
        fields.push(("front", String::new()));
    }
    for (field, mut value) in fields {
        match (kind.name, field) {
            ("video", "section") if !value.is_empty() => {
                let videos = &mut record.videos.iter();
                let video = videos.find(|row| is(*row, &marks));
                let own = video.map_or_else(String::new, |row| row.subject.clone());
                value = near(record, &own, &value)?.to_string();
            }
            ("section", "needs") => {
                let own = key.split('/').next().unwrap_or_default();
                let needs = known(record, own, &value)?;
                if needs.iter().any(|id| marks[0].1 == id.to_string()) {
                    return refuse("A section cannot need itself.");
                }
            }
            ("section", "label") => relabel(record, key, &value),
            ("course", "id") => books::moved(record, key, Some(&value))?,
            _ => {}
        }
        let mut rows = record.rows(kind.name);
        if let Some(row) = rows.iter_mut().find(|row| is(**row, &marks)) {
            row.put(field, &value)?;
        }
        // The next field is for the same row, under its new name.
        if let Some(mark) = marks.iter_mut().find(|(name, _)| *name == field) {
            mark.1 = value;
        }
    }
    Ok(format!("Changed {} {key}.", kind.name))
}

/// Sections that need this one go on naming it once its label changes.
fn relabel(record: &mut Record, key: &str, label: &str) {
    let own = key.split('/').next().unwrap_or_default();
    for section in &mut record.sections {
        let needs = section.needs.split_whitespace().map(|need| {
            if need == key {
                format!("{own}/{label}")
            } else if section.subject == own && format!("{own}/{need}") == key {
                label.into()
            } else {
                need.into()
            }
        });
        section.needs = needs.collect::<Vec<_>>().join(" ");
    }
}

pub fn add(record: &mut Record, name: &str, words: &[String]) -> Result<String> {
    let kind = kind(name)?;
    match kind.name {
        "exercise" => return refuse("Use `maths exercise add` for that."),
        "skill" => return refuse("Use `maths skill set` for that."),
        "session" => return refuse("Use `maths log` for that."),
        _ => {}
    }
    let mut fields = fields(kind, words)?;
    if kind.name == "book" {
        return Ok(format!("Added book {}.", books::add(record, fields)?));
    }
    with_cover(record, None, kind, &mut fields)?;
    let given = |wanted: &str| fields.iter().find(|(name, _)| *name == wanted);
    let own = given("subject").map_or_else(String::new, |(_, subject)| subject.clone());
    if let ("section", Some((_, needs))) = (kind.name, given("needs")) {
        known(record, &own, needs)?;
    }
    if kind.name == "video"
        && let Some((_, section)) = fields.iter_mut().find(|(name, _)| *name == "section")
        && !section.is_empty()
    {
        *section = near(record, &own, section)?.to_string();
    }
    let given = |wanted: &str| fields.iter().find(|(name, _)| *name == wanted);
    let mut highest = |field: &str| {
        let rows = record.rows(kind.name);
        next(rows.iter().filter_map(|row| row.get(field).parse().ok())).to_string()
    };
    let id = highest("id");
    let last = highest("position");
    if kind.has("position") && given("position").is_none() {
        let chapter = given("chapter").map_or("", |(_, chapter)| chapter);
        let place = (kind.name == "section").then(|| make_room(record, &own, chapter));
        let place = place.flatten().map_or(last, |place| place.to_string());
        fields.push(("position", place));
    }
    let numbered = !kind.has("id");
    if numbered {
        fields.push(("id", id));
    }
    record.insert(kind.name, &fields)?;
    if kind.name == "subject"
        && let Some(title) = on_the_path(record)
    {
        return Ok(format!("Added a subject, {title} on the path."));
    }
    Ok(match fields.last() {
        Some((_, id)) if numbered && kind.name != "section" => format!("Added {} {id}.", kind.name),
        _ => format!("Added a {}.", kind.name),
    })
}

/// Ties the subject just added to the course of the path with its id or its name, so that the path
/// does not go on offering what is already studied.
fn on_the_path(record: &mut Record) -> Option<String> {
    let subject = record.subjects.last()?;
    let name = subject.name.to_lowercase();
    let mut courses = record.courses.iter_mut();
    let course = courses.find(|row| {
        row.subject.is_none() && (row.id == subject.id || row.title.to_lowercase() == name)
    })?;
    course.subject = Some(subject.id.clone());
    Some(course.title.clone())
}

/// A course that is given a book gets the cover the reading list has for it, and never keeps that
/// of another book.
fn with_cover(
    record: &Record,
    key: Option<&str>,
    kind: &Kind,
    fields: &mut Vec<(&'static str, String)>,
) -> Result<()> {
    let given = |wanted: &str| fields.iter().find(|(name, _)| *name == wanted);
    let ("subject", Some((_, book)), None) = (kind.name, given("book"), given("cover")) else {
        return Ok(());
    };
    let subject = key.and_then(|key| record.subjects.iter().find(|row| row.id == key));
    if subject.is_some_and(|row| row.cover.is_some() && shelf::named(book).goes_by(&row.book)) {
        return Ok(());
    }
    let cover = shelf::cover(record, book)?;
    fields.push(("cover", cover.unwrap_or_default()));
    Ok(())
}

/// The position after the last section of a chapter, with the sections behind it moved up by one.
fn make_room(record: &mut Record, subject: &str, chapter: &str) -> Option<i64> {
    let own = record.sections.iter().filter(|row| row.subject == subject);
    let inside = own.filter(|row| !chapter.is_empty() && row.chapter == chapter);
    let place = inside.map(|row| row.position).max()? + 1;
    let behind = record.sections.iter_mut();
    for row in behind.filter(|row| row.subject == subject && row.position >= place) {
        row.position += 1;
    }
    Some(place)
}

/// What removing a section would take with it.
fn kept(record: &Record, key: &str) -> Result<Option<&'static str>> {
    let id = section(record, key)?;
    let marked = |row: &Exercise| row.section == id && row.result != "assigned";
    let marked = record.exercises.iter().any(marked);
    let studied = record.sessions.iter().any(|row| row.section == Some(id));
    Ok(match (marked, studied) {
        (true, true) => Some(
            "marked exercises, which would go with it, and sessions, which would no longer say \
             what they were about",
        ),
        (true, false) => Some("marked exercises, which would go with it"),
        (false, true) => Some("sessions, which would no longer say what they were about"),
        (false, false) => None,
    })
}

pub fn remove(record: &mut Record, name: &str, key: &str, again: bool) -> Result<String> {
    let kind = kind(name)?;
    if kind.name == "book" {
        books::remove(record, key)?;
        return Ok(format!("Removed book {key}."));
    }
    let marks = find(record, kind, key)?;
    if kind.name == "course" {
        books::moved(record, key, None)?;
    }
    if kind.name == "subject" && !again {
        let sessions = record.sessions.iter();
        let sessions = sessions.filter(|session| session.subject.as_deref() == Some(key));
        let count = sessions.count();
        if count > 0 {
            return refuse(format!(
                "{key} has {count} recorded sessions, which would go with it. Mark it done with \
                 `maths set subject {key} status=done`, or add --again to remove it all the same."
            ));
        }
    }
    if kind.name == "section"
        && !again
        && let Some(kept) = kept(record, key)?
    {
        let (subject, label) = key.split_once('/').unwrap_or_default();
        return refuse(format!(
            "{key} has {kept}. To skip it for good mark it done with \
             `maths unit done {subject} {label}`, or add --again to remove it all the same."
        ));
    }
    record.remove(kind.name, |row| is(row, &marks));
    Ok(format!("Removed {} {key}.", kind.name))
}
