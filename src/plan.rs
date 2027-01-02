//! What to do next. The agreed order of courses is a queue: its first turn waits until it is
//! taken, however many days pass, and taking a later one first leaves the rest in order.

use std::collections::HashMap;

use crate::{
    ahead::BLOCK,
    day::Day,
    record::{Exam, Record, Session, Turn, Video},
    store::{Result, refuse},
};

/// Days between a chapter's last section and its check, so the check measures what stuck.
const CHECK_GAP: i64 = 3;
/// A section is secure once this share of its exercises was solved unaided.
const SECURE_PERCENT: i64 = 70;
/// The longest anyone sits. A clock that has run for longer was forgotten.
pub const LONGEST: i64 = 180;
/// How many minutes ago a session that goes on may have begun: a day.
pub const AGO: i64 = 24 * 60;

#[derive(Debug, Clone, Default)]
pub struct Subject {
    pub id: String,
    pub name: String,
    pub book: String,
    pub file: Option<String>,
    pub thread: Option<String>,
    /// Where the picture of its book is to be had.
    pub cover: Option<String>,
    pub status: String,
    /// Whether the order has a turn for it, in this round or the next ones.
    pub turns: bool,
    pub sections: Vec<Section>,
    pub exams: Vec<Exam>,
    /// What is still to be watched before the section it stands at.
    pub video: Option<Video>,
    /// Name and level from 0 to 5, the weakest first.
    pub skills: Vec<(String, i64)>,
    pub minutes: i64,
    pub sessions: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Section {
    pub id: i64,
    pub label: String,
    pub title: String,
    pub chapter: String,
    /// As it is printed in the book.
    pub page: Option<i64>,
    /// The same in the file, which counts from the cover.
    pub in_file: Option<i64>,
    pub done: bool,
    pub done_on: Option<Day>,
    /// Exercises set, marked, solved unaided, and solved with a hint.
    pub set: i64,
    pub marked: i64,
    pub unaided: i64,
    pub hints: i64,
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

impl Section {
    pub fn secure(&self) -> bool {
        self.set > 0 && self.unaided * 100 >= self.set * SECURE_PERCENT
    }

    /// The exercises that were tried and not solved, not even with a hint.
    pub fn unsolved(&self) -> i64 {
        self.marked - self.unaided - self.hints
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
    /// Why a course has no turns now; nothing while it has some.
    pub fn rests(&self) -> Option<&'static str> {
        match self.status.as_str() {
            "active" if self.turns => None,
            "done" => Some("Done"),
            _ if self.sessions == 0 && self.done() == 0 => Some("Not started"),
            _ => Some("Put aside"),
        }
    }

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

    /// The last attempt at a chapter's check, which is the one that counts.
    fn taken(&self, chapter: &str) -> Option<&Exam> {
        let own = |exam: &&Exam| exam.kind == "chapter" && exam.chapter.as_deref() == Some(chapter);
        let mut taken = self.exams.iter().filter(own);
        taken.rfind(|exam| exam.status != "upcoming")
    }

    fn passed(&self, chapter: &str) -> bool {
        self.taken(chapter)
            .is_some_and(|exam| exam.status == "passed")
    }

    /// How many sections of a chapter are still to be done before its check.
    pub fn left(&self, chapter: &str) -> usize {
        let own = self.sections.iter().filter(|row| row.chapter == chapter);
        own.filter(|row| !row.done).count()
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
        if self.passed(chapter) {
            return None;
        }
        let studied = sections.iter().filter_map(|section| section.done_on);
        let taken = self.taken(chapter).and_then(|exam| exam.taken_on);
        let last = studied.chain(taken).max().unwrap_or(Day(0));
        Some(Day(last.0 + CHECK_GAP))
    }

    /// What this subject asks for on `today`, `ahead` turns from now if each turn finishes its section.
    pub fn step(&self, today: Day, ahead: usize) -> Step {
        let chapters = self.chapters().into_iter().map(|(chapter, _)| chapter);
        let left = chapters.filter(|chapter| !chapter.is_empty() && !self.passed(chapter));
        let ready = |chapter: &&str| self.check_opens(chapter).is_some_and(|day| day <= today);
        // With nothing left to read, a check still waiting for its day is better taken early than
        // skipped.
        let (ready, waiting): (Vec<_>, Vec<_>) = left.partition(ready);
        let check = |chapter: &str| Step::Check(chapter.to_owned());
        let sections = (0..self.sections.len()).filter(|&index| !self.sections[index].done);
        let steps = ready.into_iter().map(check);
        let steps = steps.chain(sections.map(Step::Section));
        let mut steps = steps.chain(waiting.into_iter().map(check));
        steps.nth(ahead).unwrap_or(Step::Final)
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

/// What to watch before a section: its own, or the next one of its course that has none.
pub fn video<'r>(record: &'r Record, subject: &str, section: i64) -> Option<&'r Video> {
    let mut own = record.videos.iter();
    let own = own.by_ref().filter(|video| video.section == Some(section));
    let own: Vec<_> = own.collect();
    let fresh = |video: &&Video| video.status == "todo";
    let first = own.first().copied();
    own.into_iter().find(fresh).or(first).or_else(|| {
        let mut open = record.videos.iter().filter(fresh);
        open.find(|video| video.subject == subject && video.section.is_none())
    })
}

/// The video that was watched for the sitting a course is at. One goes with each sitting, so the
/// next sitting has had its own once more were watched on a day than sittings recorded.
pub fn watched<'r>(record: &'r Record, subject: &str, day: Day) -> Option<&'r Video> {
    seen(record, subject, day)
        .skip(sat(record, subject, day))
        .last()
}

/// The video of a course's last sitting on a day, if nobody said that it was watched.
pub fn unwatched<'r>(record: &'r Record, last: &Session) -> Option<&'r Video> {
    let (subject, section) = (last.subject.as_deref()?, last.section?);
    let seen = seen(record, subject, last.day).count();
    let missing = last.kind == "study" && seen < sat(record, subject, last.day);
    let video = video(record, subject, section).filter(|_| missing);
    video.filter(|video| video.status == "todo")
}

/// The videos of a course that were watched on a day.
fn seen<'r>(record: &'r Record, subject: &str, day: Day) -> impl Iterator<Item = &'r Video> {
    let own = move |video: &&Video| {
        video.subject == subject && video.status == "done" && video.done_on == Some(day)
    };
    record.videos.iter().filter(own)
}

/// How often a course was studied on a day without the tutor, who has no video to go with.
fn sat(record: &Record, subject: &str, day: Day) -> usize {
    let own = |row: &&Session| {
        let study = row.kind == "study" && row.section.is_some();
        study && row.day == day && row.subject.as_deref() == Some(subject)
    };
    record.sessions.iter().filter(own).count()
}

/// The subjects of the plan in their order, each with its sections and checks.
pub fn subjects(record: &Record) -> Vec<Subject> {
    let mut tallies: HashMap<i64, [i64; 4]> = HashMap::new();
    for exercise in &record.exercises {
        let [set, marked, unaided, hints] = tallies.entry(exercise.section).or_default();
        *set += 1;
        *marked += i64::from(exercise.result != "assigned");
        *unaided += i64::from(exercise.result == "unaided");
        *hints += i64::from(exercise.result == "hint");
    }
    record
        .subjects
        .iter()
        .map(|subject| {
            let id = &subject.id;
            let sections = record.sections.iter().filter(|row| row.subject == *id);
            let now = sections.clone().find(|row| row.status != "done");
            let video = now.and_then(|now| video(record, id, now.id));
            let exams = record.exams.iter();
            let sessions = record.sessions.iter();
            let sessions = sessions.filter(|row| row.subject.as_ref() == Some(id));
            let mut turns = record.order.iter().chain(&record.queue);
            Subject {
                id: id.clone(),
                name: subject.name.clone(),
                book: subject.book.clone(),
                file: subject.file.clone(),
                thread: subject.thread.clone(),
                cover: subject.cover.clone(),
                status: subject.status.clone(),
                turns: turns.any(|turn| turn.subject == *id),
                sections: sections
                    .map(|row| {
                        let [set, marked, unaided, hints] =
                            tallies.get(&row.id).copied().unwrap_or_default();
                        Section {
                            id: row.id,
                            label: row.label.clone(),
                            title: row.title.clone(),
                            chapter: row.chapter.clone(),
                            page: (row.page)
                                .map(|page| page - subject.front.unwrap_or(0))
                                .filter(|page| *page > 0),
                            in_file: row.page,
                            done: row.status == "done",
                            done_on: row.done_on,
                            set,
                            marked,
                            unaided,
                            hints,
                            needs: row.needs.clone(),
                        }
                    })
                    .collect(),
                exams: exams
                    .filter(|row| row.subject.as_ref() == Some(id))
                    .cloned()
                    .collect(),
                video: video.filter(|video| video.status == "todo").cloned(),
                skills: (record.skills.iter())
                    .filter(|row| row.subject == *id)
                    .map(|row| (row.name.clone(), row.level))
                    .collect(),
                minutes: sessions.clone().map(|row| row.minutes).sum(),
                sessions: sessions.count(),
            }
        })
        .collect()
}

// ---- The queue ---------------------------------------------------------------

/// The turns of the subjects that are being studied.
fn active(record: &Record, turns: &[Turn]) -> Vec<Turn> {
    let studied = |turn: &&Turn| {
        let mut subjects = record.subjects.iter();
        subjects.any(|subject| subject.id == turn.subject && subject.status == "active")
    };
    turns.iter().filter(studied).cloned().collect()
}

/// The agreed order, one round of it.
pub fn rotation(record: &Record) -> Vec<Turn> {
    active(record, &record.order)
}

/// The turns to come: the one a `running` session will use up, what is left of this round, then
/// the following rounds without end.
pub fn upcoming(record: &Record, running: Option<&str>) -> impl Iterator<Item = Turn> + use<> {
    let round = rotation(record);
    let next = match running {
        Some(subject) => {
            let (mut left, turn) = without(record, subject);
            left.insert(0, turn.map_or_else(|| extra(subject), |(_, turn)| turn));
            left
        }
        None => active(record, &record.queue),
    };
    next.into_iter().chain(round.into_iter().cycle())
}

/// This round's turns, or the whole next round once it is used up.
fn round(record: &Record) -> Vec<Turn> {
    let left = active(record, &record.queue);
    if left.is_empty() {
        rotation(record)
    } else {
        left
    }
}

/// This round's turns without the subject's nearest one, and that one with its place.
fn without(record: &Record, subject: &str) -> (Vec<Turn>, Option<(usize, Turn)>) {
    let mut left = round(record);
    let at = left.iter().position(|turn| turn.subject == subject);
    let turn = at.map(|at| (at, left.remove(at)));
    (left, turn)
}

/// A turn that is not in the order.
fn extra(subject: &str) -> Turn {
    Turn {
        subject: subject.into(),
        kind: "study".into(),
    }
}

/// Uses up the subject's nearest turn. A subject with none left this round studies extra,
/// and the order stays as it was.
pub fn take(record: &mut Record, subject: &str) -> Option<(usize, Turn)> {
    let (left, turn) = without(record, subject);
    if turn.is_some() {
        record.queue = left;
        record.set("moved", None);
    }
    turn
}

/// Puts a turn back where `take` found it, for undo.
pub fn give_back(record: &mut Record, at: usize, turn: Turn) {
    let mut left = active(record, &record.queue);
    left.insert(at.min(left.len()), turn);
    record.queue = left;
    record.set("moved", None);
}

/// Moves the subject's nearest turn to the front, or adds one there when this round has none left.
/// How it was is kept for `not_first`.
pub fn first(record: &mut Record, subject: &str) {
    let before = written(&record.queue);
    let (mut left, turn) = without(record, subject);
    let already = turn.as_ref().is_some_and(|(at, _)| *at == 0);
    let (at, turn) = turn.unwrap_or_else(|| (left.len(), extra(subject)));
    let mut passed = at as i64;
    left.insert(0, turn);
    record.queue = left;
    // The turns that undo puts back go to the same neighbours as before.
    let mut followed = Vec::new();
    for session in record.sessions.iter_mut().rev() {
        if let Some(at) = session.took_at.as_mut().filter(|at| **at <= passed) {
            *at += 1;
            passed += 1;
            followed.push(session.id.to_string());
        }
    }
    // One that was first already keeps the way back that it has.
    if !already || !followed.is_empty() {
        let (after, followed) = (written(&record.queue), followed.join("/"));
        let moved = format!("{after} {before} {followed}");
        record.set("moved", (!already).then_some(&*moved));
    }
}

/// Turns as one word. No name has a `/` or a `:` in it.
fn written(turns: &[Turn]) -> String {
    let each = turns
        .iter()
        .map(|turn| format!("{}:{}", turn.subject, turn.kind));
    each.collect::<Vec<_>>().join("/")
}

/// The subject that was put first, the turns as they were before and the sessions whose places
/// moved with them. Once a turn was used or given back, or another order agreed, there is no way
/// back.
fn moved(record: &Record) -> Option<(&str, &str, &str)> {
    let mut kept = record.setting("moved")?.splitn(3, ' ');
    let after = (kept.next()).filter(|after| *after == written(&record.queue))?;
    let subject = after.split(':').next()?;
    Some((subject, kept.next()?, kept.next()?))
}

/// The subject that was put first and can still go back to its place.
pub fn put_first(record: &Record) -> Option<&str> {
    Some(moved(record)?.0)
}

/// Takes back what `first` did.
pub fn not_first(record: &mut Record) -> Option<()> {
    let (_, before, followed) = moved(record)?;
    let turns = before.split('/').filter_map(|turn| turn.split_once(':'));
    let turns = turns.map(|(subject, kind)| Turn {
        subject: subject.into(),
        kind: kind.into(),
    });
    let queue = turns.collect();
    let followed: Vec<i64> = followed.split('/').flat_map(str::parse).collect();
    for session in &mut record.sessions {
        if followed.contains(&session.id) {
            session.took_at = session.took_at.map(|at| at - 1);
        }
    }
    record.queue = queue;
    record.set("moved", None);
    Some(())
}

/// Agrees a new order and starts its first round.
pub fn agree(record: &mut Record, order: Vec<Turn>) -> Result<()> {
    if order.is_empty() {
        return refuse("The order needs at least one subject.");
    }
    record.queue.clone_from(&order);
    record.order = order;
    record.set("moved", None);
    // Undo must not bring turns of the last order into this one.
    for session in &mut record.sessions {
        (session.took, session.took_at) = (None, None);
    }
    Ok(())
}

// ---- The day -----------------------------------------------------------------

/// Blocks planned on each weekday, Monday first.
pub fn pace(record: &Record) -> [i64; 7] {
    let text = record.setting("pace").unwrap_or("3333000");
    let mut pace = [0; 7];
    for (slot, digit) in pace.iter_mut().zip(text.chars()) {
        *slot = i64::from(digit.to_digit(10).unwrap_or(0));
    }
    pace
}

/// Blocks to do on a day. While easing in, the first week has at most one, the next two, and so on.
pub fn target(record: &Record, day: Day) -> i64 {
    let planned = pace(record)[day.weekday()];
    match record.setting("ease").and_then(Day::parse) {
        Some(start) if day >= start => planned.min((day.0 - start.0) / 7 + 1),
        Some(_) => planned.min(1),
        None => planned,
    }
}

/// A session under way, and the step it was started for.
#[derive(Debug, Clone)]
pub struct Clock {
    pub subject: String,
    pub since: i64,
    pub step: Step,
}

/// The session under way, stored as `<since> <subject> <step>`.
pub fn clock(record: &Record, subjects: &[Subject]) -> Option<Clock> {
    let mut parts = record.setting("clock")?.splitn(3, ' ');
    let (since, id, step) = (parts.next()?, parts.next()?, parts.next()?);
    let subject = subjects.iter().find(|subject| subject.id == id)?;
    let step = match step.split_at_checked(1) {
        Some(("s", section)) => {
            let mut sections = subject.sections.iter();
            Step::Section(sections.position(|row| row.id.to_string() == section)?)
        }
        Some(("c", chapter)) => Step::Check(chapter.to_owned()),
        _ => Step::Final,
    };
    Some(Clock {
        subject: id.to_owned(),
        since: since.parse().ok()?,
        step,
    })
}

pub fn start_clock(record: &mut Record, now: i64, subject: &Subject, step: &Step) {
    let step = match step {
        Step::Section(index) => format!("s{}", subject.sections[*index].id),
        Step::Check(chapter) => format!("c{chapter}"),
        Step::Final => "f".into(),
    };
    record.set("clock", Some(&format!("{now} {} {step}", subject.id)));
}

impl Clock {
    pub fn minutes(&self, now: i64) -> i64 {
        ((now - self.since) / 60).max(0)
    }

    /// What a session counts for when nobody says it better. One shorter than a minute still
    /// happened, and a clock that was forgotten says no more than that one block was done.
    pub fn counts(&self, now: i64) -> i64 {
        match self.minutes(now) {
            minutes if minutes > LONGEST => BLOCK,
            minutes => minutes.max(1),
        }
    }

    /// The same for a session that was discarded, if it is worth going on with.
    pub fn lost(&self, now: i64) -> Option<i64> {
        Some(self.minutes(now)).filter(|minutes| (1..=AGO).contains(minutes))
    }
}
