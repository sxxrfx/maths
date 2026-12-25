//! What to do next. The agreed order of courses is a queue: its first turn waits until it is
//! taken, however many days pass, and taking a later one first leaves the rest in order.

use std::collections::HashMap;

use rusqlite::params;

use crate::{
    day::Day,
    store::{Result, Store, refuse},
};

/// Days between a chapter's last section and its check, so the check measures what stuck.
const CHECK_GAP: i64 = 3;
/// A section is secure once this share of its exercises was solved unaided.
const SECURE_PERCENT: i64 = 70;
/// The longest one sitting counts for, in case a session was left running.
pub const LONGEST: i64 = 180;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub subject: String,
    /// `study` or `tutor`.
    pub kind: String,
}

#[derive(Debug, Clone, Default)]
pub struct Subject {
    pub id: String,
    pub name: String,
    pub book: String,
    pub file: Option<String>,
    pub thread: Option<String>,
    pub status: String,
    pub sections: Vec<Section>,
    pub exams: Vec<Exam>,
    pub video: Option<Video>,
    /// Name and level from 0 to 5, the weakest first.
    pub skills: Vec<(String, i64)>,
    pub minutes: i64,
    pub sessions: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Section {
    pub id: i64,
    pub label: String,
    pub title: String,
    pub chapter: String,
    pub page: Option<i64>,
    pub done: bool,
    pub done_on: Option<Day>,
    /// Exercises set, marked, and solved unaided.
    pub set: i64,
    pub marked: i64,
    pub unaided: i64,
    /// Labels of the sections it builds on, as they are stored.
    pub needs: String,
}

/// A section, by the index of its subject and its own index there.
pub type Place = (usize, usize);

/// The section with this label.
pub fn place(subjects: &[Subject], id: &str, label: &str) -> Option<Place> {
    let at = subjects.iter().position(|subject| subject.id == id)?;
    let mut sections = subjects[at].sections.iter();
    Some((at, sections.position(|section| section.label == label)?))
}

/// `la/1B` for each place.
pub fn keys(subjects: &[Subject], places: &[Place]) -> Vec<String> {
    let key = |&(subject, section): &Place| {
        let subject = &subjects[subject];
        format!("{}/{}", subject.id, subject.sections[section].label)
    };
    places.iter().map(key).collect()
}

/// The sections this one builds on.
pub fn needs(subjects: &[Subject], (subject, section): Place) -> Vec<Place> {
    let own = &subjects[subject];
    let words = own.sections[section].needs.split_whitespace();
    words
        .filter_map(|word| {
            let (id, label) = word.split_once('/').unwrap_or((&own.id, word));
            place(subjects, id, label)
        })
        .collect()
}

/// The sections that build on this one, its own subject's first.
pub fn opens(subjects: &[Subject], place: Place) -> Vec<Place> {
    let mut opens: Vec<Place> = subjects
        .iter()
        .enumerate()
        .flat_map(|(at, subject)| (0..subject.sections.len()).map(move |index| (at, index)))
        .filter(|&other| needs(subjects, other).contains(&place))
        .collect();
    opens.sort_by_key(|&(at, _)| at != place.0);
    opens
}

#[derive(Debug, Clone)]
pub struct Exercise {
    pub section: i64,
    pub label: String,
    pub difficulty: String,
    pub result: String,
}

/// A subject's exercises, in the order of their numbers.
pub fn exercises(store: &Store, subject: &str) -> Result<Vec<Exercise>> {
    store.all(
        "SELECT section, label, difficulty, result FROM exercise
         WHERE section IN (SELECT id FROM section WHERE subject = ?1) ORDER BY section, CAST(label AS INTEGER), label",
        [subject],
        |row| Ok(Exercise { section: row.get(0)?, label: row.get(1)?, difficulty: row.get(2)?, result: row.get(3)? }),
    )
}

impl Section {
    pub fn secure(&self) -> bool {
        self.set > 0 && self.unaided * 100 >= self.set * SECURE_PERCENT
    }

    /// `6 of 9 unaided`, or that a finished section has nothing behind it.
    pub fn exercises(&self) -> String {
        match (self.set, self.done) {
            (0, true) => "no exercises".into(),
            (0, false) => String::new(),
            (set, _) => format!("{} of {set} unaided", self.unaided),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Exam {
    pub id: i64,
    pub chapter: Option<String>,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub score: Option<String>,
    pub taken_on: Option<Day>,
}

#[derive(Debug, Clone)]
pub struct Video {
    pub id: i64,
    pub title: String,
    pub url: String,
}

/// What one turn asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Index into the subject's sections.
    Section(usize),
    /// The check on a finished chapter.
    Check(String),
    /// Every section and check is done; the tutor's last assessment is left.
    Final,
}

impl Subject {
    pub fn done(&self) -> usize {
        self.sections.iter().filter(|section| section.done).count()
    }

    /// Where the subject stands: its first section still open.
    pub fn now(&self) -> Option<usize> {
        self.sections.iter().position(|section| !section.done)
    }

    /// Chapters in book order, each with its sections.
    pub fn chapters(&self) -> Vec<(&str, Vec<&Section>)> {
        let mut chapters: Vec<(&str, Vec<&Section>)> = Vec::new();
        for section in &self.sections {
            match chapters
                .iter_mut()
                .find(|(title, _)| *title == section.chapter)
            {
                Some((_, sections)) => sections.push(section),
                None => chapters.push((&section.chapter, vec![section])),
            }
        }
        chapters
    }

    /// The day a finished chapter's check opens; `None` while a section is open or it was passed.
    pub fn check_opens(&self, chapter: &str) -> Option<Day> {
        let sections: Vec<_> = self
            .sections
            .iter()
            .filter(|section| section.chapter == chapter)
            .collect();
        if chapter.is_empty() || sections.is_empty() || sections.iter().any(|section| !section.done)
        {
            return None;
        }
        let taken = self
            .exams
            .iter()
            .filter(|exam| exam.kind == "chapter" && exam.chapter.as_deref() == Some(chapter));
        let mut last = sections
            .iter()
            .filter_map(|section| section.done_on)
            .max()
            .unwrap_or(Day(0));
        for exam in taken {
            if exam.status == "passed" {
                return None;
            }
            last = last.max(exam.taken_on.unwrap_or(last));
        }
        Some(Day(last.0 + CHECK_GAP))
    }

    /// What this subject asks for on `today`, `ahead` turns from now if each turn finishes its section.
    pub fn step(&self, today: Day, ahead: usize) -> Step {
        let mut steps = Vec::new();
        for (chapter, _) in self.chapters() {
            if self
                .check_opens(chapter)
                .is_some_and(|opens| opens <= today)
            {
                steps.push(Step::Check(chapter.to_owned()));
            }
        }
        steps.extend(
            (0..self.sections.len())
                .filter(|&index| !self.sections[index].done)
                .map(Step::Section),
        );
        if let Some(step) = steps.into_iter().nth(ahead) {
            return step;
        }
        // Nothing left to read: a check still waiting for its day is better taken early than skipped.
        match self
            .chapters()
            .iter()
            .find(|(chapter, _)| self.check_opens(chapter).is_some())
        {
            Some((chapter, _)) => Step::Check((*chapter).to_owned()),
            None => Step::Final,
        }
    }

    /// The last page of a section: the one before the next section starts.
    pub fn last_page(&self, index: usize) -> Option<i64> {
        let first = self.sections.get(index)?.page?;
        let next = self.sections.get(index + 1)?.page?;
        (next > first + 1).then_some(next - 1)
    }

    /// `Axler, pages 16 to 25`
    pub fn pages(&self, index: usize) -> String {
        let author = self.author();
        let start = if author.is_empty() {
            "Page".into()
        } else {
            format!("{author}, page")
        };
        match (self.sections[index].page, self.last_page(index)) {
            (Some(first), Some(last)) => format!("{start}s {first} to {last}"),
            (Some(first), None) => format!("{start} {first}"),
            (None, _) => author.into(),
        }
    }

    /// `Axler`, from `Axler, Linear Algebra Done Right (4th ed.)`.
    pub fn author(&self) -> &str {
        self.book.split(',').next().unwrap_or(&self.book)
    }
}

/// The subjects of the plan in their order, each with its sections and checks.
pub fn subjects(store: &Store) -> Result<Vec<Subject>> {
    let mut subjects = store.all(
        "SELECT id, name, book, file, thread, status,
                (SELECT COALESCE(SUM(minutes), 0) FROM session WHERE subject = subject.id),
                (SELECT COUNT(*) FROM session WHERE subject = subject.id)
         FROM subject ORDER BY position, id",
        [],
        |row| {
            Ok(Subject {
                id: row.get(0)?,
                name: row.get(1)?,
                book: row.get(2)?,
                file: row.get(3)?,
                thread: row.get(4)?,
                status: row.get(5)?,
                minutes: row.get(6)?,
                sessions: row.get(7)?,
                ..Subject::default()
            })
        },
    )?;
    let day = |text: Option<String>| text.as_deref().and_then(Day::parse);
    let index: HashMap<String, usize> = subjects
        .iter()
        .enumerate()
        .map(|(at, s)| (s.id.clone(), at))
        .collect();

    let sections = store.all(
        "SELECT s.subject, s.id, s.label, s.title, s.chapter, s.page, s.status = 'done', s.done_on,
                COUNT(e.label), COALESCE(SUM(e.result <> 'assigned'), 0), COALESCE(SUM(e.result = 'unaided'), 0), s.needs
         FROM section s LEFT JOIN exercise e ON e.section = s.id
         GROUP BY s.id ORDER BY s.position, s.id",
        [],
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                Section {
                    id: row.get(1)?,
                    label: row.get(2)?,
                    title: row.get(3)?,
                    chapter: row.get(4)?,
                    page: row.get(5)?,
                    done: row.get(6)?,
                    done_on: day(row.get(7)?),
                    set: row.get(8)?,
                    marked: row.get(9)?,
                    unaided: row.get(10)?,
                    needs: row.get(11)?,
                },
            ))
        },
    )?;
    for (subject, section) in sections {
        subjects[index[&subject]].sections.push(section);
    }
    for (subject, exam) in exams(store)? {
        if let Some(subject) = subject {
            subjects[index[&subject]].exams.push(exam);
        }
    }
    let videos = store.all(
        "SELECT subject, id, title, url FROM video WHERE status = 'todo' ORDER BY position, id",
        [],
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                Video {
                    id: row.get(1)?,
                    title: row.get(2)?,
                    url: row.get(3)?,
                },
            ))
        },
    )?;
    for (subject, video) in videos {
        subjects[index[&subject]].video.get_or_insert(video);
    }
    let skills = store.all(
        "SELECT subject, name, level FROM skill ORDER BY level, name",
        [],
        |row| Ok((row.get::<_, String>(0)?, (row.get(1)?, row.get(2)?))),
    )?;
    for (subject, skill) in skills {
        subjects[index[&subject]].skills.push(skill);
    }
    Ok(subjects)
}

/// Every check, with its subject; the placement check has none.
pub fn exams(store: &Store) -> Result<Vec<(Option<String>, Exam)>> {
    store.all(
        "SELECT subject, id, chapter, title, kind, status, score, taken_on FROM exam ORDER BY id",
        [],
        |row| {
            Ok((
                row.get(0)?,
                Exam {
                    id: row.get(1)?,
                    chapter: row.get(2)?,
                    title: row.get(3)?,
                    kind: row.get(4)?,
                    status: row.get(5)?,
                    score: row.get(6)?,
                    taken_on: row
                        .get::<_, Option<String>>(7)?
                        .as_deref()
                        .and_then(Day::parse),
                },
            ))
        },
    )
}

// ---- The queue ---------------------------------------------------------------

fn turns(store: &Store, table: &str) -> Result<Vec<Turn>> {
    store.all(
        &format!(
            "SELECT t.subject, t.kind FROM {table} t JOIN subject s ON s.id = t.subject
             WHERE s.status = 'active' ORDER BY t.position"
        ),
        [],
        |row| {
            Ok(Turn {
                subject: row.get(0)?,
                kind: row.get(1)?,
            })
        },
    )
}

/// The agreed order, one round of it.
pub fn rotation(store: &Store) -> Result<Vec<Turn>> {
    turns(store, "rotation")
}

/// The next `count` turns: what is left of this round, then the following rounds.
pub fn upcoming(store: &Store, count: usize) -> Result<Vec<Turn>> {
    let round = rotation(store)?;
    let mut next = turns(store, "queue")?;
    while next.len() < count && !round.is_empty() {
        next.extend_from_slice(&round);
    }
    next.truncate(count);
    Ok(next)
}

fn write_queue(store: &Store, turns: &[Turn]) -> Result<()> {
    store.run("DELETE FROM queue", [])?;
    for turn in turns {
        store.run(
            "INSERT INTO queue (subject, kind) VALUES (?1, ?2)",
            params![turn.subject, turn.kind],
        )?;
    }
    Ok(())
}

/// This round's turns, or the whole next round once it is used up.
fn round(store: &Store) -> Result<Vec<Turn>> {
    let left = turns(store, "queue")?;
    if left.is_empty() {
        rotation(store)
    } else {
        Ok(left)
    }
}

/// Uses up the subject's nearest turn. A subject with none left this round studies extra,
/// and the order stays as it was.
pub fn take(store: &Store, subject: &str) -> Result<Option<(usize, Turn)>> {
    let mut left = round(store)?;
    let Some(at) = left.iter().position(|turn| turn.subject == subject) else {
        return Ok(None);
    };
    let turn = left.remove(at);
    write_queue(store, &left)?;
    Ok(Some((at, turn)))
}

/// Puts a turn back where `take` found it, for undo.
pub fn give_back(store: &Store, at: usize, turn: Turn) -> Result<()> {
    let mut left = turns(store, "queue")?;
    left.insert(at.min(left.len()), turn);
    write_queue(store, &left)
}

/// Moves the subject's nearest turn to the front, or adds one there when this round has none left.
pub fn first(store: &Store, subject: &str) -> Result<()> {
    let mut left = round(store)?;
    let at = left.iter().position(|turn| turn.subject == subject);
    let turn = at.map_or_else(
        || Turn {
            subject: subject.into(),
            kind: "study".into(),
        },
        |at| left.remove(at),
    );
    left.insert(0, turn);
    write_queue(store, &left)
}

/// Agrees a new order and starts its first round.
pub fn agree(store: &Store, order: &[Turn]) -> Result<()> {
    if order.is_empty() {
        return refuse("The order needs at least one subject.");
    }
    store.run("DELETE FROM rotation", [])?;
    for turn in order {
        store.run(
            "INSERT INTO rotation (subject, kind) VALUES (?1, ?2)",
            params![turn.subject, turn.kind],
        )?;
    }
    write_queue(store, order)
}

// ---- The day -----------------------------------------------------------------

/// Blocks planned on each weekday, Monday first.
pub fn pace(store: &Store) -> Result<[i64; 7]> {
    let text = store.setting("pace")?.unwrap_or_else(|| "3333000".into());
    let mut pace = [0; 7];
    for (slot, digit) in pace.iter_mut().zip(text.chars()) {
        *slot = i64::from(digit.to_digit(10).unwrap_or(0));
    }
    Ok(pace)
}

/// Blocks to do on a day. While easing in, the first week has at most one, the next two, and so on.
pub fn target(store: &Store, day: Day) -> Result<i64> {
    let planned = pace(store)?[day.weekday()];
    let start = store.setting("ease")?.as_deref().and_then(Day::parse);
    Ok(match start {
        Some(start) if day >= start => planned.min((day.0 - start.0) / 7 + 1),
        Some(_) => planned.min(1),
        None => planned,
    })
}

/// A session under way, and the step it was started for.
#[derive(Debug, Clone)]
pub struct Clock {
    pub subject: String,
    pub since: i64,
    pub step: Step,
}

/// The session under way, stored as `<since> <subject> <step>`.
pub fn clock(store: &Store, subjects: &[Subject]) -> Result<Option<Clock>> {
    let Some(text) = store.setting("clock")? else {
        return Ok(None);
    };
    let mut parts = text.splitn(3, ' ');
    let (Some(since), Some(id), Some(step)) = (parts.next(), parts.next(), parts.next()) else {
        return Ok(None);
    };
    let Some(subject) = subjects.iter().find(|subject| subject.id == id) else {
        return Ok(None);
    };
    let step = match step.split_at_checked(1) {
        Some(("s", section)) => match subject
            .sections
            .iter()
            .position(|s| s.id.to_string() == section)
        {
            Some(index) => Step::Section(index),
            None => return Ok(None),
        },
        Some(("c", chapter)) => Step::Check(chapter.to_owned()),
        _ => Step::Final,
    };
    Ok(Some(Clock {
        subject: id.to_owned(),
        since: since.parse().unwrap_or(store.now),
        step,
    }))
}

pub fn start_clock(store: &Store, subject: &Subject, step: &Step) -> Result<()> {
    let step = match step {
        Step::Section(index) => format!("s{}", subject.sections[*index].id),
        Step::Check(chapter) => format!("c{chapter}"),
        Step::Final => "f".into(),
    };
    store.set(
        "clock",
        Some(&format!("{} {} {step}", store.now, subject.id)),
    )
}

impl Clock {
    pub fn minutes(&self, now: i64) -> i64 {
        ((now - self.since) / 60).max(0)
    }
}
