//! Every command, for the command line and the app alike.

use std::{fmt::Write as _, path::Path};

use serde_json::{Value, json};

use crate::{
    about,
    args::{Args, number},
    books,
    day::{Day, duration},
    edit, import, launch,
    plan::{self, Place, Step, Subject},
    record::{Exam, Exercise, Record, Session, Skill, Turn, Video, fresh, next},
    store::{self, Disk, Result, Store, refuse},
    today::{Today, exam_json, subject_json},
};

pub const HELP: &str = "\
maths                              what to do next (also: maths today)
maths start [subject]              start it: opens the tutor and the book, and the clock runs
           [--minutes 20]          it began so long ago  [--quiet] opens nothing
maths stop [subject] [--finish]    record the session; --finish when the section is done
           [--passed|--failed]     for a check  [--score 4/5] [--minutes 50] [--note ...]
maths discard [subject]            forget the session that is running
maths log <subject|review> <minutes> [--finish] [--kind tutor] [--day 2026-12-25] [--note ...] [--again]
maths undo [subject|review]        take back the last recorded session
maths first <subject> [--undo]     do this subject next; the others keep their order
maths open <subject> [tutor|book|video] [section]

maths subject <subject> [section]  its sections, exercises, skills and sessions; or what one section
                                   needs, what it opens and its exercises
maths unit done|todo <subject> <section>
maths exercise add <subject> <section> <labels...> --difficulty routine|medium|hard
maths exercise mark <subject> <section> <labels...> unaided|hint|unsolved|assigned
maths skill set <subject> <skill> <0-5>
maths check <subject|number> passed|failed [--score 4/5] [--again]
maths video done|todo <number>
maths courses                      the whole path; `maths course <id>` shows its books

maths order [subject[:tutor] ...]  see or agree the order of courses
maths pace [mon tue wed thu fri sat sun]   blocks on each day, such as 3 3 3 3 0 0 0
maths ease <date|off>              ease in: one block a day in that week, two in the next
maths setting <planning|browser-profile> [value|off]
maths setting <remind|side-by-side|menu-bar> [08:30|on|off]
maths add|set|remove <kind> ...    change anything else (maths help edit)

maths import <old maths.db> [--replace]
maths restore [day]                list the daily copies, or put one back

maths app                          open the app in the menu bar
maths show [today|calendar|courses|books|videos] / hide / quit
maths show <subject>[/<section>[/<exercise>]] | book:<subject> | video:<number> | 2027-01-04
maths login [on|off]               whether it opens by itself when you log in
maths state                        what the app's window shows, as JSON
maths press <control>              press a control by its name
maths menu [choice]                what the menu offers, or take one of its choices: Study Days/Friday
maths screenshot <file.png> [--light|--dark] [--width 1120] [--window]
maths drive <tool> [json]          run a cua-driver tool on the app

Add --json to any command to read the answer as JSON.
";

/// What can be set with `maths setting`.
const SETTINGS: [&str; 5] = [
    "planning",
    "browser-profile",
    "remind",
    "side-by-side",
    "menu-bar",
];

/// What a command says, for a person and for a program.
#[derive(Debug)]
pub struct Output {
    pub text: String,
    /// Nothing, unless it was asked for.
    pub json: Value,
    /// Things to open once the change is saved.
    pub open: Vec<launch::Target>,
    /// Whether the study data may be another now.
    pub changed: bool,
}

impl Output {
    fn new(text: impl Into<String>, json: Option<Value>) -> Self {
        Self {
            text: text.into(),
            json: json.unwrap_or_default(),
            open: Vec::new(),
            changed: false,
        }
    }

    fn said(text: impl Into<String>) -> Self {
        let text = text.into();
        let json = json!({ "ok": true, "message": text });
        Self::new(text, Some(json))
    }
}

/// Runs one command on the study data. The answer has JSON if `as_json` asks for it.
pub fn run(disk: &dyn Disk, words: &[String], as_json: bool) -> Result<Output> {
    let verb = words.first().map_or("today", String::as_str);
    let mut args = Args::parse(words.get(1..).unwrap_or_default())?;
    // These work on the file itself, and must also work when it is damaged or missing.
    match verb {
        "import" => return bring_in(disk, args),
        "restore" => return restore(disk, args),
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
    let reading = matches!(verb, "today" | "subject" | "courses" | "course" | "open")
        || (matches!(verb, "order" | "pace" | "setting")
            && words.len() < if verb == "setting" { 3 } else { 2 });
    if reading {
        return read(&Store::open(disk)?, verb, args, as_json);
    }
    let mut output = Store::change(disk, |store| {
        let studying = running(&store.record);
        let output = write(store, verb, args)?;
        if studying && store.record.setting("clock").is_some() && !running(&store.record) {
            return refuse("That is being studied now. Stop it first with `maths stop`.");
        }
        Ok(output)
    })?;
    output.changed = true;
    Ok(output)
}

/// Whether a session is under way for something that is still in the plan.
fn running(record: &Record) -> bool {
    record.setting("clock").is_some() && plan::clock(record, &plan::subjects(record)).is_some()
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

fn read(store: &Store, verb: &str, mut args: Args, as_json: bool) -> Result<Output> {
    let record = &store.record;
    match verb {
        "today" => {
            args.finish()?;
            let today = Today::load(store);
            Ok(Output::new(today.text(), as_json.then(|| today.json())))
        }
        "subject" => {
            let id = args.need("which subject")?;
            let section = args.take();
            args.finish()?;
            match section {
                Some(label) => section_page(record, &id, &label, as_json),
                None => subject_page(record, &id, as_json),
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
            Ok(courses(record, as_json))
        }
        "course" => {
            let id = args.need("which course")?;
            args.finish()?;
            course(record, &id)
        }
        "order" => {
            let order: Vec<String> = plan::rotation(record).iter().map(turn_word).collect();
            let next: Vec<_> = plan::upcoming(record, None).take(order.len()).collect();
            let next: Vec<String> = next.iter().map(turn_word).collect();
            let text = format!(
                "One round: {}\nFrom here:  {}\n",
                order.join(" "),
                next.join(" ")
            );
            Ok(Output::new(
                text,
                Some(json!({ "round": order, "next": next })),
            ))
        }
        "pace" => {
            let pace = plan::pace(record);
            let ease = record.setting("ease");
            let today = plan::target(record, store.today);
            let days = pace.map(|blocks| blocks.to_string()).join(" ");
            let mut text = format!("Blocks from Monday to Sunday: {days}. Today: {today}.\n");
            if let Some(ease) = ease {
                _ = writeln!(text, "Easing in from {ease}.");
            }
            Ok(Output::new(
                text,
                Some(json!({ "blocks": pace, "ease": ease, "today": today })),
            ))
        }
        _ => {
            let key = args.need("which setting")?;
            args.finish()?;
            let value = record.setting(setting_key(&key)?);
            let value = value.or((key == "side-by-side").then_some("on"));
            Ok(Output::new(
                format!("{}\n", value.unwrap_or("off")),
                Some(json!({ "value": value })),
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
    match SETTINGS.into_iter().find(|key| *key == name) {
        Some(key) => Ok(key),
        None => refuse(format!(
            "There is no setting {name}. There are: {}.",
            SETTINGS.join(", ")
        )),
    }
}

/// What is stored for a setting: nothing for what it is from the start.
fn setting(key: &str, value: &str) -> Result<Option<String>> {
    let kept = match (setting_key(key)?, value) {
        ("side-by-side", "on")
        | ("menu-bar" | "remind" | "planning" | "browser-profile", "off") => {
            return Ok(None);
        }
        ("side-by-side", "off") | ("menu-bar", "on") | ("browser-profile", _) => value.into(),
        ("planning", link) => launch::thread_link(link)?,
        ("remind", time) => {
            let time = time.split_once(':').and_then(|(hour, minute)| {
                let (hour, minute) = (hour.parse::<u8>().ok()?, minute.parse::<u8>().ok()?);
                (hour < 24 && minute < 60).then(|| format!("{hour:02}:{minute:02}"))
            });
            return match time {
                Some(time) => Ok(Some(time)),
                None => refuse(format!("{value} is not a time such as 08:30, or off.")),
            };
        }
        _ => return refuse(format!("{key} is on or off, not {value}.")),
    };
    Ok(Some(kept))
}

/// The course with this id, if it can have turns.
fn studied<'a>(subjects: &'a [Subject], id: &str) -> Result<&'a Subject> {
    let subject = &subjects[named(subjects, id)?];
    if subject.status == "active" {
        return Ok(subject);
    }
    refuse(format!(
        "{} is {}, so it has no turns. `maths set subject {id} status=active` takes it up, and `maths order` gives it turns.",
        subject.name, subject.status
    ))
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

fn subject_page(record: &Record, id: &str, as_json: bool) -> Result<Output> {
    let subjects = plan::subjects(record);
    let at = named(&subjects, id)?;
    let subject = &subjects[at];
    let mut text = format!(
        "{}\n{}\n{} in {} session{}\n",
        subject.name,
        subject.book,
        duration(subject.minutes),
        subject.sessions,
        if subject.sessions == 1 { "" } else { "s" }
    );
    for (chapter, sections) in subject.chapters() {
        _ = writeln!(text, "\n{chapter}");
        for section in sections {
            let mark = if section.done { "■" } else { "□" };
            let mut note = section.exercises();
            if section.unsolved() > 0 {
                _ = write!(note, ", {} unsolved", section.unsolved());
            }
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
    if !subject.exams.is_empty() {
        text += "\nChecks\n";
        for exam in &subject.exams {
            let day = exam.taken_on.map(|day| format!(", {day}"));
            _ = writeln!(
                text,
                "  {:<3} {}: {}{}",
                exam.id,
                exam.name(),
                exam.result().to_lowercase(),
                day.unwrap_or_default()
            );
        }
    }
    let own = |row: &&Session| row.subject.as_deref() == Some(id);
    text += &sittings(record, own);
    let json = as_json.then(|| {
        let mut json = subject_json(subject);
        json["sections"] = (0..subject.sections.len())
            .map(|index| section_json(&subjects, (at, index), &record.exercises))
            .collect();
        json["skills"] = (subject.skills.iter())
            .map(|(name, level)| json!({ "name": name, "level": level }))
            .collect();
        json["checks"] = subject.exams.iter().map(exam_json).collect();
        json["videos"] = (record.videos.iter())
            .filter(|row| row.subject == id)
            .map(|row| json!({ "id": row.id, "title": row.title, "url": row.url, "done": row.status == "done" }))
            .collect();
        let sessions = record.sessions.iter();
        let mut sessions: Vec<_> = sessions
            .filter(|row| row.subject.as_deref() == Some(id))
            .collect();
        sessions.sort_by_key(|row| std::cmp::Reverse((row.day, row.id)));
        let label = |id| subject.sections.iter().find(|section| Some(section.id) == id);
        json["log"] = (sessions.iter())
            .map(|row| {
                json!({
                    "id": row.id, "day": row.day.to_string(), "minutes": row.minutes,
                    "kind": row.kind, "note": row.note,
                    "section": label(row.section).map(|section| &section.label),
                })
            })
            .collect();
        json
    });
    Ok(Output::new(text, json))
}

/// The last of these sessions, the newest first, each with its section and its note.
fn sittings(record: &Record, own: impl Fn(&&Session) -> bool) -> String {
    const SHOWN: usize = 5;
    let mut sessions: Vec<_> = record.sessions.iter().filter(own).collect();
    sessions.sort_by_key(|row| std::cmp::Reverse((row.day, row.id)));
    let mut text = String::new();
    if !sessions.is_empty() {
        text += "\nLast sessions\n";
    }
    for row in sessions.into_iter().take(SHOWN) {
        let section = record
            .sections
            .iter()
            .find(|one| Some(one.id) == row.section);
        let exam = record.exams.iter().find(|one| Some(one.id) == row.exam);
        let what = section.map(|one| one.label.clone());
        let what = what.or_else(|| exam.map(|one| format!("check of {}", one.name())));
        let parts = [Some(duration(row.minutes)), what];
        let parts: Vec<_> = parts.into_iter().chain([row.said()]).flatten().collect();
        _ = writeln!(text, "  {}  {}", row.day, parts.join(", "));
    }
    text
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
        "label": section.label, "title": section.title, "chapter": section.chapter, "page": section.in_file, "printed": section.page,
        "done": section.done, "done_on": section.done_on.map(|day| day.to_string()),
        "secure": section.secure(), "exercises": own,
        "needs": plan::keys(subjects, &plan::needs(subjects, place)),
        "opens": plan::keys(subjects, &plan::opens(subjects, place)),
    })
}

/// One section: what it needs, what it opens, and its exercises.
fn section_page(record: &Record, id: &str, label: &str, as_json: bool) -> Result<Output> {
    edit::section(record, &format!("{id}/{label}"))?;
    let subjects = plan::subjects(record);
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
    if section.set > 0 {
        _ = writeln!(text, "\nExercises, {}", section.exercises());
    }
    for one in record
        .exercises
        .iter()
        .filter(|one| one.section == section.id)
    {
        _ = writeln!(
            text,
            "  {:<5} {:<8} {}",
            one.label, one.difficulty, one.result
        );
    }
    text += &sittings(record, |row| row.section == Some(section.id));
    let json = as_json.then(|| section_json(&subjects, place, &record.exercises));
    Ok(Output::new(text, json))
}

fn open(store: &Store, id: &str, what: Option<&str>, label: Option<&str>) -> Result<Output> {
    let today = Today::load(store);
    if id == "planning" {
        let link = today.planning.map(launch::Target::Thread);
        return finish_open("Planning", link.into_iter().collect());
    }
    let index = named(&today.subjects, id)?;
    let subject = &today.subjects[index];
    // Without a section, the one this subject has reached.
    let section = match (label, subject.step(today.date, 0)) {
        (Some(label), _) => {
            edit::section(&store.record, &format!("{id}/{label}"))?;
            subject
                .sections
                .iter()
                .find(|section| section.label == label)
        }
        (None, Step::Section(section)) => subject.sections.get(section),
        (None, Step::Check(_) | Step::Final) => None,
    };
    let page = section.and_then(|section| section.in_file);
    let tutor = today
        .thread(index)
        .map(|link| launch::Target::Thread(link.to_owned()));
    let book = subject.file.clone().map(|file| launch::Target::Book {
        course: id.to_owned(),
        file,
        page,
    });
    // One that was watched is opened again only in its own sitting, or for a section that is named.
    let video = match section {
        Some(section) if label.is_some() => plan::video(&store.record, id, section.id),
        _ => plan::watched(&store.record, id, today.date).or(subject.video.as_ref()),
    };
    let video = video.map(|video| launch::Target::Web(video.url.clone()));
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
        Some(json!({ "ok": true, "open": links })),
    );
    output.open = open;
    Ok(output)
}

fn courses(record: &Record, as_json: bool) -> Output {
    let subjects = plan::subjects(record);
    let mut text = String::new();
    let mut phase = 0;
    for course in &record.courses {
        if course.phase != phase {
            phase = course.phase;
            let gap = if text.is_empty() { "" } else { "\n" };
            _ = writeln!(text, "{gap}Phase {phase}");
        }
        let mark = match (&course.subject, course.status.as_str()) {
            (_, "done") => ", done",
            (Some(id), _) => {
                let subject = subjects.iter().find(|row| row.id == *id);
                let rests = subject.and_then(Subject::rests);
                &format!(", {}", rests.unwrap_or("studying").to_lowercase())
            }
            (None, "next") => ", next",
            _ => "",
        };
        _ = writeln!(text, "  {:<24} {}{mark}", course.id, course.title);
    }
    let json = as_json.then(|| {
        let courses = record.courses.iter().map(|row| {
            json!({
                "id": row.id, "title": row.title, "phase": row.phase, "status": row.status,
                "subject": row.subject, "plan": row.book, "note": row.note, "harvard": row.harvard,
            })
        });
        courses.collect()
    });
    Output::new(text, json)
}

fn course(record: &Record, id: &str) -> Result<Output> {
    let Some(course) = record.courses.iter().find(|course| course.id == id) else {
        return refuse(format!(
            "There is no course {id}. `maths courses` lists them."
        ));
    };
    let (title, note) = (&course.title, &course.note);
    let (words, needs) = (about::words(id).unwrap_or_default(), about::needs(id));
    let books = books::of(record, id)?;
    let mut text = format!("{title}\n");
    for line in [words, note] {
        if !line.is_empty() {
            _ = writeln!(text, "{line}");
        }
    }
    if !needs.is_empty() {
        _ = writeln!(text, "Builds on: {}", needs.join(", "));
    }
    for book in &books {
        let word = |key: &str| book[key].as_str().unwrap_or_default().to_owned();
        _ = writeln!(
            text,
            "  {:<4} {}, {}{}{}{}",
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
            match book["cited_by"].as_array().map_or(0, Vec::len) {
                0 => String::new(),
                count => format!(", {count} of 10 departments"),
            },
        );
    }
    Ok(Output::new(
        text,
        Some(json!({
            "id": id, "title": title, "about": words, "needs": needs, "note": note, "books": books,
        })),
    ))
}

// ---- Changing ----------------------------------------------------------------

fn write(store: &mut Store, verb: &str, mut args: Args) -> Result<Output> {
    let record = &mut store.record;
    match verb {
        "start" => {
            let subject = args.take();
            let (quiet, ago) = (args.flag("quiet"), args.number("minutes")?);
            args.finish()?;
            start(store, subject.as_deref(), ago.unwrap_or(0), quiet)
        }
        "stop" => stop(store, args),
        "discard" => {
            let meant = args.take();
            args.finish()?;
            if record.setting("clock").is_none() {
                return refuse("No session is running.");
            }
            let subjects = plan::subjects(record);
            let clock = plan::clock(record, &subjects);
            if let Some(clock) = &clock {
                reach(record, meant.as_deref(), &clock.subject, "is running")?;
            }
            record.set("clock", None);
            let lost = clock.and_then(|clock| Some((clock.lost(store.now)?, clock.subject)));
            Ok(Output::said(match lost {
                Some((minutes, id)) => format!(
                    "Forgot the session of {}. `maths start {id} --minutes {minutes}` goes on with it.",
                    duration(minutes)
                ),
                None => "Forgot the session.".into(),
            }))
        }
        "log" => log(store, args),
        "undo" => {
            let meant = args.take();
            args.finish()?;
            undo(record, meant.as_deref())
        }
        "first" => {
            let (id, back) = (args.need("which subject")?, args.flag("undo"));
            args.finish()?;
            let subjects = plan::subjects(record);
            let subject = studied(&subjects, &id)?;
            if back {
                if plan::put_first(record) != Some(&id) {
                    return refuse(format!(
                        "{} was not put first, or something was studied since.",
                        subject.name
                    ));
                }
                plan::not_first(record);
                return Ok(Output::said(format!(
                    "{} is back in its turn.",
                    subject.name
                )));
            }
            plan::first(record, &id);
            Ok(Output::said(format!("{} is next.", subject.name)))
        }
        "unit" => {
            let what = args.need("done or todo")?;
            let (subject, label) = (args.need("which subject")?, args.need("which section")?);
            args.finish()?;
            let id = edit::section(record, &format!("{subject}/{label}"))?;
            match what.as_str() {
                "done" => {
                    let bare = !record.exercises.iter().any(|row| row.section == id);
                    if finish_section(record, id, store.today) {
                        // Studied today, so that is the session that brought it to its end.
                        let mut today = record.sessions.iter_mut();
                        let own =
                            |row: &&mut Session| row.section == Some(id) && row.day == store.today;
                        if let Some(session) = today.rfind(own) {
                            session.finished = true;
                        }
                    }
                    let warning = if bare {
                        " No exercises are set for it."
                    } else {
                        ""
                    };
                    Ok(Output::said(format!("{subject} {label} is done.{warning}")))
                }
                "todo" => {
                    reopen(record, id);
                    for session in &mut record.sessions {
                        session.finished &= session.section != Some(id);
                    }
                    Ok(Output::said(format!("{subject} {label} is open again.")))
                }
                _ => refuse("Say done or todo."),
            }
        }
        "exercise" => exercise(store, args),
        "skill" => {
            let (what, subject) = (args.need("set")?, args.need("which subject")?);
            let (mut name, level) = (
                args.need("which skill")?,
                number(&args.need("a level from 0 to 5")?)?,
            );
            args.finish()?;
            if what != "set" || !(0..=5).contains(&level) {
                return refuse("Use: maths skill set <subject> <skill> <0-5>");
            }
            named(&plan::subjects(record), &subject)?;
            let skills = &mut record.skills;
            // One skill, however it is typed.
            let same = |row: &Skill| {
                row.subject == subject && row.name.to_lowercase() == name.to_lowercase()
            };
            if let Some(known) = skills.iter().find(|row| same(row)) {
                let known = known.name.clone();
                skills.retain(|row| !same(row));
                name = known;
            }
            skills.push(Skill {
                subject,
                name: name.clone(),
                level,
                changed_on: store.today,
            });
            Ok(Output::said(format!("{name}: {level} of 5.")))
        }
        "check" => {
            let which = args.need("which check: a subject or a number")?;
            let passed = match args.need("passed or failed")?.as_str() {
                "passed" => true,
                "failed" => false,
                other => return refuse(format!("Say passed or failed, not {other}.")),
            };
            let (score, again) = (args.option("score"), args.flag("again"));
            args.finish()?;
            check(store, &which, passed, score, again)
        }
        "video" => {
            let done = match args.need("done or todo")?.as_str() {
                "done" => true,
                "todo" => false,
                other => return refuse(format!("Say done or todo, not {other}.")),
            };
            let id = number(&args.need("which video, by number")?)?;
            args.finish()?;
            let Some(at) = record.videos.iter().position(|row| row.id == id) else {
                return refuse(format!("There is no video {id}."));
            };
            let day = day_of(store, &store.record.videos[at]);
            let video = &mut store.record.videos[at];
            video.status = if done { "done" } else { "todo" }.into();
            video.done_on = done.then_some(day);
            Ok(Output::said(if done {
                "Watched."
            } else {
                "Back on the list."
            }))
        }
        "order" => {
            let subjects = plan::subjects(record);
            let mut order = Vec::new();
            for word in args.rest() {
                let (id, kind) = word.split_once(':').unwrap_or((&word, "study"));
                studied(&subjects, id)?;
                order.push(Turn {
                    subject: id.into(),
                    kind: kind.into(),
                });
            }
            args.finish()?;
            let turns = match order.len() {
                1 => "1 turn".to_string(),
                count => format!("{count} turns"),
            };
            plan::agree(record, order)?;
            let out: String = plan::subjects(record)
                .iter()
                .filter(|row| row.status == "active" && !row.turns)
                .map(|row| format!("\n{} has no turn in it.", row.name))
                .collect();
            Ok(Output::said(format!(
                "Agreed. {turns} in a round, starting now.{out}"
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
            record.set("pace", Some(&days.concat()));
            Ok(Output::said(format!(
                "{} blocks a week.",
                days.iter().map(|day| number(day).unwrap_or(0)).sum::<i64>()
            )))
        }
        "ease" => {
            let from = args.need("the day it starts, or off")?;
            args.finish()?;
            if from == "off" {
                record.set("ease", None);
                return Ok(Output::said("Every block counts from now on."));
            }
            let Some(day) = Day::parse(&from) else {
                return refuse(format!("{from} is not a date such as 2026-12-28."));
            };
            // Weeks are counted from their Monday.
            let monday = Day(day.0 - i64::try_from(day.weekday()).unwrap_or(0));
            record.set("ease", Some(&monday.to_string()));
            Ok(Output::said(format!(
                "Easing in from {}: one block a day, then one more each week.",
                monday.long()
            )))
        }
        "setting" => {
            let (key, value) = (args.need("which setting")?, args.need("a value")?);
            args.finish()?;
            let kept = setting(&key, &value)?;
            record.set(&key, kept.as_deref());
            Ok(Output::said(format!("{key}: {}", kept.unwrap_or(value))))
        }
        "add" => {
            let kind = args.need("what to add")?;
            let fields = args.rest();
            args.finish()?;
            edit::add(record, &kind, &fields).map(Output::said)
        }
        "set" => {
            let (kind, key) = (args.need("what to change")?, args.need("which one")?);
            let fields = args.rest();
            args.finish()?;
            edit::set(record, &kind, &key, &fields).map(Output::said)
        }
        "remove" => {
            let (kind, key, again) = (
                args.need("what to remove")?,
                args.need("which one")?,
                args.flag("again"),
            );
            args.finish()?;
            edit::remove(record, &kind, &key, again).map(Output::said)
        }
        _ => refuse(format!(
            "There is no command \"{verb}\". `maths help` lists them."
        )),
    }
}

/// The name of a course, or of what has none.
fn name(record: &Record, id: &str) -> String {
    let mut subjects = record.subjects.iter();
    let subject = subjects.find(|subject| subject.id == id);
    subject.map_or_else(|| id.into(), |subject| subject.name.clone())
}

/// Refuses when someone means one course and would reach another, because the app or another
/// tutor was there in between.
fn reach(record: &Record, meant: Option<&str>, there: &str, is: &str) -> Result<()> {
    match meant {
        Some(meant) if meant != there => refuse(format!(
            "{} {is}, not {}.",
            name(record, there),
            name(record, meant)
        )),
        _ => Ok(()),
    }
}

/// The last session, for someone who may not know whether it was recorded.
fn last(record: &Record) -> String {
    record.sessions.last().map_or_else(String::new, |last| {
        let what = name(record, last.subject.as_deref().unwrap_or("review"));
        let minutes = duration(last.minutes);
        format!(
            " The last one recorded is {minutes} of {what} on {}.",
            last.day
        )
    })
}

/// Starts the clock, or puts it to where it would be had it started so many minutes ago.
fn start(store: &mut Store, id: Option<&str>, ago: i64, quiet: bool) -> Result<Output> {
    if !(0..=plan::AGO).contains(&ago) {
        return refuse("A session began no more than a day ago: --minutes 0 to 1440.");
    }
    let today = Today::load(store);
    if let Some(clock) = &today.clock {
        return refuse(format!(
            "{} is already running. Stop it first with `maths stop`.",
            today.subjects[named(&today.subjects, &clock.subject)?].name
        ));
    }
    let (index, step) = match (id, &today.next) {
        (Some(id), _) => {
            let index = named(&today.subjects, id)?;
            (index, today.subjects[index].step(today.date, 0))
        }
        (None, Some(next)) => (next.subject, next.step.clone()),
        (None, None) => {
            let (why, what) = today.nothing();
            return refuse(format!(
                "{why}. {what} with the Planning tutor, or name a course to study: `maths start <subject>`."
            ));
        }
    };
    let subject = &today.subjects[index];
    plan::start_clock(&mut store.record, store.now - ago * 60, subject, &step);
    let mut output = Output::said(format!("Started {}.", subject.name));
    if !quiet {
        // The tutor comes last, so it is the window in front.
        if let (Some(file), Step::Section(section)) = (&subject.file, &step) {
            output.open.push(launch::Target::Book {
                course: subject.id.clone(),
                file: file.clone(),
                page: subject.sections[*section].in_file,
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

/// The day a video is watched on: that of its sitting, which may have begun before midnight.
fn day_of(store: &Store, video: &Video) -> Day {
    let record = &store.record;
    if let Some(clock) = plan::clock(record, &plan::subjects(record))
        && clock.subject == video.subject
    {
        return store.day(clock.since);
    }
    let last = record.sessions.last();
    let forgotten = last.and_then(|last| plan::unwatched(record, last));
    let last = last.filter(|_| forgotten.is_some_and(|row| row.id == video.id));
    last.map_or(store.today, |last| last.day)
}

fn stop(store: &mut Store, mut args: Args) -> Result<Output> {
    let meant = args.take();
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
    let subjects = plan::subjects(&store.record);
    let Some(clock) = plan::clock(&store.record, &subjects) else {
        return refuse(format!(
            "No session is running.{} Record one with `maths log <subject> <minutes>`.",
            last(&store.record)
        ));
    };
    reach(
        &store.record,
        meant.as_deref(),
        &clock.subject,
        "is running",
    )?;
    let ran = clock.minutes(store.now);
    let forgotten = minutes.is_none() && ran > plan::LONGEST;
    let minutes = minutes.unwrap_or_else(|| clock.counts(store.now));
    // One that went on over midnight belongs to the evening it began.
    let day = store.day(clock.since);
    let subject = &subjects[named(&subjects, &clock.subject)?];
    if result.is_none() && score.is_some() {
        return refuse("Say whether the check was --passed or --failed.");
    }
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
    store.record.set("clock", None);
    let entry = Entry {
        subject: Some(&clock.subject),
        section,
        day,
        minutes,
        kind: None,
        note: note.as_deref().unwrap_or_default(),
        finish,
    };
    enter(store, &entry)?;
    let mut text = format!("Recorded {} of {}", duration(minutes), subject.name);
    if day != store.today {
        _ = write!(text, " on {}", day.long());
    }
    text.push('.');
    if let (true, Some(session)) = (forgotten, store.record.sessions.last()) {
        let id = session.id;
        _ = write!(
            text,
            " The clock ran for {}, so it was forgotten. If not: `maths set session {id} minutes={ran}`.",
            duration(ran)
        );
    }
    if let Some(passed) = result {
        let (id, before, check) = take_check(store, subject, &clock.step, passed, score)?;
        if let Some(session) = store.record.sessions.last_mut() {
            (session.exam, session.before) = (Some(id), before.text());
        }
        text = format!("{text} {check}");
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
fn enter(store: &mut Store, entry: &Entry) -> Result<()> {
    if !(1..=24 * 60).contains(&entry.minutes) {
        return refuse("A session lasts between 1 minute and a day.");
    }
    let record = &mut store.record;
    let turn = match entry.subject {
        Some(subject) if entry.kind != Some("review") => plan::take(record, subject),
        _ => None,
    };
    let (took_at, took) = turn.map(|(at, turn)| (at as i64, turn.kind)).unzip();
    // Undo reopens a section only if this session is what closed it.
    let finished = match entry.section {
        Some(section) if entry.finish => finish_section(record, section, entry.day),
        _ => false,
    };
    record.sessions.push(Session {
        id: next(record.sessions.iter().map(|row| row.id)),
        subject: entry.subject.map(Into::into),
        section: entry.section,
        day: entry.day,
        minutes: entry.minutes,
        kind: entry.kind.or(took.as_deref()).unwrap_or("study").into(),
        note: entry.note.into(),
        finished,
        took,
        took_at,
        ..fresh()
    });
    Ok(())
}

/// Closes a section and says whether it was open.
fn finish_section(record: &mut Record, id: i64, day: Day) -> bool {
    match record.section(id) {
        Some(section) if section.status != "done" => {
            section.status = "done".into();
            section.done_on = Some(day);
            section.read_on.get_or_insert(day);
            true
        }
        _ => false,
    }
}

fn reopen(record: &mut Record, id: i64) {
    if let Some(section) = record.section(id) {
        section.status = "todo".into();
        section.done_on = None;
    }
}

/// How long after midnight an evening may still be written down, in seconds.
const NIGHT: i64 = 6 * 60 * 60;

fn log(store: &mut Store, mut args: Args) -> Result<Output> {
    let id = args.need("which subject, or review")?;
    let minutes = number(&args.need("how many minutes")?)?;
    let again = args.flag("again");
    let (note, day) = (args.option("note").unwrap_or_default(), args.option("day"));
    // Review finishes nothing and is of one kind.
    let (finish, kind) = match id.as_str() {
        "review" => (false, None),
        _ => (args.flag("finish"), args.option("kind")),
    };
    if args.option("block").is_some() {
        return refuse(
            "There are no numbered blocks any more. Leave --block out; the order looks after itself.",
        );
    }
    args.finish()?;
    let subjects = plan::subjects(&store.record);
    let clock = plan::clock(&store.record, &subjects).filter(|clock| clock.subject == id);
    // A sitting that is under way or ended late at night may be one of the day before.
    let (from, day) = match (day, &clock) {
        (Some(text), _) => match Day::parse(&text) {
            Some(day) if day <= store.today => (day, day),
            Some(_) => return refuse("That day has not come yet."),
            None => return refuse(format!("{text} is not a date such as 2026-12-25.")),
        },
        (None, Some(clock)) => (store.day(clock.since), store.day(clock.since)),
        (None, None) => (store.day(store.now - NIGHT), store.today),
    };
    if id == "review" {
        let entry = Entry {
            subject: None,
            section: None,
            day,
            minutes,
            kind: Some("review"),
            note: &note,
            finish: false,
        };
        enter(store, &entry)?;
        return Ok(Output::said(format!(
            "Recorded {} of review.",
            duration(minutes)
        )));
    }
    let subject = &subjects[named(&subjects, &id)?];
    // The app and a tutor may both record the same sitting.
    let sessions = store.record.sessions.iter();
    let mut earlier = sessions.filter(|row| row.subject.as_ref() == Some(&id));
    let earlier = earlier.rfind(|row| (from..=day).contains(&row.day));
    if let (false, Some(earlier)) = (again, earlier) {
        let on = earlier.day;
        let own = store.record.sessions.iter();
        let own = own.filter(|row| row.subject == earlier.subject && row.day == on);
        return refuse(format!(
            "{} already has {} on {on}. Add --again if this is another session.",
            subject.name,
            duration(own.map(|row| row.minutes).sum())
        ));
    }
    let running = clock.is_some();
    if running {
        store.record.set("clock", None);
    }
    let section = match subject.step(store.today, 0) {
        Step::Section(index) => Some(subject.sections[index].id),
        Step::Check(_) | Step::Final if finish => {
            to_check(subject)?;
            return refuse(format!(
                "A check is next. Use `maths check {id} passed|failed`."
            ));
        }
        Step::Check(_) | Step::Final => None,
    };
    let entry = Entry {
        subject: Some(&id),
        section,
        day,
        minutes,
        kind: kind.as_deref(),
        note: &note,
        finish,
    };
    enter(store, &entry)?;
    Ok(Output::said(format!(
        "Recorded {} of {}{}.",
        duration(minutes),
        subject.name,
        if running {
            ", the session that was running"
        } else {
            ""
        }
    )))
}

/// What goes with a session that is taken back: the section it finished, the result of its check.
fn reopens(record: &Record, last: &Session) -> String {
    let section = record.sections.iter().filter(|_| last.finished);
    let section = section.into_iter().find(|row| Some(row.id) == last.section);
    let exam = record.exams.iter().find(|row| Some(row.id) == last.exam);
    match (section, exam) {
        (Some(row), _) => format!(" {} {} is open again.", row.label, row.title),
        (_, Some(exam)) => format!(
            " Its check went with it: {}, {}.",
            exam.name(),
            exam.result().to_lowercase()
        ),
        _ => String::new(),
    }
}

fn undo(record: &mut Record, meant: Option<&str>) -> Result<Output> {
    let Some(last) = record.sessions.pop() else {
        return refuse("Nothing is recorded yet.");
    };
    let there = last.subject.as_deref().unwrap_or("review");
    reach(record, meant, there, "was recorded last")?;
    let name = name(record, there);
    let opened = reopens(record, &last);
    if let (Some(section), true) = (last.section, last.finished) {
        reopen(record, section);
    }
    if let Some(exam) = last.exam {
        take_back(record, exam, &Record::lines(&last.before)?);
    }
    if let (Some(subject), Some(kind)) = (last.subject, last.took) {
        let at = usize::try_from(last.took_at.unwrap_or(0)).unwrap_or(0);
        plan::give_back(record, at, Turn { subject, kind });
    }
    Ok(Output::said(format!(
        "Took back {} of {name} on {}.{opened}",
        duration(last.minutes),
        last.day
    )))
}

/// The labels in `6,7,8`. A comma in brackets belongs to its label: `3(a,b)`.
fn listed(text: &str) -> Vec<String> {
    let mut deep = 0_i32;
    let parts = text.split(|letter| {
        deep += i32::from(letter == '(') - i32::from(letter == ')');
        letter == ',' && deep == 0
    });
    let parts = parts.map(|part| part.trim().to_owned());
    parts.filter(|part| !part.is_empty()).collect()
}

/// Whether this is `1-5`, from one number to a higher one.
fn range(label: &str) -> bool {
    let ends = label.split_once(['-', '–']);
    let ends = ends.and_then(|(from, to)| Some((from.parse().ok()?, to.parse().ok()?)));
    ends.is_some_and(|(from, to): (u32, u32)| from < to)
}

fn exercise(store: &mut Store, mut args: Args) -> Result<Output> {
    let (record, day) = (&mut store.record, store.today);
    let what = args.need("add, mark or remove")?;
    let (subject, label) = (args.need("which subject")?, args.need("which section")?);
    let place = format!("{subject} {label}");
    let section = edit::section(record, &format!("{subject}/{label}"))?;
    let difficulty = match what.as_str() {
        "add" => args.option("difficulty"),
        _ => None,
    };
    let mut labels = args.rest();
    args.finish()?;
    let result = if what == "mark" { labels.pop() } else { None };
    let labels: Vec<String> = labels.iter().flat_map(|label| listed(label)).collect();
    if let Some(range) = labels.iter().find(|label| what == "add" && range(label)) {
        return refuse(format!(
            "{range} could be one exercise or several. Write each of them, or \"Problem {range}\" for one."
        ));
    }
    if labels.is_empty() {
        return refuse("Say which exercises.");
    }
    for label in &labels {
        let mut own = record.exercises.iter_mut();
        let known = own.find(|row| row.section == section && row.label == *label);
        match (what.as_str(), &result, known) {
            ("add", _, known) => {
                let Some(difficulty) = &difficulty else {
                    return refuse(
                        "Say how hard they are with --difficulty routine, medium or hard.",
                    );
                };
                match known {
                    // Setting one again keeps the mark it already has.
                    Some(known) => known.difficulty.clone_from(difficulty),
                    None => record.exercises.push(Exercise {
                        section,
                        label: label.clone(),
                        difficulty: difficulty.clone(),
                        changed_on: day,
                        ..fresh()
                    }),
                }
            }
            ("mark", Some(result), known) => {
                if !["unaided", "hint", "unsolved", "assigned"].contains(&result.as_str()) {
                    return refuse(format!(
                        "Mark it unaided, hint, unsolved or assigned, not {result}."
                    ));
                }
                let Some(known) = known else {
                    return no_exercise(record, section, &place, label);
                };
                known.result.clone_from(result);
                known.changed_on = day;
            }
            ("remove", _, Some(_)) => record
                .exercises
                .retain(|row| row.section != section || row.label != *label),
            ("remove", _, None) => return no_exercise(record, section, &place, label),
            _ => return refuse("Say add, mark or remove."),
        }
    }
    let subjects = plan::subjects(record);
    let now = subjects
        .iter()
        .flat_map(|subject| &subject.sections)
        .find(|found| found.id == section);
    let (standing, secure) = now.map_or((String::new(), false), |now| {
        (now.exercises(), now.secure())
    });
    let mut output = Output::said(format!(
        "{place}: {standing}{}",
        if secure { ", secure." } else { "." }
    ));
    output.json["secure"] = secure.into();
    Ok(output)
}

fn no_exercise<T>(record: &Record, section: i64, place: &str, label: &str) -> Result<T> {
    let own = record.exercises.iter().filter(|row| row.section == section);
    let own: Vec<_> = own.map(|row| &*row.label).collect();
    let all = if own.is_empty() {
        "It has none yet.".into()
    } else {
        format!("It has: {}", own.join(", "))
    };
    refuse(format!("{place} has no exercise {label}. {all}"))
}

/// Records a check by its number, or the one a subject has reached. Each attempt stays with its
/// own day and result. A result of today, or one that passed, is put right instead.
/// Records the result of a check, by its number or by its course. On the day it was taken this
/// puts the result right. A check that was passed on an earlier day is taken once more only with
/// `again`, so that a wrong number takes no result away.
fn check(
    store: &mut Store,
    which: &str,
    passed: bool,
    score: Option<String>,
    again: bool,
) -> Result<Output> {
    let today = store.today;
    let over = |exam: &Exam| {
        let day = exam.taken_on.map(|day| format!(" on {day}"));
        refuse(format!(
            "{} was passed{}. Add --again if it was taken once more, or put it right with `maths set check {} status=failed`.",
            exam.name(),
            day.unwrap_or_default(),
            exam.id
        ))
    };
    let exams = &store.record.exams;
    let taken_today = |exam: &&Exam| exam.status != "upcoming" && exam.taken_on == Some(today);
    let (id, wrong) = if let Ok(id) = which.parse::<i64>() {
        let Some(meant) = exams.iter().find(|exam| exam.id == id) else {
            return refuse(format!("There is no check {id}."));
        };
        let last = exams.iter().rfind(|exam| exam.same(meant));
        let last = last.unwrap_or(meant);
        if last.status == "passed" && !taken_today(&last) && !again {
            return over(last);
        }
        let subjects = plan::subjects(&store.record);
        let own = subjects
            .iter()
            .find(|row| Some(&row.id) == last.subject.as_ref());
        let chapter = last.chapter.as_ref().filter(|_| last.kind == "chapter");
        let left = own
            .zip(chapter)
            .map_or(0, |(own, chapter)| own.left(chapter));
        if left > 0 && last.status == "upcoming" {
            let s = if left == 1 { "" } else { "s" };
            return refuse(format!(
                "Check {id} is of {}, which has {left} section{s} to go. Mark them done first.",
                last.name()
            ));
        }
        (last.id, taken_today(&last) && !again)
    } else {
        let subjects = plan::subjects(&store.record);
        let subject = &subjects[named(&subjects, which)?];
        let chapters = subject.chapters().into_iter().map(|(chapter, _)| chapter);
        let mut waiting: Vec<_> = chapters
            .filter_map(|chapter| Some((subject.check_opens(chapter)?, chapter)))
            .collect();
        let open = waiting.iter().position(|(day, _)| *day <= today);
        let open = open.or_else(|| (!waiting.is_empty()).then_some(0));
        let open = open.map(|at| waiting.swap_remove(at));
        let last = subject.exams.iter().rfind(taken_today);
        let mut finals = subject.exams.iter().filter(|exam| exam.kind == "final");
        let done = finals.rfind(|exam| exam.status == "passed" && !again);
        let step = subject.step(today, 0);
        if let (None, None, Step::Final, Some(done)) = (&open, last, &step, done) {
            return over(done);
        }
        match (open, last, step) {
            (Some((day, _)), Some(last), _) if day > today => (last.id, true),
            (None, Some(last), _) => (last.id, true),
            (None, None, Step::Section(_)) => {
                return refuse(format!(
                    "{} has no chapter waiting for its check.",
                    subject.name
                ));
            }
            (open, _, step) => {
                let step = open.map_or(step, |(_, chapter)| Step::Check(chapter.to_owned()));
                let (_, _, said) = take_check(store, subject, &step, passed, score)?;
                return Ok(Output::said(said));
            }
        }
    };
    let record = &mut store.record;
    let said = if wrong {
        put_right(record, id, passed, score)?
    } else {
        attempt(record, id, passed, score, today)?.2
    };
    Ok(Output::said(said))
}

/// Gives an attempt at a check another result, and keeps what undo of its session goes back to.
fn put_right(record: &mut Record, id: i64, passed: bool, score: Option<String>) -> Result<String> {
    let session = record.sessions.iter().position(|row| row.exam == Some(id));
    let mut before = match session {
        Some(at) => Record::lines(&record.sessions[at].before)?,
        None => Record::default(),
    };
    // What it had finished is open again, unless the new result finishes it too.
    reopen_course(record, &before);
    let was = record.exams.iter().find(|exam| exam.id == id);
    let (day, had) = was.map_or((None, None), |exam| (exam.taken_on, exam.score.clone()));
    let (now, said) = set_result(record, id, passed, score.or(had), day)?;
    if let Some(at) = session {
        (before.subjects, before.courses) = (now.subjects, now.courses);
        record.sessions[at].before = before.text();
    }
    Ok(said)
}

/// Refuses a check of a course that has nothing to check yet.
fn to_check(subject: &Subject) -> Result<()> {
    if subject.sections.is_empty() {
        return refuse(format!(
            "{} has no sections yet. Add them with `maths add section subject={} ...`.",
            subject.name, subject.id
        ));
    }
    Ok(())
}

/// Records the check a subject has reached: its number, what was there before, and what to say.
fn take_check(
    store: &mut Store,
    subject: &Subject,
    step: &Step,
    passed: bool,
    score: Option<String>,
) -> Result<(i64, Record, String)> {
    to_check(subject)?;
    let (kind, chapter, title) = match step {
        Step::Check(chapter) => ("chapter", Some(chapter), format!("Check: {chapter}")),
        _ => ("final", None, "Final assessment".into()),
    };
    let record = &mut store.record;
    let fresh = Exam {
        id: next(record.exams.iter().map(|exam| exam.id)),
        subject: Some(subject.id.clone()),
        chapter: chapter.cloned(),
        title,
        kind: kind.into(),
        ..fresh()
    };
    let mut known = record.exams.iter();
    let known = known.rfind(|exam| exam.same(&fresh) && exam.status != "passed");
    if let Some(id) = known.map(|exam| exam.id) {
        return attempt(record, id, passed, score, store.today);
    }
    let id = fresh.id;
    record.exams.push(fresh);
    let (mut before, said) = set_result(record, id, passed, score, Some(store.today))?;
    before.exams.clear();
    Ok((id, before, said))
}

/// Takes a check that is still to be taken, or one more time beside its earlier attempts.
fn attempt(
    record: &mut Record,
    id: i64,
    passed: bool,
    score: Option<String>,
    day: Day,
) -> Result<(i64, Record, String)> {
    let taken = |exam: &&Exam| exam.id == id && exam.status != "upcoming";
    let Some(earlier) = record.exams.iter().find(taken).cloned() else {
        let (before, said) = set_result(record, id, passed, score, Some(day))?;
        return Ok((id, before, said));
    };
    let id = next(record.exams.iter().map(|exam| exam.id));
    record.exams.push(Exam { id, ..earlier });
    let (mut before, said) = set_result(record, id, passed, score, Some(day))?;
    // Undo takes this attempt away and leaves the earlier one.
    before.exams.clear();
    Ok((id, before, said))
}

/// Stores the result of a check. A passed final assessment finishes its subject and its course.
/// Gives these rows as they were, and what to say.
fn set_result(
    record: &mut Record,
    id: i64,
    passed: bool,
    score: Option<String>,
    day: Option<Day>,
) -> Result<(Record, String)> {
    let mut before = Record::default();
    let Some(exam) = record.exams.iter_mut().find(|exam| exam.id == id) else {
        return refuse(format!("There is no check {id}."));
    };
    if let Some(score) = &score {
        let parts = score.split_once('/');
        let parts = parts.and_then(|(of, all)| Some((of.parse().ok()?, all.parse().ok()?)));
        if !parts.is_some_and(|(of, all): (f64, f64)| (0.0..=all).contains(&of) && all > 0.0) {
            return refuse(format!("{score} is not a score such as 4/5."));
        }
    }
    before.exams.push(exam.clone());
    exam.status = if passed { "passed" } else { "failed" }.into();
    exam.score = score;
    exam.taken_on = day;
    let said = match (passed, exam.kind.as_str()) {
        (true, "final") => {
            let subjects = record.subjects.iter_mut();
            for row in subjects.filter(|row| Some(&row.id) == exam.subject.as_ref()) {
                before.subjects.push(row.clone());
                row.status = "done".into();
            }
            let courses = record.courses.iter_mut();
            for row in courses.filter(|row| row.subject.is_some() && row.subject == exam.subject) {
                before.courses.push(row.clone());
                row.status = "done".into();
            }
            let finished = before.subjects.first();
            finished.map(|subject| format!("{} is finished.", subject.name))
        }
        (true, _) => None,
        (false, "chapter") => Some("It comes back in a few days.".into()),
        (false, _) => Some("It stays open.".into()),
    };
    let result = format!("{}: {}.", exam.name(), exam.result().to_lowercase());
    let said = said.map(|said| format!("{result} {said}"));
    Ok((before, said.unwrap_or(result)))
}

/// Puts the result of a check back to what it was before a session recorded it, and with it what
/// it finished. A check that session wrote down first goes.
fn take_back(record: &mut Record, id: i64, before: &Record) {
    match before.exams.first() {
        Some(was) => {
            for exam in record.exams.iter_mut().filter(|exam| exam.id == id) {
                exam.status.clone_from(&was.status);
                exam.score.clone_from(&was.score);
                exam.taken_on = was.taken_on;
            }
        }
        None => record.exams.retain(|exam| exam.id != id),
    }
    reopen_course(record, before);
}

/// Puts a course back to how it stood before its final assessment finished it.
fn reopen_course(record: &mut Record, before: &Record) {
    for was in &before.subjects {
        for row in record.subjects.iter_mut().filter(|row| row.id == was.id) {
            row.status.clone_from(&was.status);
        }
    }
    for was in &before.courses {
        for row in record.courses.iter_mut().filter(|row| row.id == was.id) {
            row.status.clone_from(&was.status);
        }
    }
}

// ---- The file itself ---------------------------------------------------------

fn bring_in(disk: &dyn Disk, mut args: Args) -> Result<Output> {
    let old = args.need("where the old maths.db is")?;
    let replace = args.flag("replace");
    args.finish()?;
    if store::exists(disk) && !replace {
        return refuse(
            "There is study data here already. Add --replace to put the old data in its place; a copy is kept.",
        );
    }
    let (mut record, report) = import::import(Path::new(&old))?;
    // The old app has none of these, so what was chosen here stays.
    if let Ok(current) = Store::open(disk) {
        for key in SETTINGS {
            record.set(key, current.record.setting(key));
        }
    }
    let kept = store::replace(disk, &mut record)?;
    let mut text = String::from("Brought in:\n");
    for (name, count) in &report {
        _ = writeln!(text, "  {count:>4} {name}");
    }
    if let Some(kept) = &kept {
        _ = writeln!(text, "The data that was here is kept at {}", kept.display());
    }
    let rows = report.iter();
    let rows: serde_json::Map<String, Value> = rows
        .map(|(name, count)| ((*name).into(), (*count).into()))
        .collect();
    let json = json!({ "ok": true, "rows": rows, "kept": kept });
    let mut output = Output::new(text, Some(json));
    output.changed = true;
    Ok(output)
}

fn restore(disk: &dyn Disk, mut args: Args) -> Result<Output> {
    let Some(day) = args.take() else {
        args.finish()?;
        let copies = store::list_backups(disk)?;
        let copies: Vec<String> = copies.iter().map(|copy| store::name(copy)).collect();
        let text = if copies.is_empty() {
            "No copies yet. One is kept each day before the first change.\n".into()
        } else {
            format!(
                "Copies, each from before that day's first change:\n  {}\n",
                copies.join("\n  ")
            )
        };
        return Ok(Output::new(text, Some(json!({ "copies": copies }))));
    };
    args.finish()?;
    let kept = store::restore(disk, &day)?;
    let kept = kept.map_or_else(String::new, |kept| {
        format!(" What it replaced is at {}", kept.display())
    });
    let mut output = Output::said(format!("Put back the copy from {day}.{kept}"));
    output.changed = true;
    Ok(output)
}
