//! Today at a glance: the one thing to do, what comes after, and how far each subject is.

use std::fmt::Write as _;

use serde_json::{Value, json};

use crate::{
    ahead,
    day::{Day, duration},
    plan::{self, Clock, Place, Step, Subject},
    record::Exam,
    store::Store,
};

/// How many turns are shown after the next one.
const THEN: usize = 3;

pub struct Today {
    pub date: Day,
    /// Blocks to do today; none on a free day.
    pub target: i64,
    pub done: i64,
    pub minutes: i64,
    pub subjects: Vec<Subject>,
    pub next: Option<Lead>,
    pub then: Vec<Lead>,
    pub clock: Option<Clock>,
    /// The last session, which undo would take back.
    pub last: Option<Last>,
    /// Checks that belong to no subject, such as placement, and are still to be taken.
    pub open_checks: Vec<Exam>,
    /// Every session so far, the oldest first.
    pub sittings: Vec<Sitting>,
    /// The thread that covers what has no thread of its own.
    pub planning: Option<String>,
    pub now: i64,
}

/// One turn, ready to show.
#[derive(Debug, Clone)]
pub struct Lead {
    /// Index into `Today::subjects`.
    pub subject: usize,
    pub tutor: bool,
    pub step: Step,
    /// `1A`; empty for a check.
    pub label: String,
    pub title: String,
    /// The day it lands on if every planned block is done; none without study days.
    pub day: Option<Day>,
}

impl Lead {
    /// `1A Rⁿ and Cⁿ`, or the check.
    pub fn line(&self) -> String {
        format!("{} {}", self.label, self.title).trim().into()
    }
}

pub struct Last {
    pub day: Day,
    /// The subject's id, or `review`.
    pub id: String,
    pub subject: String,
    pub minutes: i64,
    /// The section it finished, if it did: `1A Rⁿ and Cⁿ`.
    pub finished: Option<String>,
}

/// One session, as the charts need it.
#[derive(Debug, Clone, Copy)]
pub struct Sitting {
    /// Index into `Today::subjects`; none for review.
    pub subject: Option<usize>,
    pub day: Day,
    pub minutes: i64,
}

impl Today {
    pub fn load(store: &Store) -> Self {
        let record = &store.record;
        let mut subjects = plan::subjects(record);
        for subject in &mut subjects {
            // One is enough for a sitting, so the next one waits for the next.
            let watched = plan::watched(record, &subject.id, store.today).is_some();
            subject.video.take_if(|_| watched);
        }
        let own = |id: &str| subjects.iter().position(|subject| subject.id == id);
        let here = record.sessions.iter().filter(|row| row.day == store.today);
        let last = record.sessions.last().map(|row| Last {
            day: row.day,
            id: row.subject.as_deref().unwrap_or("review").into(),
            subject: match row.subject.as_deref().and_then(own) {
                Some(index) => subjects[index].name.clone(),
                None => "Review".into(),
            },
            minutes: row.minutes,
            finished: row.section.filter(|_| row.finished).and_then(|id| {
                let mut sections = subjects.iter().flat_map(|subject| &subject.sections);
                let section = sections.find(|section| section.id == id)?;
                Some(format!("{} {}", section.label, section.title))
            }),
        });
        let sittings = record.sessions.iter().map(|row| Sitting {
            subject: row.subject.as_deref().and_then(own),
            day: row.day,
            minutes: row.minutes,
        });
        let mut sittings: Vec<_> = sittings.collect();
        sittings.sort_by_key(|sitting| sitting.day);
        let clock = plan::clock(record, &subjects);
        let done = here.clone().count().try_into().unwrap_or(i64::MAX);
        let day = (store.today, done);
        let leads = ahead::leads(record, &subjects, day, clock.as_ref(), THEN + 1);
        let mut leads = leads.into_iter();
        let next = leads.next();
        let then = leads.collect();
        let exams = record.exams.iter();
        Self {
            date: store.today,
            target: plan::target(record, store.today),
            done,
            minutes: here.map(|row| row.minutes).sum(),
            next,
            then,
            clock,
            last,
            sittings,
            open_checks: exams
                .filter(|exam| exam.subject.is_none() && exam.status == "upcoming")
                .cloned()
                .collect(),
            planning: record.setting("planning").map(Into::into),
            now: store.now,
            subjects,
        }
    }

    pub fn finished(&self) -> bool {
        self.target > 0 && self.done >= self.target && self.clock.is_none()
    }

    /// The tutor thread for a subject: its own, or the planning one.
    pub fn thread(&self, subject: usize) -> Option<&str> {
        self.subjects[subject]
            .thread
            .as_deref()
            .or(self.planning.as_deref())
    }

    /// The section a lead is about, if it is about one.
    pub fn place_of(&self, lead: &Lead) -> Option<Place> {
        match lead.step {
            Step::Section(index) => Some((lead.subject, index)),
            Step::Check(_) | Step::Final => None,
        }
    }

    /// `Axler, pages 16 to 25`, or who gives the check.
    pub fn place(&self, lead: &Lead) -> String {
        let subject = &self.subjects[lead.subject];
        let Step::Section(index) = lead.step else {
            return "With your tutor".into();
        };
        let mut place = subject.pages(index);
        let exercises = subject.sections[index].exercises();
        if !exercises.is_empty() {
            _ = write!(
                place,
                "{}{exercises}",
                if place.is_empty() { "" } else { ". " }
            );
        }
        place
    }

    /// The chapters whose checks are open now, each with its course.
    fn chapters(&self) -> impl Iterator<Item = (&Subject, String)> {
        let studied = self.subjects.iter().filter(|row| row.status == "active");
        studied.filter_map(|row| match row.step(self.date, 0) {
            Step::Check(chapter) => Some((row, chapter)),
            Step::Section(_) | Step::Final => None,
        })
    }

    pub fn json(&self) -> Value {
        let chapters = self.chapters().map(|(subject, chapter)| {
            json!({
                "subject": subject.id, "title": format!("Check: {chapter}"), "kind": "chapter",
                "chapter": chapter, "status": "upcoming",
            })
        });
        json!({
            "date": self.date.to_string(),
            "weekday": self.date.weekday_name(),
            "blocks": { "target": self.target, "done": self.done, "minutes": self.minutes },
            "running": self.clock.as_ref().map(|clock| json!({
                "subject": clock.subject, "minutes": clock.minutes(self.now),
            })),
            "next": self.next.as_ref().map(|lead| self.lead_json(lead)),
            "then": self.then.iter().map(|lead| self.lead_json(lead)).collect::<Vec<_>>(),
            "subjects": self.subjects.iter().map(subject_json).collect::<Vec<_>>(),
            "open_checks": self.open_checks.iter().map(exam_json).chain(chapters).collect::<Vec<_>>(),
            "planning_thread": self.planning,
        })
    }

    fn lead_json(&self, lead: &Lead) -> Value {
        let subject = &self.subjects[lead.subject];
        let section = self
            .place_of(lead)
            .map(|(subject, section)| &self.subjects[subject].sections[section]);
        json!({
            "subject": subject.id,
            "name": subject.name,
            "kind": if lead.tutor { "tutor" } else { "study" },
            "step": match lead.step { Step::Section(_) => "section", Step::Check(_) => "check", Step::Final => "final" },
            "label": lead.label,
            "title": lead.title,
            "day": lead.day.map(|day| day.to_string()),
            "place": self.place(lead),
            "page": section.and_then(|section| section.in_file),
            "printed": section.and_then(|section| section.page),
            "exercises": section.map(|section| json!({ "set": section.set, "marked": section.marked, "unaided": section.unaided })),
            "needs": self.place_of(lead).map(|place| plan::keys(&self.subjects, &plan::needs(&self.subjects, place))),
            "opens": self.place_of(lead).map(|place| plan::keys(&self.subjects, &plan::opens(&self.subjects, place))),
            "video": subject.video.as_ref().map(|video| json!({ "id": video.id, "title": video.title, "url": video.url })),
            "book_file": subject.file,
            "thread": self.thread(lead.subject),
        })
    }

    /// Why nothing comes next, and what to do about it.
    pub fn nothing(&self) -> (&'static str, &'static str) {
        let mut courses = self.subjects.iter().peekable();
        if courses.peek().is_some() && courses.all(|course| course.status == "done") {
            ("Every course is finished", "Agree the next one")
        } else {
            ("No course is in the order", "Agree the order")
        }
    }

    pub fn text(&self) -> String {
        let mut text = self.date.long();
        match (self.target, self.done) {
            (0, 0) => text += ", free day",
            (0, done) => _ = write!(text, ", {done} done on a free day"),
            (target, done) => _ = write!(text, ", {done} of {target} done"),
        }
        text.push('\n');
        if let Some(lead) = &self.next {
            let name = &self.subjects[lead.subject].name;
            let mark = match &self.clock {
                Some(clock) => format!("Studying for {}", duration(clock.minutes(self.now))),
                None => "Next".into(),
            };
            _ = write!(
                text,
                "\n{mark}: {name}{}\n  {}\n",
                if lead.tutor { ", tutor session" } else { "" },
                lead.line()
            );
            _ = writeln!(text, "  {}", self.place(lead));
            if let Some(video) = &self.subjects[lead.subject].video {
                _ = writeln!(text, "  Video {}: {}", video.id, video.title);
            }
        } else if self.clock.is_none() {
            let (why, what) = self.nothing();
            _ = writeln!(text, "\n{why}. {what} with the Planning tutor.");
        }
        if !self.then.is_empty() {
            text += "\nThen\n";
        }
        for lead in &self.then {
            let tutor = if lead.tutor { ", tutor session" } else { "" };
            _ = writeln!(
                text,
                "  {}{tutor}: {}",
                self.subjects[lead.subject].name,
                lead.line()
            );
        }
        text += "\nSubjects\n";
        for subject in &self.subjects {
            _ = writeln!(
                text,
                "  {:<8} {}: {} of {} sections, {}",
                subject.id,
                subject.name,
                subject.done(),
                subject.sections.len(),
                duration(subject.minutes)
            );
        }
        for exam in &self.open_checks {
            _ = writeln!(text, "\nCheck {} not taken: {}", exam.id, exam.title);
        }
        // One that has its turn above is named there.
        let named = |subject: &Subject| {
            let leads = self.next.iter().chain(&self.then);
            let mut own = leads.filter(|lead| self.subjects[lead.subject].id == subject.id);
            own.any(|lead| matches!(lead.step, Step::Check(_)))
        };
        for (subject, chapter) in self.chapters().filter(|(subject, _)| !named(subject)) {
            _ = writeln!(text, "\nCheck of {} not taken: {chapter}", subject.name);
        }
        text
    }
}

/// A turn with the words that say what it is about.
pub(crate) fn lead(
    subjects: &[Subject],
    subject: usize,
    step: Step,
    tutor: bool,
    day: Option<Day>,
) -> Lead {
    let (label, title) = match &step {
        Step::Section(index) => {
            let section = &subjects[subject].sections[*index];
            (section.label.clone(), section.title.clone())
        }
        Step::Check(chapter) => (String::new(), format!("Check: {chapter}")),
        Step::Final if subjects[subject].sections.is_empty() => {
            (String::new(), "No sections yet".into())
        }
        Step::Final => (String::new(), "Final assessment".into()),
    };
    Lead {
        subject,
        tutor,
        step,
        label,
        title,
        day,
    }
}

pub fn subject_json(subject: &Subject) -> Value {
    json!({
        "id": subject.id,
        "name": subject.name,
        "book": subject.book,
        "status": subject.status,
        "sections": subject.sections.len(),
        "done": subject.done(),
        "secure": subject.sections.iter().filter(|section| section.secure()).count(),
        "minutes": subject.minutes,
        "sessions": subject.sessions,
        "thread": subject.thread,
        "book_file": subject.file,
    })
}

pub fn exam_json(exam: &Exam) -> Value {
    json!({
        "id": exam.id, "title": exam.title, "kind": exam.kind, "chapter": exam.chapter, "status": exam.status,
        "score": exam.score, "taken_on": exam.taken_on.map(|day| day.to_string()),
    })
}
