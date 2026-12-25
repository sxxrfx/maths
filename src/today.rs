//! Today at a glance: the one thing to do, what comes after, and how far each subject is.

use std::{collections::HashMap, fmt::Write as _};

use serde_json::{Value, json};

use crate::{
    day::{Day, duration},
    plan::{self, Clock, Exam, Place, Step, Subject},
    store::{Result, Store},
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
    /// The last session recorded today, which undo would take back.
    pub last: Option<Last>,
    /// Checks that belong to no subject, such as placement, and are still to be taken.
    pub open_checks: Vec<Exam>,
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
}

pub struct Last {
    pub subject: String,
    pub minutes: i64,
}

impl Today {
    pub fn load(store: &Store) -> Result<Self> {
        let subjects = plan::subjects(store)?;
        let (done, minutes) = store
            .one(
                "SELECT COUNT(*), COALESCE(SUM(minutes), 0) FROM session WHERE day = ?1",
                [store.today.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?
            .unwrap_or((0, 0));
        let last = store.one(
            "SELECT COALESCE(s.name, 'Review'), e.minutes FROM session e LEFT JOIN subject s ON s.id = e.subject
             WHERE e.id = (SELECT MAX(id) FROM session) AND e.day = ?1",
            [store.today.to_string()],
            |row| Ok(Last { subject: row.get(0)?, minutes: row.get(1)? }),
        )?;
        let mut turns: HashMap<String, usize> = HashMap::new();
        let mut leads = plan::upcoming(store, THEN + 1)?
            .into_iter()
            .filter_map(|turn| {
                let index = subjects
                    .iter()
                    .position(|subject| subject.id == turn.subject)?;
                let ahead = turns.entry(turn.subject).or_default();
                let step = subjects[index].step(store.today, *ahead);
                *ahead += 1;
                Some(lead(&subjects, index, step, turn.kind == "tutor"))
            });
        let mut next = leads.next();
        let then = leads.collect();
        let clock = plan::clock(store, &subjects)?;
        if let Some(clock) = &clock {
            let index = subjects
                .iter()
                .position(|subject| subject.id == clock.subject)
                .unwrap_or(0);
            let tutor = next
                .as_ref()
                .is_some_and(|next| next.tutor && next.subject == index);
            next = Some(lead(&subjects, index, clock.step.clone(), tutor));
        }
        let open_checks = plan::exams(store)?
            .into_iter()
            .filter(|(subject, exam)| subject.is_none() && exam.status == "upcoming")
            .map(|(_, exam)| exam)
            .collect();
        Ok(Self {
            date: store.today,
            target: plan::target(store, store.today)?,
            done,
            minutes,
            next,
            then,
            clock,
            last,
            open_checks,
            planning: store.setting("planning")?,
            now: store.now,
            subjects,
        })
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

    pub fn json(&self) -> Value {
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
            "open_checks": self.open_checks.iter().map(exam_json).collect::<Vec<_>>(),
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
            "place": self.place(lead),
            "page": section.and_then(|section| section.page),
            "exercises": section.map(|section| json!({ "set": section.set, "marked": section.marked, "unaided": section.unaided })),
            "needs": self.place_of(lead).map(|place| plan::keys(&self.subjects, &plan::needs(&self.subjects, place))),
            "opens": self.place_of(lead).map(|place| plan::keys(&self.subjects, &plan::opens(&self.subjects, place))),
            "video": subject.video.as_ref().map(|video| json!({ "id": video.id, "title": video.title, "url": video.url })),
            "book_file": subject.file,
            "thread": self.thread(lead.subject),
        })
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
                one_line(lead)
            );
            _ = writeln!(text, "  {}", self.place(lead));
            if let Some(video) = &self.subjects[lead.subject].video {
                _ = writeln!(text, "  Video {}: {}", video.id, video.title);
            }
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
                one_line(lead)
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
        text
    }
}

fn one_line(lead: &Lead) -> String {
    if lead.label.is_empty() {
        lead.title.clone()
    } else {
        format!("{} {}", lead.label, lead.title)
    }
}

fn lead(subjects: &[Subject], subject: usize, step: Step, tutor: bool) -> Lead {
    let (label, title) = match &step {
        Step::Section(index) => {
            let section = &subjects[subject].sections[*index];
            (section.label.clone(), section.title.clone())
        }
        Step::Check(chapter) => (String::new(), format!("Check: {chapter}")),
        Step::Final => (String::new(), "Final assessment".into()),
    };
    Lead {
        subject,
        tutor,
        step,
        label,
        title,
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
