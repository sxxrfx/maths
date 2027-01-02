//! The calendar: a month, and beside it what was studied on one of its days or is planned for it.

use super::{
    Act, Font, Ground, Ink, Mark, Page, Shape,
    home::turn,
    plan::{Plan, cover},
    section::exam_title,
    sheet::{Entry, Piece, Sheet, words},
};
use crate::{
    ahead::{self, BLOCK},
    day::{Day, duration},
    record::{Exam, Session},
    today::Lead,
};

/// As far as the plan is followed into the future.
const FAR: usize = 400;

pub fn day(sheet: &mut Sheet, plan: &Plan, day: Day) {
    let last = Day(day.month(1).0 + 6);
    let leads = leads(plan, last);
    let on = |day: Day| leads.iter().filter(move |lead| lead.day == Some(day));
    // The day stands beside the month as long as that leaves room for the names of its courses.
    sheet.columns(&[2.2, 1.0], 28.0, 285.0, |sheet, index| match index {
        0 => month(sheet, plan, day, &|day| on(day).collect()),
        _ => {
            one(sheet, plan, day, &on(day).collect::<Vec<_>>());
            if day >= plan.today.date {
                next(sheet, day, leads.iter().filter_map(|lead| lead.day));
            }
        }
    });
}

/// On a day with nothing on it, the way to the next one that has something.
fn next(sheet: &mut Sheet, shown: Day, mut planned: impl Iterator<Item = Day> + Clone) {
    if planned.clone().any(|day| day == shown) {
        return;
    }
    if let Some(day) = planned.find(|day| *day > shown) {
        sheet.y += 10.0;
        let name = Piece::Name {
            text: day.long(),
            name: day.long(),
            act: Act::Go(Page::Day(day)),
        };
        sheet.flow(vec![words("The next block is on"), name], Font::Body);
    }
}

/// The turns up to a day.
fn leads(plan: &Plan, last: Day) -> Vec<Lead> {
    let today = plan.today;
    let running = today.clock.is_some();
    let days = ahead::days(plan.record, today.date, today.done, running);
    let count = days.take_while(|day| *day <= last).take(FAR).count();
    let start = (today.date, today.done);
    let clock = today.clock.as_ref();
    ahead::leads(plan.record, plan.subjects(), start, clock, count)
}

fn month<'l>(sheet: &mut Sheet, plan: &Plan, shown: Day, on: &dyn Fn(Day) -> Vec<&'l Lead>) {
    #![expect(clippy::cast_precision_loss, reason = "a few days")]
    const SPACE: f64 = 4.0;
    let today = plan.today.date;
    let first = shown.first();
    let line = Font::Serif(26).line();
    let (x, w, y) = (sheet.x, sheet.w, sheet.y);
    let name = first.month_name();
    sheet
        .text(x, y, w - 80.0, &name, Font::Serif(26), Ink::Ink)
        .name = name.clone();
    steps(
        sheet,
        y + (line - 32.0) / 2.0,
        ("Month before", Page::Day(first.month(-1))),
        ("Month after", Page::Day(first.month(1))),
    );
    sheet.y = y + line + 12.0;
    let step = (w + SPACE) / 7.0;
    for (index, day) in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
        .into_iter()
        .enumerate()
    {
        let x = x + index as f64 * step + 8.0;
        sheet.text(x, sheet.y, step - 12.0, day, Font::Small, Ink::Soft);
    }
    sheet.y += 20.0;
    // Names of courses, or a square for each where there is no room for names.
    let names = step > 90.0;
    let h = if names { 92.0 } else { 46.0 };
    let (start, end) = (first.monday(), first.month(1));
    let weeks = (end.0 - start.0 + 6) / 7;
    for index in 0..weeks * 7 {
        let day = Day(start.0 + index);
        let x = (x + (index % 7) as f64 * step).round();
        let y = sheet.y + (index / 7) as f64 * (h + SPACE);
        if day < first || day >= end {
            continue;
        }
        sheet.on = Ground::Panel;
        let sessions: Vec<_> = plan.sessions(day).collect();
        let turns = on(day);
        let said = said(&sessions, &turns);
        let item = sheet.put(x, y, step - SPACE, h, Shape::Tile);
        item.name = format!("{}{said}", day.long());
        item.act = Some(Act::Go(Page::Day(day)));
        let number = day.number().to_string();
        if day == today {
            sheet.on = Ground::Yellow;
            let wide = sheet.wide(&number, Font::Strong) + 12.0;
            sheet.put(x + 4.0, y + 4.0, wide, 22.0, Shape::Tile);
        }
        let font = if day == today {
            Font::Strong
        } else {
            Font::Body
        };
        let ink = if day < today { Ink::Soft } else { Ink::Ink };
        sheet.text(x + 10.0, y + 5.0, 24.0, &number, font, ink);
        sheet.on = Ground::Panel;
        let studied = sessions.iter().map(|session| (course(plan, session), true));
        let planned = turns.iter().map(|lead| (Some(lead.subject), false));
        let blocks: Vec<_> = studied.chain(planned).collect();
        if names {
            in_words(
                sheet,
                plan,
                (x + 3.0, y + 29.0, step - SPACE - 6.0),
                (day, &blocks),
            );
        } else {
            for (index, (_, done)) in blocks.iter().take(4).enumerate() {
                let x = x + 8.0 + index as f64 * 10.0;
                let shape = if *done {
                    Shape::Block(true)
                } else {
                    Shape::Planned
                };
                sheet.put(x, y + 31.0, 8.0, 8.0, shape);
            }
        }
        if day == shown {
            sheet.put(x, y, step - SPACE, h, Shape::Ring);
        }
    }
    sheet.on = Ground::Paper;
    sheet.y += weeks as f64 * (h + SPACE) - SPACE;
}

/// The courses of a day in its cell: on blue what was studied, plain what is planned.
fn in_words(
    sheet: &mut Sheet,
    plan: &Plan,
    (x, y, w): (f64, f64, f64),
    (day, blocks): (Day, &[(Option<usize>, bool)]),
) {
    #![expect(clippy::cast_precision_loss, reason = "a few lines")]
    const LINES: usize = 3;
    let all = blocks.len();
    let shown = if all > LINES { LINES - 1 } else { all };
    for (index, (subject, done)) in blocks.iter().take(shown).enumerate() {
        let y = y + index as f64 * 19.0;
        if *done {
            sheet.on = Ground::Blue;
            sheet.put(x, y, w, 18.0, Shape::Tile);
        }
        let name = subject.map_or("Review", |at| &plan.subjects()[at].name);
        let ink = if *done { Ink::Ink } else { Ink::Soft };
        let item = sheet.text(x + 4.0, y + 1.0, w - 8.0, name, Font::Small, ink);
        if let Some(at) = subject {
            let how = if *done { "studied" } else { "planned" };
            item.name = format!("{name}, {how}, {}", day.long());
            item.act = Some(Act::Go(Page::Course(plan.subjects()[*at].id.clone())));
        }
        sheet.on = Ground::Panel;
    }
    if all > shown {
        let more = format!("{} more", all - shown);
        let y = y + shown as f64 * 19.0 + 1.0;
        sheet.text(x + 4.0, y, w - 8.0, &more, Font::Small, Ink::Soft);
    }
}

/// `, 2 h 30 min studied, 1 h 15 min planned`.
fn said(sessions: &[&Session], turns: &[&Lead]) -> String {
    let (studied, planned) = times(sessions, turns);
    let mut said = String::new();
    for (minutes, word) in [(studied, "studied"), (planned, "planned")] {
        if minutes > 0 {
            said += &format!(", {} {word}", duration(minutes));
        }
    }
    said
}

fn times(sessions: &[&Session], turns: &[&Lead]) -> (i64, i64) {
    let studied = sessions.iter().map(|session| session.minutes).sum();
    (studied, turns.iter().map(|_| BLOCK).sum())
}

/// Two arrow heads at the right end of a line, for what is before and after.
fn steps(sheet: &mut Sheet, y: f64, before: (&str, Page), after: (&str, Page)) {
    let right = sheet.x + sheet.w;
    for (x, on, (name, page)) in [(right - 68.0, false, before), (right - 32.0, true, after)] {
        let item = sheet.put(x, y, 32.0, 32.0, Shape::Row);
        (item.name, item.act) = (name.into(), Some(Act::Go(page)));
        sheet.put(x + 12.0, y + 10.0, 7.0, 12.0, Shape::Chevron(on));
    }
}

/// The subject a session was for.
fn course(plan: &Plan, session: &Session) -> Option<usize> {
    let id = session.subject.as_ref()?;
    plan.subjects().iter().position(|row| row.id == *id)
}

fn one(sheet: &mut Sheet, plan: &Plan, day: Day, turns: &[&Lead]) {
    let today = plan.today.date;
    let sessions: Vec<_> = plan.sessions(day).collect();
    let (top, w) = (sheet.y, sheet.w);
    sheet.w -= 80.0;
    // The month stands over its days already.
    let title = format!("{} {}", day.weekday_name(), day.number());
    let size = sheet.title(&title, &day.long(), 36, None);
    sheet.w = w;
    steps(
        sheet,
        top,
        ("Day before", Page::Day(Day(day.0 - 1))),
        ("Day after", Page::Day(Day(day.0 + 1))),
    );
    sheet.y = sheet.y.max(top + 32.0) + 10.0;
    let (studied, planned) = times(&sessions, turns);
    // A check that was recorded without a session.
    let alone = |exam: &&Exam| {
        exam.taken_on == Some(day) && !sessions.iter().any(|row| row.exam == Some(exam.id))
    };
    let checks: Vec<_> = plan.record.exams.iter().filter(alone).collect();
    if studied == 0 && planned == 0 && checks.is_empty() {
        let free = crate::plan::target(plan.record, day) == 0;
        let text = match (day < today, free) {
            (true, _) => "Nothing recorded.",
            (false, true) => "Free day",
            (false, false) => "Nothing planned yet.",
        };
        sheet.paragraph(text, Font::Body, Ink::Soft);
        return;
    }
    let times = [(studied, "studied"), (planned, "planned")];
    let times = times.into_iter().filter(|(minutes, _)| *minutes > 0);
    let times: Vec<_> = times.map(|(time, word)| (duration(time), word)).collect();
    let times: Vec<_> = times
        .iter()
        .map(|(time, word)| (&**time, *word, None))
        .collect();
    if !times.is_empty() {
        sheet.numbers(times, size);
        sheet.y += 16.0;
    }
    let checks = checks.into_iter().map(|exam| taken(plan, exam));
    let studied = sessions.iter().map(|session| sitting(plan, session));
    let planned = turns.iter().map(|lead| {
        let mut entry = turn(plan, lead, today);
        entry.right = duration(BLOCK);
        if let Some(place) = plan.today.place_of(lead) {
            entry.under.push(words(". "));
            entry.under.extend(plan.pages(place));
        }
        entry
    });
    let entries = studied.chain(checks).chain(planned).collect();
    sheet.list(entries);
}

/// A check without a session as a line of its day.
fn taken(plan: &Plan, exam: &Exam) -> Entry {
    let mut own = plan.subjects().iter();
    let subject = own.position(|row| Some(&row.id) == exam.subject.as_ref());
    let under = match subject {
        Some(at) => vec![plan.name(at), words(format!(". {}", exam.result()))],
        None => vec![words(exam.result())],
    };
    Entry {
        picture: subject.and_then(|at| Some(cover(&plan.own_book(at)?))),
        title: exam_title(exam),
        under,
        name: exam_title(exam),
        act: Some(Act::Go(plan.check_page(exam))),
        ..Entry::default()
    }
}

/// A session as a line of its day.
fn sitting(plan: &Plan, session: &Session) -> Entry {
    let time = duration(session.minutes);
    let said = session.said();
    let Some(subject) = course(plan, session) else {
        return Entry {
            mark: Some(Mark::Done),
            title: "Review".into(),
            under: said.map(words).into_iter().collect(),
            right: time,
            name: format!("Review, {}", duration(session.minutes)),
            ..Entry::default()
        };
    };
    let place = session.section.and_then(|id| plan.place_of(id));
    let exam = plan.exam_of(session);
    let own = &plan.subjects()[subject];
    let (title, name, act) = match (place.map(|place| plan.section_name(place)), exam) {
        (Some(Piece::Name { text, name, act }), _) => (text, name, act),
        (_, Some(exam)) => (
            exam_title(exam),
            exam_title(exam),
            Act::Go(plan.check_page(exam)),
        ),
        _ => (
            if session.kind == "tutor" {
                "With your tutor".into()
            } else {
                "Study".into()
            },
            format!("{}, {time}", own.name),
            Act::Go(Page::Course(own.id.clone())),
        ),
    };
    let mut under = vec![plan.name(subject)];
    if let Some(place) = place {
        under.push(words(". "));
        under.extend(plan.pages(place));
    }
    // In one piece, so that no full stop starts a line.
    let how = exam.map(Exam::result);
    let how = how.or_else(|| session.finished.then(|| "Finished".into()));
    let how = how.into_iter().chain(said);
    let how: String = how.map(|one| format!(". {one}")).collect();
    if !how.is_empty() {
        under.push(words(how));
    }
    Entry {
        picture: plan.own_book(subject).map(|book| cover(&book)),
        title,
        under,
        right: time,
        name,
        act: Some(act),
        ..Entry::default()
    }
}
