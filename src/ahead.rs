//! What the list puts on the days to come. The list itself has no days: this is where its turns
//! land if every block is done on the day it is planned for, and it moves along when one is not.

use crate::{
    day::Day,
    plan::{self, Clock, Step, Subject},
    record::{Exam, Record},
    today::{Lead, lead},
};

/// How far ahead days are looked for, in case there are none.
const FAR: i64 = 2 * 366;

/// How long one block is meant to take, in minutes.
pub const BLOCK: i64 = 75;

/// The day of each block still to do, from today on.
pub fn days<'a>(
    record: &'a Record,
    today: Day,
    done: i64,
    running: bool,
) -> impl Iterator<Item = Day> + 'a {
    (today.0..today.0 + FAR).map(Day).flat_map(move |day| {
        let target = plan::target(record, day);
        let left = if day == today {
            (target - done).max(i64::from(running))
        } else {
            target
        };
        std::iter::repeat_n(day, usize::try_from(left).unwrap_or(0))
    })
}

/// The next `count` turns and the day each lands on. A turn is taken to finish its section, and
/// a check to be passed, so the turns after it say what they will be about. A course has no more
/// turns after its final assessment.
pub fn leads(
    record: &Record,
    subjects: &[Subject],
    (today, done): (Day, i64),
    clock: Option<&Clock>,
    count: usize,
) -> Vec<Lead> {
    let running = clock.map(|clock| &*clock.subject);
    let mut days = days(record, today, done, clock.is_some());
    let mut subjects = subjects.to_vec();
    let mut clock = clock;
    let mut leads = Vec::new();
    for turn in plan::upcoming(record, running) {
        let over = |row: &Subject| row.status != "active";
        if leads.len() == count || clock.is_none() && subjects.iter().all(over) {
            break;
        }
        let open = |row: &Subject| row.id == turn.subject && (clock.is_some() || !over(row));
        let Some(at) = subjects.iter().position(open) else {
            continue;
        };
        let day = days.next();
        let then = day.unwrap_or(today);
        let step = match clock.take() {
            Some(clock) => clock.step.clone(),
            None => subjects[at].step(then, 0),
        };
        let own = &mut subjects[at];
        match &step {
            Step::Section(index) => {
                let section = &mut own.sections[*index];
                (section.done, section.done_on) = (true, Some(then));
            }
            Step::Check(chapter) => own.exams.push(Exam {
                chapter: Some(chapter.clone()),
                kind: "chapter".into(),
                status: "passed".into(),
                taken_on: Some(then),
                ..Exam::default()
            }),
            Step::Final => own.status = "done".into(),
        }
        leads.push(lead(&subjects, at, step, turn.kind == "tutor", day));
    }
    leads
}
