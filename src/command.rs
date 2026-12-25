//! Every command, for the command line and the app alike.

use std::{fmt::Write as _, path::Path};

use rusqlite::params;
use serde_json::{Value, json};

use crate::{
    args::{Args, number},
    books,
    day::{Day, duration},
    edit, import, launch,
    plan::{self, Exercise, Place, Step, Subject, Turn},
    store::{self, Result, Store, refuse},
    today::{Today, exam_json, subject_json},
};

pub const HELP: &str = "\
maths                              what to do next (also: maths today)
maths start [subject]              start it: opens the tutor and the book, and the clock runs
maths stop [--finish]              record the session; --finish when the section is done
           [--passed|--failed]     for a check  [--score 4/5] [--minutes 50] [--note ...]
maths discard                      forget the session that is running
maths log <subject|review> <minutes> [--finish] [--kind tutor] [--day 2026-12-25] [--note ...] [--again]
maths undo                         take back the last recorded session
maths first <subject>              do this subject next; the others keep their order
maths open <subject> [tutor|book|video] [section]

maths subject <subject> [section]  its sections, exercises, skills and sessions; or what one section
                                   needs, what it opens and its exercises
maths unit done|todo <subject> <section>
maths exercise add <subject> <section> <labels...> --difficulty routine|medium|hard
maths exercise mark <subject> <section> <labels...> unaided|hint|unsolved|assigned
maths skill set <subject> <skill> <0-5>
maths check <subject|number> passed|failed [--score 4/5]
maths video done|todo <number>
maths courses                      the whole path; `maths course <id>` shows its books

maths order [subject[:tutor] ...]  see or agree the order of courses
maths pace [mon tue wed thu fri sat sun]   blocks on each day, such as 3 3 3 3 0 0 0
maths ease <date|off>              ease in: one block a day in that week, two in the next
maths setting <planning|browser-profile|remind|side-by-side> [value|off]
maths add|set|remove <kind> ...    change anything else (maths help edit)

maths import <old maths.db> [--replace]
maths restore [day]                list the daily copies, or put one back

maths app                          open the app in the menu bar
maths show [today|<subject>[/<section>]|courses] / hide / quit
maths state                        what the app's window shows, as JSON
maths press <control>              press a control by its name
maths screenshot <file.png> [--light|--dark]
maths drive <tool> [json]          run a cua-driver tool on the app

Add --json to any command to read the answer as JSON.
";

/// What a command says, for a person and for a program.
#[derive(Debug)]
pub struct Output {
    pub text: String,
    pub json: Value,
    /// Things to open once the change is saved.
    pub open: Vec<launch::Target>,
}

impl Output {
    fn said(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            json: json!({ "ok": true, "message": text }),
            text,
            open: Vec::new(),
        }
    }

    fn new(text: String, json: Value) -> Self {
        Self {
            text,
            json,
            open: Vec::new(),
        }
    }
}

/// Runs one command on the study data in `home`.
pub fn run(home: &Path, words: &[String]) -> Result<Output> {
    let verb = words.first().map_or("today", String::as_str);
    let mut args = Args::parse(words.get(1..).unwrap_or_default())?;
    // These work on the file itself, and must also work when it is damaged or missing.
    match verb {
        "import" => return bring_in(home, args),
        "restore" => return restore(home, args),
        "help" => {
            let topic = args.take();
            return Ok(Output::said(if topic.as_deref() == Some("edit") {
                edit_help()
            } else {
                HELP.into()
            }));
        }
        _ => {}
    }
    let mut store = Store::open(home)?;
    let reading = matches!(verb, "today" | "subject" | "courses" | "course" | "open")
        || (matches!(verb, "order" | "pace" | "setting")
            && words.len() < if verb == "setting" { 3 } else { 2 });
    if reading {
        return read(&store, verb, args);
    }
    store.change(|store| write(store, verb, args))
}

fn edit_help() -> String {
    format!(
        "maths add <kind> field=value ...\nmaths set <kind> <key> field=value ...   (field= clears it)\n\
         maths remove <kind> <key>\n\nA section's key is subject/section, an exercise's subject/section/exercise, a skill's subject/skill,\n\
         and the rest have an id.\n\n{}",
        edit::help()
    )
}

// ---- Reading -----------------------------------------------------------------

fn read(store: &Store, verb: &str, mut args: Args) -> Result<Output> {
    match verb {
        "today" => {
            args.finish()?;
            let today = Today::load(store)?;
            Ok(Output::new(today.text(), today.json()))
        }
        "subject" => {
            let id = args.need("which subject")?;
            let section = args.take();
            args.finish()?;
            match section {
                Some(label) => section_page(store, &id, &label),
                None => subject_page(store, &id),
            }
        }
        "open" => {
            let id = args.need("which subject")?;
            let (what, section) = (args.take(), args.take());
            args.finish()?;
            open(store, &id, what.as_deref(), section.as_deref())
        }
        "courses" => {
            args.finish()?;
            courses(store)
        }
        "course" => {
            let id = args.need("which course")?;
            args.finish()?;
            course(store, &id)
        }
        "order" => {
            let order: Vec<String> = plan::rotation(store)?.iter().map(turn_word).collect();
            let next: Vec<String> = plan::upcoming(store, order.len())?
                .iter()
                .map(turn_word)
                .collect();
            let text = format!(
                "One round: {}\nFrom here:  {}\n",
                order.join(" "),
                next.join(" ")
            );
            Ok(Output::new(text, json!({ "round": order, "next": next })))
        }
        "pace" => {
            let pace = plan::pace(store)?;
            let ease = store.setting("ease")?;
            let today = plan::target(store, store.today)?;
            let days: Vec<String> = pace.iter().map(ToString::to_string).collect();
            let mut text = format!(
                "Blocks from Monday to Sunday: {}. Today: {today}.\n",
                days.join(" ")
            );
            if let Some(ease) = &ease {
                _ = writeln!(text, "Easing in from {ease}.");
            }
            Ok(Output::new(
                text,
                json!({ "blocks": pace, "ease": ease, "today": today }),
            ))
        }
        _ => {
            let key = args.need("which setting")?;
            args.finish()?;
            let value = store.setting(setting_key(&key)?)?;
            Ok(Output::new(
                format!("{}\n", value.as_deref().unwrap_or("off")),
                json!({ "value": value }),
            ))
        }
    }
}

fn turn_word(turn: &Turn) -> String {
    if turn.kind == "tutor" {
        format!("{}:tutor", turn.subject)
    } else {
        turn.subject.clone()
    }
}

fn setting_key(name: &str) -> Result<&'static str> {
    match name {
        "planning" => Ok("planning"),
        "browser-profile" => Ok("browser-profile"),
        "remind" => Ok("remind"),
        "side-by-side" => Ok("side-by-side"),
        _ => refuse(format!(
            "There is no setting {name}. There are planning, browser-profile, remind and side-by-side."
        )),
    }
}

fn named(subjects: &[Subject], id: &str) -> Result<usize> {
    match subjects.iter().position(|subject| subject.id == id) {
        Some(index) => Ok(index),
        None => {
            let known: Vec<&str> = subjects.iter().map(|subject| subject.id.as_str()).collect();
            refuse(format!(
                "There is no subject {id}. There are: {}",
                known.join(", ")
            ))
        }
    }
}

fn subject_page(store: &Store, id: &str) -> Result<Output> {
    let subjects = plan::subjects(store)?;
    let at = named(&subjects, id)?;
    let subject = &subjects[at];
    let exercises = plan::exercises(store, id)?;
    let videos = store.all(
        "SELECT id, title, url, status FROM video WHERE subject = ?1 ORDER BY position, id",
        [id],
        |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        },
    )?;
    let sessions = store.all(
        "SELECT e.id, e.day, e.minutes, e.kind, e.note, s.label FROM session e LEFT JOIN section s ON s.id = e.section
         WHERE e.subject = ?1 ORDER BY e.day DESC, e.id DESC",
        [id],
        |row| {
            Ok(json!({
                "id": row.get::<_, i64>(0)?, "day": row.get::<_, String>(1)?, "minutes": row.get::<_, i64>(2)?,
                "kind": row.get::<_, String>(3)?, "note": row.get::<_, String>(4)?,
                "section": row.get::<_, Option<String>>(5)?,
            }))
        },
    )?;

    let mut text = format!(
        "{}\n{}\n{} in {} sessions\n",
        subject.name,
        subject.book,
        duration(subject.minutes),
        subject.sessions
    );
    for (chapter, sections) in subject.chapters() {
        _ = writeln!(text, "\n{chapter}");
        for section in sections {
            let mark = if section.done { "■" } else { "□" };
            let note = section.exercises();
            let gap = if note.is_empty() { "" } else { ",  " };
            _ = writeln!(
                text,
                "  {mark} {:<5} {}{gap}{note}",
                section.label, section.title
            );
        }
    }
    if !subject.skills.is_empty() {
        text += "\nSkills, from the tutor\n";
        for (name, level) in &subject.skills {
            _ = writeln!(text, "  {level}/5 {name}");
        }
    }
    let mut json = subject_json(subject);
    json["sections"] = (0..subject.sections.len())
        .map(|index| section_json(&subjects, (at, index), &exercises))
        .collect();
    json["skills"] = subject
        .skills
        .iter()
        .map(|(name, level)| json!({ "name": name, "level": level }))
        .collect();
    json["checks"] = subject.exams.iter().map(exam_json).collect();
    json["videos"] = videos.iter().map(|(id, title, url, status)| json!({ "id": id, "title": title, "url": url, "done": status == "done" })).collect();
    json["log"] = sessions.into();
    Ok(Output::new(text, json))
}

fn section_json(subjects: &[Subject], place: Place, exercises: &[Exercise]) -> Value {
    let section = &subjects[place.0].sections[place.1];
    let own: Vec<Value> = exercises
        .iter()
        .filter(|exercise| exercise.section == section.id)
        .map(
            |one| json!({ "label": one.label, "difficulty": one.difficulty, "result": one.result }),
        )
        .collect();
    json!({
        "label": section.label, "title": section.title, "chapter": section.chapter, "page": section.page,
        "done": section.done, "done_on": section.done_on.map(|day| day.to_string()),
        "secure": section.secure(), "exercises": own,
        "needs": plan::keys(subjects, &plan::needs(subjects, place)),
        "opens": plan::keys(subjects, &plan::opens(subjects, place)),
    })
}

/// One section: what it needs, what it opens, and its exercises.
fn section_page(store: &Store, id: &str, label: &str) -> Result<Output> {
    edit::section(store, &format!("{id}/{label}"))?;
    let subjects = plan::subjects(store)?;
    let Some(place) = plan::place(&subjects, id, label) else {
        return refuse(format!("{id} has no section {label}."));
    };
    let section = &subjects[place.0].sections[place.1];
    let mut text = format!("{label} {}\n", section.title);
    for (word, places) in [
        ("Needs", plan::needs(&subjects, place)),
        ("Opens", plan::opens(&subjects, place)),
    ] {
        if !places.is_empty() {
            _ = writeln!(text, "\n{word}");
        }
        for (subject, section) in places {
            let (subject, section) = (&subjects[subject], &subjects[subject].sections[section]);
            let mark = if section.done { "■" } else { "□" };
            _ = writeln!(
                text,
                "  {mark} {}/{:<5} {}",
                subject.id, section.label, section.title
            );
        }
    }
    let exercises = plan::exercises(store, id)?;
    if section.set > 0 {
        _ = writeln!(text, "\nExercises, {}", section.exercises());
    }
    for one in exercises.iter().filter(|one| one.section == section.id) {
        _ = writeln!(
            text,
            "  {:<5} {:<8} {}",
            one.label, one.difficulty, one.result
        );
    }
    let json = section_json(&subjects, place, &exercises);
    Ok(Output::new(text, json))
}

fn open(store: &Store, id: &str, what: Option<&str>, label: Option<&str>) -> Result<Output> {
    let today = Today::load(store)?;
    if id == "planning" {
        let link = today.planning.map(launch::Target::Thread);
        return finish_open("Planning", link.into_iter().collect());
    }
    let index = named(&today.subjects, id)?;
    let subject = &today.subjects[index];
    // Without a section, the one this subject has reached.
    let section = match (label, subject.step(today.date, 0)) {
        (Some(label), _) => {
            edit::section(store, &format!("{id}/{label}"))?;
            subject
                .sections
                .iter()
                .find(|section| section.label == label)
        }
        (None, Step::Section(section)) => subject.sections.get(section),
        (None, Step::Check(_) | Step::Final) => None,
    };
    let page = section.and_then(|section| section.page);
    let tutor = today
        .thread(index)
        .map(|link| launch::Target::Thread(link.to_owned()));
    let book = subject
        .file
        .clone()
        .map(|file| launch::Target::Book { file, page });
    let video = subject
        .video
        .as_ref()
        .map(|video| launch::Target::Web(video.url.clone()));
    let wanted = match what {
        // The tutor comes last, so it is the window in front.
        None => vec![book, tutor],
        Some("tutor") => vec![tutor],
        Some("book") => vec![book],
        Some("video") => vec![video],
        Some(other) => return refuse(format!("Open the tutor, book or video, not {other}.")),
    };
    finish_open(&subject.name, wanted.into_iter().flatten().collect())
}

fn finish_open(name: &str, open: Vec<launch::Target>) -> Result<Output> {
    if open.is_empty() {
        return refuse(format!("{name} has nothing like that to open yet."));
    }
    let links: Vec<String> = open.iter().map(launch::Target::link).collect();
    let mut output = Output::new(
        format!("Opening {}\n", links.join("\n        ")),
        json!({ "ok": true, "open": links }),
    );
    output.open = open;
    Ok(output)
}

fn courses(store: &Store) -> Result<Output> {
    let courses = store.all(
        "SELECT c.id, c.title, c.phase, c.status, c.subject, c.book, c.note, c.harvard
         FROM course c ORDER BY c.phase, c.position",
        [],
        |row| {
            Ok(json!({
                "id": row.get::<_, String>(0)?, "title": row.get::<_, String>(1)?, "phase": row.get::<_, i64>(2)?,
                "status": row.get::<_, String>(3)?, "subject": row.get::<_, Option<String>>(4)?,
                "plan": row.get::<_, String>(5)?, "note": row.get::<_, String>(6)?,
                "harvard": row.get::<_, String>(7)?,
            }))
        },
    )?;
    let mut text = String::new();
    let mut phase = Value::Null;
    for course in &courses {
        if course["phase"] != phase {
            phase = course["phase"].clone();
            _ = writeln!(
                text,
                "{}Phase {phase}",
                if text.is_empty() { "" } else { "\n" }
            );
        }
        let mark = match (course["subject"].as_str(), course["status"].as_str()) {
            (_, Some("done")) => ", done",
            (Some(_), _) => ", studying",
            (None, Some("next")) => ", next",
            _ => "",
        };
        let [id, title] = ["id", "title"].map(|key| course[key].as_str().unwrap_or_default());
        _ = writeln!(text, "  {id:<24} {title}{mark}");
    }
    Ok(Output::new(text, courses.into()))
}

fn course(store: &Store, id: &str) -> Result<Output> {
    let Some((title, note)) = store.one(
        "SELECT title, note FROM course WHERE id = ?1",
        [id],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
    )?
    else {
        return refuse(format!(
            "There is no course {id}. `maths courses` lists them."
        ));
    };
    let books = books::of(store, id)?;
    let mut text = format!("{title}\n{note}{}", if note.is_empty() { "" } else { "\n" });
    for book in &books {
        let word = |key: &str| book[key].as_str().unwrap_or_default().to_owned();
        _ = writeln!(
            text,
            "  {:<4} {}, {}{}{}, {} of 10 departments",
            book["id"],
            word("author"),
            word("title"),
            if book["plan"] == true {
                ", your plan"
            } else {
                ""
            },
            if word("level").is_empty() {
                String::new()
            } else {
                format!(", {}", word("level"))
            },
            book["cited_by"].as_array().map_or(0, Vec::len),
        );
    }
    Ok(Output::new(
        text,
        json!({ "id": id, "title": title, "note": note, "books": books }),
    ))
}

// ---- Changing ----------------------------------------------------------------

fn write(store: &Store, verb: &str, mut args: Args) -> Result<Output> {
    match verb {
        "start" => {
            let subject = args.take();
            let quiet = args.flag("quiet");
            args.finish()?;
            start(store, subject.as_deref(), quiet)
        }
        "stop" => stop(store, args),
        "discard" => {
            args.finish()?;
            if store.setting("clock")?.is_none() {
                return refuse("No session is running.");
            }
            store.set("clock", None)?;
            Ok(Output::said("Forgot the session."))
        }
        "log" => log(store, args),
        "undo" => {
            args.finish()?;
            undo(store)
        }
        "first" => {
            let id = args.need("which subject")?;
            args.finish()?;
            let subjects = plan::subjects(store)?;
            let subject = &subjects[named(&subjects, &id)?];
            plan::first(store, &id)?;
            Ok(Output::said(format!("{} is next.", subject.name)))
        }
        "unit" => {
            let what = args.need("done or todo")?;
            let (subject, label) = (args.need("which subject")?, args.need("which section")?);
            args.finish()?;
            let id = edit::section(store, &format!("{subject}/{label}"))?;
            match what.as_str() {
                "done" => {
                    finish_section(store, id)?;
                    let bare = store
                        .one(
                            "SELECT 1 FROM exercise WHERE section = ?1",
                            [id],
                            |_| Ok(()),
                        )?
                        .is_none();
                    let warning = if bare {
                        " No exercises are set for it."
                    } else {
                        ""
                    };
                    Ok(Output::said(format!("{subject} {label} is done.{warning}")))
                }
                "todo" => {
                    store.run(
                        "UPDATE section SET status = 'todo', done_on = NULL WHERE id = ?1",
                        [id],
                    )?;
                    Ok(Output::said(format!("{subject} {label} is open again.")))
                }
                _ => refuse("Say done or todo."),
            }
        }
        "exercise" => exercise(store, args),
        "skill" => {
            let (what, subject) = (args.need("set")?, args.need("which subject")?);
            let (name, level) = (
                args.need("which skill")?,
                number(&args.need("a level from 0 to 5")?)?,
            );
            args.finish()?;
            if what != "set" || !(0..=5).contains(&level) {
                return refuse("Use: maths skill set <subject> <skill> <0-5>");
            }
            named(&plan::subjects(store)?, &subject)?;
            store.run(
                "INSERT OR REPLACE INTO skill VALUES (?1, ?2, ?3, ?4)",
                params![subject, name, level, store.today.to_string()],
            )?;
            Ok(Output::said(format!("{name}: {level} of 5.")))
        }
        "check" => {
            let which = args.need("which check: a subject or a number")?;
            let passed = match args.need("passed or failed")?.as_str() {
                "passed" => true,
                "failed" => false,
                other => return refuse(format!("Say passed or failed, not {other}.")),
            };
            let score = args.option("score");
            args.finish()?;
            check(store, &which, passed, score.as_deref())
        }
        "video" => {
            let done = args.need("done or todo")? == "done";
            let id = number(&args.need("which video, by number")?)?;
            args.finish()?;
            let day = done.then(|| store.today.to_string());
            let state = if done { "done" } else { "todo" };
            if store.run(
                "UPDATE video SET status = ?2, done_on = ?3 WHERE id = ?1",
                params![id, state, day],
            )? == 0
            {
                return refuse(format!("There is no video {id}."));
            }
            Ok(Output::said(if done {
                "Watched."
            } else {
                "Back on the list."
            }))
        }
        "order" => {
            let subjects = plan::subjects(store)?;
            let mut order = Vec::new();
            for word in args.rest() {
                let (id, kind) = word.split_once(':').unwrap_or((&word, "study"));
                named(&subjects, id)?;
                order.push(Turn {
                    subject: id.into(),
                    kind: kind.into(),
                });
            }
            args.finish()?;
            plan::agree(store, &order)?;
            Ok(Output::said(format!(
                "Agreed. {} turns in a round, starting now.",
                order.len()
            )))
        }
        "pace" => {
            let days = args.rest();
            args.finish()?;
            let valid = days.len() == 7
                && days
                    .iter()
                    .all(|day| day.len() == 1 && day.as_bytes()[0].is_ascii_digit());
            if !valid {
                return refuse("Give seven numbers from Monday to Sunday, such as 3 3 3 3 0 0 0.");
            }
            store.set("pace", Some(&days.concat()))?;
            Ok(Output::said(format!(
                "{} blocks a week.",
                days.iter().map(|day| number(day).unwrap_or(0)).sum::<i64>()
            )))
        }
        "ease" => {
            let from = args.need("the day it starts, or off")?;
            args.finish()?;
            if from == "off" {
                store.set("ease", None)?;
                return Ok(Output::said("Every block counts from now on."));
            }
            let Some(day) = Day::parse(&from) else {
                return refuse(format!("{from} is not a date such as 2026-12-28."));
            };
            // Weeks are counted from their Monday.
            let monday = Day(day.0 - i64::try_from(day.weekday()).unwrap_or(0));
            store.set("ease", Some(&monday.to_string()))?;
            Ok(Output::said(format!(
                "Easing in from {}: one block a day, then one more each week.",
                monday.long()
            )))
        }
        "setting" => {
            let (key, value) = (args.need("which setting")?, args.need("a value")?);
            args.finish()?;
            let value = match (key.as_str(), value.as_str()) {
                (_, "off") => None,
                ("planning", link) => Some(launch::thread_link(link)?),
                (_, value) => Some(value.to_owned()),
            };
            store.set(setting_key(&key)?, value.as_deref())?;
            Ok(Output::said(format!(
                "{key}: {}",
                value.as_deref().unwrap_or("off")
            )))
        }
        "add" => {
            let kind = args.need("what to add")?;
            let fields = args.rest();
            args.finish()?;
            edit::add(store, &kind, &fields).map(Output::said)
        }
        "set" => {
            let (kind, key) = (args.need("what to change")?, args.need("which one")?);
            let fields = args.rest();
            args.finish()?;
            edit::set(store, &kind, &key, &fields).map(Output::said)
        }
        "remove" => {
            let (kind, key, again) = (
                args.need("what to remove")?,
                args.need("which one")?,
                args.flag("again"),
            );
            args.finish()?;
            edit::remove(store, &kind, &key, again).map(Output::said)
        }
        _ => refuse(format!(
            "There is no command \"{verb}\". `maths help` lists them."
        )),
    }
}

fn start(store: &Store, id: Option<&str>, quiet: bool) -> Result<Output> {
    let today = Today::load(store)?;
    if let Some(clock) = &today.clock {
        return refuse(format!(
            "{} is already running. Stop it first with `maths stop`.",
            today.subjects[named(&today.subjects, &clock.subject)?].name
        ));
    }
    let (index, step) = match (id, &today.next) {
        (Some(id), _) => {
            let index = named(&today.subjects, id)?;
            plan::first(store, id)?;
            (index, today.subjects[index].step(today.date, 0))
        }
        (None, Some(next)) => (next.subject, next.step.clone()),
        (None, None) => {
            return refuse("The order is empty. Agree one with `maths order <subject> ...`.");
        }
    };
    let subject = &today.subjects[index];
    plan::start_clock(store, subject, &step)?;
    let mut output = Output::said(format!("Started {}.", subject.name));
    if !quiet {
        // The tutor comes last, so it is the window in front.
        if let (Some(file), Step::Section(section)) = (&subject.file, &step) {
            output.open.push(launch::Target::Book {
                file: file.clone(),
                page: subject.sections[*section].page,
            });
        }
        output.open.extend(
            today
                .thread(index)
                .map(|link| launch::Target::Thread(link.to_owned())),
        );
    }
    output.json["open"] = output.open.iter().map(launch::Target::link).collect();
    Ok(output)
}

fn stop(store: &Store, mut args: Args) -> Result<Output> {
    let finish = args.flag("finish");
    let result = match (args.flag("passed"), args.flag("failed")) {
        (true, true) => return refuse("Say --passed or --failed, not both."),
        (passed, failed) => (passed || failed).then_some(passed),
    };
    let (score, minutes, note) = (
        args.option("score"),
        args.number("minutes")?,
        args.option("note"),
    );
    args.finish()?;
    let subjects = plan::subjects(store)?;
    let Some(clock) = plan::clock(store, &subjects)? else {
        return refuse("No session is running. Record one with `maths log <subject> <minutes>`.");
    };
    // A sitting shorter than a minute still happened, and one left running overnight did not.
    let minutes = minutes.unwrap_or_else(|| clock.minutes(store.now).clamp(1, plan::LONGEST));
    let subject = &subjects[named(&subjects, &clock.subject)?];
    let section = match (&clock.step, result) {
        (Step::Section(index), None) => Some(subject.sections[*index].id),
        (Step::Section(_), Some(_)) => {
            return refuse("This was a section, not a check. Use --finish when it is done.");
        }
        (Step::Check(_) | Step::Final, None) if finish => {
            return refuse("Say whether the check was --passed or --failed.");
        }
        _ => None,
    };
    store.set("clock", None)?;
    record(
        store,
        &Entry {
            subject: Some(&clock.subject),
            section,
            day: store.today,
            minutes,
            kind: None,
            note: note.as_deref().unwrap_or_default(),
            finish,
        },
    )?;
    let mut text = format!("Recorded {} of {}.", duration(minutes), subject.name);
    if let Some(passed) = result {
        text = format!(
            "{text} {}",
            take_check(store, subject, &clock.step, passed, score.as_deref())?
        );
    }
    Ok(Output::said(text))
}

struct Entry<'a> {
    subject: Option<&'a str>,
    section: Option<i64>,
    day: Day,
    minutes: i64,
    /// `None` takes the kind of the turn it uses up.
    kind: Option<&'a str>,
    note: &'a str,
    finish: bool,
}

/// Writes one session, uses up its turn and finishes its section when asked.
fn record(store: &Store, entry: &Entry) -> Result<()> {
    if !(1..=24 * 60).contains(&entry.minutes) {
        return refuse("A session lasts between 1 minute and a day.");
    }
    let turn = match entry.subject {
        Some(subject) if entry.kind != Some("review") => plan::take(store, subject)?,
        _ => None,
    };
    let kind = entry.kind.unwrap_or_else(|| {
        turn.as_ref()
            .map_or("study", |(_, turn)| turn.kind.as_str())
    });
    // Undo reopens a section only if this session is what closed it.
    let finished = match entry.section {
        Some(section) if entry.finish => finish_section(store, section)?,
        _ => false,
    };
    store.run(
        "INSERT INTO session (subject, section, day, minutes, kind, note, finished, took, took_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            entry.subject, entry.section, entry.day.to_string(), entry.minutes, kind, entry.note, finished,
            turn.as_ref().map(|(_, turn)| &turn.kind), turn.as_ref().map(|(at, _)| at)
        ],
    )?;
    Ok(())
}

/// Closes a section and says whether it was open.
fn finish_section(store: &Store, id: i64) -> Result<bool> {
    let day = store.today.to_string();
    let changed = store.run(
        "UPDATE section SET status = 'done', done_on = ?2, read_on = COALESCE(read_on, ?2) WHERE id = ?1 AND status <> 'done'",
        params![id, day],
    )?;
    Ok(changed > 0)
}

fn log(store: &Store, mut args: Args) -> Result<Output> {
    let id = args.need("which subject, or review")?;
    let minutes = number(&args.need("how many minutes")?)?;
    let (finish, again) = (args.flag("finish"), args.flag("again"));
    let (kind, note, day) = (
        args.option("kind"),
        args.option("note").unwrap_or_default(),
        args.option("day"),
    );
    if args.option("block").is_some() {
        return refuse(
            "There are no numbered blocks any more. Leave --block out; the order looks after itself.",
        );
    }
    args.finish()?;
    let day = match day {
        Some(text) => match Day::parse(&text) {
            Some(day) if day <= store.today => day,
            Some(_) => return refuse("That day has not come yet."),
            None => return refuse(format!("{text} is not a date such as 2026-12-25.")),
        },
        None => store.today,
    };
    if id == "review" {
        record(
            store,
            &Entry {
                subject: None,
                section: None,
                day,
                minutes,
                kind: Some("review"),
                note: &note,
                finish: false,
            },
        )?;
        return Ok(Output::said(format!(
            "Recorded {} of review.",
            duration(minutes)
        )));
    }
    let subjects = plan::subjects(store)?;
    let subject = &subjects[named(&subjects, &id)?];
    // The app and a tutor may both record the same sitting.
    let earlier = store.one(
        "SELECT SUM(minutes) FROM session WHERE subject = ?1 AND day = ?2 HAVING COUNT(*) > 0",
        params![id, day.to_string()],
        |row| row.get::<_, i64>(0),
    )?;
    if let (Some(earlier), false) = (earlier, again) {
        return refuse(format!(
            "{} already has {} on {day}. Add --again if this is another session.",
            subject.name,
            duration(earlier)
        ));
    }
    if plan::clock(store, &subjects)?.is_some_and(|clock| clock.subject == id) {
        store.set("clock", None)?;
    }
    let section = match subject.step(store.today, 0) {
        Step::Section(index) => Some(subject.sections[index].id),
        Step::Check(_) | Step::Final if finish => {
            return refuse(format!(
                "A check is next. Use `maths check {id} passed|failed`."
            ));
        }
        Step::Check(_) | Step::Final => None,
    };
    record(
        store,
        &Entry {
            subject: Some(&id),
            section,
            day,
            minutes,
            kind: kind.as_deref(),
            note: &note,
            finish,
        },
    )?;
    Ok(Output::said(format!(
        "Recorded {} of {}.",
        duration(minutes),
        subject.name
    )))
}

fn undo(store: &Store) -> Result<Output> {
    struct Last {
        id: i64,
        subject: Option<String>,
        section: Option<i64>,
        minutes: i64,
        finished: bool,
        took: Option<String>,
        took_at: Option<usize>,
    }
    let last = store.one(
        "SELECT id, subject, section, minutes, finished, took, took_at FROM session ORDER BY id DESC LIMIT 1",
        [],
        |row| {
            Ok(Last {
                id: row.get(0)?,
                subject: row.get(1)?,
                section: row.get(2)?,
                minutes: row.get(3)?,
                finished: row.get(4)?,
                took: row.get(5)?,
                took_at: row.get(6)?,
            })
        },
    )?;
    let Some(last) = last else {
        return refuse("Nothing is recorded yet.");
    };
    if let (Some(section), true) = (last.section, last.finished) {
        store.run(
            "UPDATE section SET status = 'todo', done_on = NULL WHERE id = ?1",
            [section],
        )?;
    }
    store.run("DELETE FROM session WHERE id = ?1", [last.id])?;
    let name = match &last.subject {
        Some(id) => store
            .one("SELECT name FROM subject WHERE id = ?1", [id], |row| {
                row.get(0)
            })?
            .unwrap_or_else(|| id.clone()),
        None => "review".into(),
    };
    if let (Some(subject), Some(kind)) = (last.subject, last.took) {
        plan::give_back(store, last.took_at.unwrap_or(0), Turn { subject, kind })?;
    }
    Ok(Output::said(format!(
        "Took back {} of {name}.",
        duration(last.minutes)
    )))
}

fn exercise(store: &Store, mut args: Args) -> Result<Output> {
    let what = args.need("add, mark or remove")?;
    let (subject, label) = (args.need("which subject")?, args.need("which section")?);
    let section = edit::section(store, &format!("{subject}/{label}"))?;
    let difficulty = args.option("difficulty");
    let mut labels = args.rest();
    args.finish()?;
    let day = store.today.to_string();
    let result = if what == "mark" { labels.pop() } else { None };
    if labels.is_empty() {
        return refuse("Say which exercises.");
    }
    for exercise in &labels {
        let changed = match (what.as_str(), &result) {
            ("add", _) => {
                let Some(difficulty) = &difficulty else {
                    return refuse(
                        "Say how hard they are with --difficulty routine, medium or hard.",
                    );
                };
                // Setting one again keeps the mark it already has.
                store.run(
                    "INSERT INTO exercise (section, label, difficulty, changed_on) VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT DO UPDATE SET difficulty = excluded.difficulty",
                    params![section, exercise, difficulty, day],
                )?
            }
            ("mark", Some(result)) => {
                if !["unaided", "hint", "unsolved", "assigned"].contains(&result.as_str()) {
                    return refuse(format!(
                        "Mark it unaided, hint, unsolved or assigned, not {result}."
                    ));
                }
                store.run(
                    "UPDATE exercise SET result = ?3, changed_on = ?4 WHERE section = ?1 AND label = ?2",
                    params![section, exercise, result, day],
                )?
            }
            ("remove", _) => store.run(
                "DELETE FROM exercise WHERE section = ?1 AND label = ?2",
                params![section, exercise],
            )?,
            _ => return refuse("Say add, mark or remove."),
        };
        if changed == 0 {
            return refuse(format!("{subject} {label} has no exercise {exercise}."));
        }
    }
    let subjects = plan::subjects(store)?;
    let now = subjects
        .iter()
        .flat_map(|subject| &subject.sections)
        .find(|found| found.id == section);
    let (standing, secure) = now.map_or((String::new(), false), |now| {
        (now.exercises(), now.secure())
    });
    let mut output = Output::said(format!(
        "{subject} {label}: {standing}{}",
        if secure { ", secure." } else { "." }
    ));
    output.json["secure"] = secure.into();
    Ok(output)
}

/// Records a check by its number, or the one a subject has reached.
fn check(store: &Store, which: &str, passed: bool, score: Option<&str>) -> Result<Output> {
    if let Ok(id) = which.parse::<i64>() {
        if set_result(store, id, passed, score)? == 0 {
            return refuse(format!("There is no check {id}."));
        }
        return Ok(Output::said(if passed {
            "Passed."
        } else {
            "Recorded. It stays open."
        }));
    }
    let subjects = plan::subjects(store)?;
    let subject = &subjects[named(&subjects, which)?];
    let waiting = subject
        .chapters()
        .into_iter()
        .map(|(chapter, _)| chapter)
        .find(|chapter| subject.check_opens(chapter).is_some());
    let step = match (waiting, subject.step(store.today, 0)) {
        (Some(chapter), _) => Step::Check(chapter.to_owned()),
        (None, Step::Section(_)) => {
            return refuse(format!(
                "{} has no chapter waiting for its check.",
                subject.name
            ));
        }
        (None, step) => step,
    };
    take_check(store, subject, &step, passed, score).map(Output::said)
}

fn set_result(store: &Store, id: i64, passed: bool, score: Option<&str>) -> Result<usize> {
    store.run(
        "UPDATE exam SET status = ?2, score = ?3, taken_on = ?4 WHERE id = ?1",
        params![
            id,
            if passed { "passed" } else { "failed" },
            score,
            store.today.to_string()
        ],
    )
}

fn take_check(
    store: &Store,
    subject: &Subject,
    step: &Step,
    passed: bool,
    score: Option<&str>,
) -> Result<String> {
    let (kind, chapter, title) = match step {
        Step::Check(chapter) => (
            "chapter",
            Some(chapter.as_str()),
            format!("Check: {chapter}"),
        ),
        _ => ("final", None, "Final assessment".into()),
    };
    let known = subject.exams.iter().find(|exam| {
        exam.kind == kind && exam.chapter.as_deref() == chapter && exam.status != "passed"
    });
    let id = match known {
        Some(exam) => exam.id,
        None => {
            store.run(
                "INSERT INTO exam (subject, chapter, title, kind) VALUES (?1, ?2, ?3, ?4)",
                params![subject.id, chapter, title, kind],
            )?;
            store.db.last_insert_rowid()
        }
    };
    set_result(store, id, passed, score)?;
    if kind == "final" && passed {
        store.run(
            "UPDATE subject SET status = 'done' WHERE id = ?1",
            [&subject.id],
        )?;
        store.run(
            "UPDATE course SET status = 'done' WHERE subject = ?1",
            [&subject.id],
        )?;
        return Ok(format!("{} is finished.", subject.name));
    }
    Ok(if passed {
        "Passed.".into()
    } else {
        "It comes back in a few days.".into()
    })
}

// ---- The file itself ---------------------------------------------------------

fn bring_in(home: &Path, mut args: Args) -> Result<Output> {
    let old = args.need("where the old maths.db is")?;
    let replace = args.flag("replace");
    args.finish()?;
    if store::file(home).exists() && !replace {
        return refuse(
            "There is study data here already. Add --replace to put the old data in its place; a copy is kept.",
        );
    }
    let fresh = Store::in_memory(home)?;
    let report = import::import(&fresh, Path::new(&old))?;
    // The old app has none of these, so what was chosen here stays.
    if let Ok(current) = Store::open(home) {
        for key in ["planning", "browser-profile", "remind", "side-by-side"] {
            fresh.set(key, current.setting(key)?.as_deref())?;
        }
    }
    let kept = fresh.save_as_current()?;
    let mut text = String::from("Brought in:\n");
    for (table, count) in &report.rows {
        _ = writeln!(text, "  {count:>4} {table}");
    }
    if let Some(kept) = &kept {
        _ = writeln!(text, "The data that was here is kept at {}", kept.display());
    }
    let rows: serde_json::Map<String, Value> = report
        .rows
        .iter()
        .map(|(name, count)| ((*name).into(), (*count).into()))
        .collect();
    Ok(Output::new(
        text,
        json!({ "ok": true, "rows": rows, "kept": kept }),
    ))
}

fn restore(home: &Path, mut args: Args) -> Result<Output> {
    let Some(day) = args.take() else {
        args.finish()?;
        let copies: Vec<String> = store::list_backups(home)?
            .iter()
            .filter_map(|path| Some(path.file_stem()?.to_string_lossy().into_owned()))
            .collect();
        let text = if copies.is_empty() {
            "No copies yet. One is kept each day before the first change.\n".into()
        } else {
            format!(
                "Copies, each from before that day's first change:\n  {}\n",
                copies.join("\n  ")
            )
        };
        return Ok(Output::new(text, json!({ "copies": copies })));
    };
    args.finish()?;
    let kept = store::restore(home, &day)?;
    Ok(Output::said(format!(
        "Put back the copy from {day}. What it replaced is at {}",
        kept.display()
    )))
}
