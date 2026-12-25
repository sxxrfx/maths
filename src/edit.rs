//! `add`, `set` and `remove`: every kind of thing in the plan is changed the same way, by
//! naming it and giving `field=value`. The schema's checks refuse values that make no sense.

use std::path::Path;

use rusqlite::types::Value as Sql;

use crate::{
    books,
    day::Day,
    launch,
    store::{Result, Store, refuse},
};

struct Kind {
    name: &'static str,
    fields: &'static [&'static str],
}

const KINDS: [Kind; 9] = [
    Kind {
        name: "subject",
        fields: &[
            "id", "name", "book", "file", "thread", "status", "role", "cover", "position",
        ],
    },
    Kind {
        name: "section",
        fields: &[
            "subject", "label", "title", "chapter", "page", "status", "read_on", "done_on",
            "position", "needs",
        ],
    },
    Kind {
        name: "exercise",
        fields: &["label", "difficulty", "result", "due_on"],
    },
    Kind {
        name: "video",
        fields: &[
            "subject", "section", "title", "url", "minutes", "image", "status", "done_on",
            "position",
        ],
    },
    Kind {
        name: "skill",
        fields: &["name", "level"],
    },
    Kind {
        name: "session",
        fields: &["day", "minutes", "kind", "note"],
    },
    Kind {
        name: "exam",
        fields: &[
            "subject", "chapter", "title", "kind", "due_on", "status", "score", "taken_on",
        ],
    },
    Kind {
        name: "course",
        fields: &[
            "id", "title", "phase", "strand", "harvard", "book", "note", "subject", "status",
            "position",
        ],
    },
    Kind {
        name: "book",
        fields: &[
            "course", "kind", "author", "title", "edition", "level", "role", "why", "url", "file",
            "chosen", "plan", "position",
        ],
    },
];

/// The names `add`, `set` and `remove` take, with their fields, for the help text.
pub fn help() -> String {
    KINDS
        .iter()
        .map(|kind| format!("  {:<9} {}\n", kind.name, kind.fields.join(" ")))
        .collect()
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

/// The row a key names: an id, or `subject/section` and `subject/section/exercise`.
fn find(store: &Store, kind: &Kind, key: &str) -> Result<(String, Vec<Sql>)> {
    let (filter, values): (&str, Vec<Sql>) = match kind.name {
        "section" => ("id = ?1", vec![Sql::Integer(section(store, key)?)]),
        "exercise" => {
            let Some((place, label)) = key.rsplit_once('/') else {
                return refuse("Name an exercise as subject/section/exercise, such as la/1A/3.");
            };
            (
                "section = ?1 AND label = ?2",
                vec![
                    Sql::Integer(section(store, place)?),
                    Sql::Text(label.into()),
                ],
            )
        }
        "skill" => {
            let Some((subject, name)) = key.split_once('/') else {
                return refuse("Name a skill as subject/skill, such as \"la/Span\".");
            };
            (
                "subject = ?1 AND name = ?2",
                vec![Sql::Text(subject.into()), Sql::Text(name.into())],
            )
        }
        _ => ("id = ?1", vec![Sql::Text(key.into())]),
    };
    let query = format!("SELECT 1 FROM {} WHERE {filter}", kind.name);
    if store
        .one(&query, rusqlite::params_from_iter(&values), |_| Ok(()))?
        .is_none()
    {
        return refuse(format!("There is no {} {key}.", kind.name));
    }
    Ok((filter.to_owned(), values))
}

/// The id of the section `subject/label` names.
pub fn section(store: &Store, key: &str) -> Result<i64> {
    let Some((subject, label)) = key.split_once('/') else {
        return refuse(format!(
            "Name a section as subject/section, such as la/1A, not {key}."
        ));
    };
    match store.one(
        "SELECT id FROM section WHERE subject = ?1 AND label = ?2",
        [subject, label],
        |row| row.get(0),
    )? {
        Some(id) => Ok(id),
        None => refuse(format!("{subject} has no section {label}.")),
    }
}

/// Reads `field=value` words. An empty value clears the field.
fn fields(kind: &Kind, words: &[String]) -> Result<Vec<(&'static str, Sql)>> {
    if words.is_empty() {
        return refuse(format!(
            "Give field=value. A {} has: {}",
            kind.name,
            kind.fields.join(", ")
        ));
    }
    words
        .iter()
        .map(|word| {
            let Some((name, value)) = word.split_once('=') else {
                return refuse(format!("\"{word}\" is not field=value."));
            };
            let Some(name) = kind.fields.iter().find(|field| **field == name) else {
                return refuse(format!(
                    "A {} has no {name}. It has: {}",
                    kind.name,
                    kind.fields.join(", ")
                ));
            };
            Ok((*name, checked(name, value)?))
        })
        .collect()
}

fn checked(name: &str, value: &str) -> Result<Sql> {
    if value.is_empty() {
        return Ok(Sql::Null);
    }
    Ok(match name {
        "thread" => Sql::Text(launch::thread_link(value)?),
        "file"
            if !(value.contains("://") || value.starts_with('/') && Path::new(value).is_file()) =>
        {
            return refuse(format!("There is no file at {value}. Give the full path."));
        }
        "day" | "due_on" | "done_on" | "read_on" | "taken_on" if Day::parse(value).is_none() => {
            return refuse(format!("{value} is not a date such as 2026-12-25."));
        }
        "page" | "position" | "minutes" | "phase" | "chosen" | "plan" => {
            Sql::Integer(crate::args::number(value)?)
        }
        _ => Sql::Text(value.into()),
    })
}

/// The sections a `needs` list names. One with no subject in front is in `own`.
fn known(store: &Store, own: &str, needs: &str) -> Result<Vec<i64>> {
    let mut found = Vec::new();
    for need in needs.split_whitespace() {
        found.push(if need.contains('/') {
            section(store, need)?
        } else {
            section(store, &format!("{own}/{need}"))?
        });
    }
    Ok(found)
}

pub fn set(store: &Store, name: &str, key: &str, words: &[String]) -> Result<String> {
    let kind = kind(name)?;
    if kind.name == "book" {
        books::set(store, key, fields(kind, words)?)?;
        return Ok(format!("Changed book {key}."));
    }
    let (filter, keys) = find(store, kind, key)?;
    for (field, value) in fields(kind, words)? {
        let cleared = match (kind.name, field, value) {
            ("section", "chapter" | "needs", Sql::Null) => Sql::Text(String::new()),
            ("section", "needs", Sql::Text(needs)) => {
                let own = key.split('/').next().unwrap_or_default();
                if known(store, own, &needs)?.contains(&section(store, key)?) {
                    return refuse("A section cannot need itself.");
                }
                Sql::Text(needs)
            }
            ("section", "label", Sql::Text(label)) => {
                relabel(store, key, &label)?;
                Sql::Text(label)
            }
            ("course", "id", Sql::Text(id)) => {
                books::moved(store, key, Some(&id))?;
                Sql::Text(id)
            }
            (_, _, value) => value,
        };
        let mut values = keys.clone();
        values.push(cleared);
        let query = format!(
            "UPDATE {} SET {field} = ?{} WHERE {filter}",
            kind.name,
            values.len()
        );
        store.run(&query, rusqlite::params_from_iter(values))?;
    }
    Ok(format!("Changed {} {key}.", kind.name))
}

/// Sections that need this one go on naming it once its label changes.
fn relabel(store: &Store, key: &str, label: &str) -> Result<()> {
    let own = key.split('/').next().unwrap_or_default();
    let rows = store.all(
        "SELECT id, subject, needs FROM section WHERE needs <> ''",
        [],
        |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        },
    )?;
    for (id, subject, needs) in rows {
        let renamed: Vec<String> = needs
            .split_whitespace()
            .map(|need| {
                if need == key {
                    format!("{own}/{label}")
                } else if subject == own && format!("{own}/{need}") == key {
                    label.into()
                } else {
                    need.into()
                }
            })
            .collect();
        store.run(
            "UPDATE section SET needs = ?2 WHERE id = ?1",
            rusqlite::params![id, renamed.join(" ")],
        )?;
    }
    Ok(())
}

pub fn add(store: &Store, name: &str, words: &[String]) -> Result<String> {
    let kind = kind(name)?;
    match kind.name {
        "exercise" => return refuse("Use `maths exercise add` for that."),
        "skill" => return refuse("Use `maths skill set` for that."),
        "session" => return refuse("Use `maths log` for that."),
        _ => {}
    }
    let mut fields = fields(kind, words)?;
    if kind.name == "book" {
        return Ok(format!("Added book {}.", books::add(store, fields)?));
    }
    let text = |wanted: &str| {
        fields.iter().find_map(|field| match field {
            (name, Sql::Text(value)) if *name == wanted => Some(value.as_str()),
            _ => None,
        })
    };
    if let ("section", Some(needs)) = (kind.name, text("needs")) {
        known(store, text("subject").unwrap_or_default(), needs)?;
    }
    if kind.fields.contains(&"position") && !fields.iter().any(|(name, _)| *name == "position") {
        let last = store.one(
            &format!("SELECT COALESCE(MAX(position), 0) + 1 FROM {}", kind.name),
            [],
            |row| row.get(0),
        )?;
        fields.push(("position", Sql::Integer(last.unwrap_or(1))));
    }
    let names: Vec<&str> = fields.iter().map(|(name, _)| *name).collect();
    let marks = vec!["?"; names.len()].join(", ");
    let query = format!(
        "INSERT INTO {} ({}) VALUES ({marks})",
        kind.name,
        names.join(", ")
    );
    store.run(
        &query,
        rusqlite::params_from_iter(fields.into_iter().map(|(_, value)| value)),
    )?;
    Ok(if kind.fields.contains(&"id") || kind.name == "section" {
        format!("Added a {}.", kind.name)
    } else {
        format!("Added {} {}.", kind.name, store.db.last_insert_rowid())
    })
}

pub fn remove(store: &Store, name: &str, key: &str, again: bool) -> Result<String> {
    let kind = kind(name)?;
    if kind.name == "book" {
        books::remove(store, key)?;
        return Ok(format!("Removed book {key}."));
    }
    let (filter, values) = find(store, kind, key)?;
    if kind.name == "course" {
        books::moved(store, key, None)?;
    }
    if kind.name == "subject" && !again {
        let sessions: i64 = store
            .one(
                "SELECT COUNT(*) FROM session WHERE subject = ?1",
                [key],
                |row| row.get(0),
            )?
            .unwrap_or(0);
        if sessions > 0 {
            return refuse(format!(
                "{key} has {sessions} recorded sessions, which would go with it. Mark it done with \
                 `maths set subject {key} status=done`, or add --again to remove it all the same."
            ));
        }
    }
    store.run(
        &format!("DELETE FROM {} WHERE {filter}", kind.name),
        rusqlite::params_from_iter(values),
    )?;
    Ok(format!("Removed {} {key}.", kind.name))
}
