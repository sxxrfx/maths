//! Today: the book to open now, its section and pages, and the time it takes. Then what follows,
//! and how the week is going.

use super::{
    Act, Font, Ground, Ink, Kind, Mark, Outcome, Page, Picture, Rect, Shape,
    courses::course_entry,
    plan::{self, Plan, called, cover, plural},
    run,
    section::exam_title,
    sheet::{Entry, GAP, Piece, Sheet, words},
};
use crate::{
    ahead::{self, BLOCK},
    day::{Day, duration},
    plan::{Place, Step, put_first},
    today::{Last, Lead},
};

/// Takes "Do this next" back.
const NOT_NEXT: &str = "Don't do it next";

pub fn today(sheet: &mut Sheet, plan: &Plan, outcome: &Outcome) {
    let today = plan.today;
    let ended = *outcome == Outcome::Recorded;
    if let (Outcome::Discarded(id, minutes), None) = (outcome, &today.clock) {
        back(sheet, plan, id, *minutes);
    }
    // One that went on over midnight belongs to the day before.
    let last = today.last.as_ref();
    let last = last.filter(|last| ended || last.day == today.date);
    if today.finished() || ended && last.is_some() {
        result(sheet, plan, last);
    }
    let Some(lead) = &today.next else {
        nothing(sheet, plan);
        return;
    };
    if today.finished() {
        sheet.heading("Next");
        sheet.list(vec![turn(plan, lead, today.date)]);
        sheet.y += 10.0;
        sheet.button(sheet.x, "Do one more", false, run(&["start"]));
        sheet.y += 38.0;
    } else {
        shelf(sheet, plan, lead);
        sitting(sheet, plan, lead);
        if let (None, false, Some(last)) = (&today.clock, ended, last) {
            sheet.y += 12.0;
            undo(sheet, plan, &last.id, Some("Just now:".into()));
        }
    }
    sheet.y += 24.0;
    let gap = if sheet.narrow() { 24.0 } else { 44.0 };
    let parts = [1.9, 1.0];
    // What follows is wanted before a long list: first below, or beside it.
    let list = usize::from(sheet.stacks(&parts, gap, 260.0));
    sheet.columns(&parts, gap, 260.0, |sheet, index| {
        if index == list {
            contents(sheet, plan, lead.subject);
        } else {
            after(sheet, plan);
            week(sheet, plan);
        }
    });
}

/// The page when no course has a turn: all are finished, or none was put in the order.
fn nothing(sheet: &mut Sheet, plan: &Plan) {
    let (title, text) = plan.today.nothing();
    sheet.title(title, title, 42, None);
    sheet.y += 8.0;
    let text = format!("{text} with the Planning tutor.");
    sheet.paragraph(&text, Font::Body, Ink::Soft);
    if plan.today.planning.is_some() {
        sheet.y += 14.0;
        let act = run(&["open", "planning"]);
        sheet.button(sheet.x, "Open the Planning tutor", true, act);
        sheet.y += 38.0;
    }
    let path = plan.record.courses.iter();
    let path: Vec<_> = path.filter(|row| row.status == "next").collect();
    if !path.is_empty() {
        sheet.y += GAP;
        sheet.heading("Next on the path");
        sheet.grid(&path, 290.0, (24.0, 0.0), |sheet, row| {
            let entry = course_entry(plan, row);
            // The heading has said it.
            let right = String::new();
            sheet.list(vec![Entry { right, ..entry }]);
        });
    }
    let monday = plan.today.date.monday();
    if plan.record.sessions.iter().any(|row| row.day >= monday) {
        sheet.y += GAP;
        week(sheet, plan);
    }
}

/// What the last session brought to an end, and how: a section ` is done`, a check `: passed, 4/5`.
fn end(plan: &Plan) -> Option<(Piece, String)> {
    let last = plan.record.sessions.last()?;
    if let Some(exam) = plan.exam_of(last) {
        let name = exam.chapter.as_ref().unwrap_or(&exam.title);
        let name = Piece::Name {
            text: name.clone(),
            name: exam_title(exam),
            act: Act::Go(plan.check_page(exam)),
        };
        return Some((name, format!(": {}", exam.result().to_lowercase())));
    }
    let place = plan.place_of(last.section.filter(|_| last.finished)?)?;
    Some((plan.section_name(place), " is done".into()))
}

/// What the last session came to.
fn result(sheet: &mut Sheet, plan: &Plan, last: Option<&Last>) {
    let today = plan.today;
    sheet.tile(Ground::Blue, |sheet| {
        let before = if today.finished() {
            sheet.title("Done for today", "Done for today", 42, None);
            sheet.y += 4.0;
            Some(format!("{} today.", duration(today.minutes)))
        } else if let Some((Piece::Name { text, name, act }, end)) = end(plan) {
            sheet.title(&format!("{text}{end}"), &name, 42, Some(act));
            sheet.y += 4.0;
            let Some(last) = last else { return };
            let time = words(format!("{} of", duration(last.minutes)));
            let at = plan.subjects().iter().position(|row| row.id == last.id);
            // A check that was not passed comes back, and on which day.
            let again = || {
                let exam = plan.exam_of(plan.record.sessions.last()?)?;
                let failed = exam.chapter.as_deref().filter(|_| exam.status == "failed");
                Some(words(format!("{}.", plan.state(at?, failed?).words)))
            };
            let line = [
                Some(time),
                at.map(|at| plan.name(at)),
                Some(words(".")),
                again(),
            ];
            sheet.flow(line.into_iter().flatten().collect(), Font::Body);
            ways(sheet, plan, &last.id);
            return;
        } else {
            let line = Font::Big(44);
            let time = duration(last.map_or(0, |last| last.minutes));
            sheet
                .text(sheet.x, sheet.y, sheet.w, &time, line, Ink::Ink)
                .name = time.clone();
            sheet.y += line.line() + 4.0;
            None
        };
        if let Some(last) = last {
            undo(sheet, plan, &last.id, before);
        }
    });
    sheet.y += 24.0;
}

/// The way back to a session that was discarded, should that have been a slip.
fn back(sheet: &mut Sheet, plan: &Plan, id: &str, minutes: i64) {
    let mut subjects = plan.subjects().iter();
    let Some(at) = subjects.position(|row| row.id == id) else {
        return;
    };
    sheet.tile(Ground::Panel, |sheet| {
        let line = vec![
            words(format!("Discarded {} of", duration(minutes))),
            plan.name(at),
            words("."),
        ];
        sheet.flow(line, Font::Body);
        sheet.y += 6.0;
        let ago = minutes.to_string();
        let act = run(&["start", id, "--minutes", &ago, "--quiet"]);
        let name = "Go on with the discarded session";
        sheet.link(sheet.x, sheet.y, "Go on with it", name, act);
        sheet.y += 20.0;
    });
    sheet.y += 24.0;
}

/// What the last session was, and the way to take it back. Without words before it, it stands
/// under its minutes.
fn undo(sheet: &mut Sheet, plan: &Plan, id: &str, before: Option<String>) {
    let last = plan.record.sessions.last();
    let under = before.is_none();
    let mut line = vec![words(before.unwrap_or_else(|| "of".into()))];
    match plan.subjects().iter().position(|row| row.id == id) {
        Some(at) => line.push(plan.name(at)),
        None => line.push(words("Review")),
    }
    let section = last.and_then(|last| plan.place_of(last.section?));
    let minutes = duration(last.map_or(0, |last| last.minutes));
    match (end(plan), section.map(|place| plan.section_name(place))) {
        (Some((name, end)), _) => {
            let end = end.trim_start_matches([':', ' ']);
            line.extend([words(":"), name, words(format!("{end}."))]);
        }
        (None, Some(name)) if under => line.extend([words(","), name, words(".")]),
        (None, Some(name)) => {
            line.extend([words(":"), name, words(format!(", {minutes}."))]);
        }
        _ if under => line.push(words(".")),
        _ => line.push(words(format!(", {minutes}."))),
    }
    sheet.flow(line, Font::Body);
    ways(sheet, plan, id);
}

/// What can still be done about the last session.
fn ways(sheet: &mut Sheet, plan: &Plan, id: &str) {
    sheet.y += 6.0;
    let mut x = sheet.x;
    let last = plan.record.sessions.last();
    if let Some(video) = last.and_then(|last| crate::plan::unwatched(plan.record, last)) {
        let text = "Mark the video as watched";
        let act = run(&["video", "done", &video.id.to_string()]);
        x = sheet.link(x, sheet.y, text, &format!("{text}: {}", video.title), act);
        if sheet.narrow() {
            (x, sheet.y) = (sheet.x, sheet.y + 26.0);
        }
    }
    if let Some((text, name, act)) = other(plan) {
        x = sheet.link(x, sheet.y, text, &name, act);
    }
    let act = run(&["undo", id]);
    sheet.link(x, sheet.y, "Undo", "Undo the last session", act);
    sheet.y += 20.0;
}

/// The other way the last session could have ended, for when the wrong button was pressed. Its
/// minutes stay.
fn other(plan: &Plan) -> Option<(&'static str, String, Act)> {
    let last = plan.record.sessions.last()?;
    if let Some(exam) = plan.exam_of(last) {
        let (text, word) = match exam.status.as_str() {
            "passed" => ("Mark as not passed", "failed"),
            _ => ("Mark as passed", "passed"),
        };
        let act = run(&["check", &exam.id.to_string(), word]);
        return Some((text, text.into(), act));
    }
    let (at, index) = plan.place_of(last.section?)?;
    let subject = &plan.subjects()[at];
    let label = &subject.sections[index].label;
    let (text, word) = if subject.sections[index].done {
        ("Mark as not done", "todo")
    } else {
        ("Mark as done", "done")
    };
    let name = format!("{text}: {}", plan.called((at, index)));
    Some((text, name, run(&["unit", word, &subject.id, label])))
}

// ---- The shelf ---------------------------------------------------------------

/// The book being read stands in front with its ribbon, and the other courses' beside it under
/// their names, the next one first.
fn shelf(sheet: &mut Sheet, plan: &Plan, lead: &Lead) {
    #![expect(clippy::cast_precision_loss, reason = "a few books")]
    const OTHER: (f64, f64) = (66.0, 99.0);
    /// As wide as the name of a course needs, which is more than its book.
    const PLACE: f64 = 88.0;
    let (x, w, top) = (sheet.x, sheet.w, sheet.y);
    let narrow = sheet.narrow();
    let front = if narrow {
        (112.0, 168.0)
    } else {
        (172.0, 258.0)
    };
    let books: Vec<_> = plan
        .in_turn()
        .into_iter()
        .filter(|&at| at != lead.subject && plan.subjects()[at].status == "active")
        .filter_map(|at| Some((at, plan.own_book(at)?)))
        .collect();
    let beside = if sheet.w < 900.0 {
        0
    } else {
        books.len().min(4)
    };
    let taken = match beside {
        0 => 0.0,
        count => 28.0 + count as f64 * PLACE,
    };
    let book = plan.own_book(lead.subject);
    if book.is_some() {
        sheet.x += front.0 + if narrow { 16.0 } else { 28.0 };
        sheet.w = x + w - taken - sheet.x;
    }
    say(sheet, plan, lead, top + front.1);
    let floor = (sheet.y + 18.0).max(top + front.1);
    (sheet.x, sheet.w) = (x, w);
    if let Some(book) = book {
        let at = Rect {
            x,
            y: floor - front.1,
            w: front.0,
            h: front.1,
        };
        let kind = Kind::Standing { ribbon: true };
        stand(sheet, at, &book, kind);
    }
    for (index, (at, book)) in books.iter().take(beside).enumerate() {
        let at_x = x + w - (beside - index) as f64 * PLACE;
        let y = floor - OTHER.1;
        if let Piece::Name { text, name, act } = plan.name(*at) {
            // On as many lines as there is room for above the book.
            let w = PLACE - 8.0;
            let line = Font::Small.line();
            let h = sheet.tall(&text, Font::Small, w);
            let h = if h > y - 8.0 - top { line } else { h };
            let place = (at_x, y - 8.0 - h, w);
            let item = sheet.text(place.0, place.1, place.2, &text, Font::Small, Ink::Pen);
            (item.at.h, item.name, item.act) = (h, name, Some(act));
            if let Shape::Text { wrap, .. } = &mut item.shape {
                *wrap = h > line;
            }
        }
        let place = Rect {
            x: at_x,
            y,
            w: OTHER.0,
            h: OTHER.1,
        };
        stand(sheet, place, book, Kind::Standing { ribbon: false });
    }
    // From edge to edge, as a shelf goes on behind its frame.
    sheet.put(0.0, floor, sheet.width, 4.0, Shape::Shelf);
    sheet.y = floor + 4.0;
}

fn stand(sheet: &mut Sheet, at: Rect, book: &crate::shelf::Book, kind: Kind) {
    let picture = Picture {
        kind,
        ..cover(book)
    };
    let act = Act::Go(Page::Book(book.key.clone()));
    sheet.picture(at, picture, called(book), Some(act));
}

/// What to do now, from which pages and for how long. The numbers stand at the foot.
fn say(sheet: &mut Sheet, plan: &Plan, lead: &Lead, foot: f64) {
    let today = plan.today;
    let narrow = sheet.narrow();
    let subject = &plan.subjects()[lead.subject];
    let id = subject.id.as_str();
    let mut course = vec![plan.name(lead.subject)];
    if lead.tutor {
        course.push(words(", with your tutor"));
    }
    match lead.day {
        Some(day) if day > today.date => {
            let day = plan::small(&day.near(today.date));
            course.push(words(format!(", planned for {day}")));
        }
        _ if today.target > 1 && today.done < today.target => {
            let (now, all) = (today.done + 1, today.target);
            course.push(words(format!(", block {now} of {all} today")));
        }
        _ => {}
    }
    let place = today.place_of(lead);
    let spent = place.map_or(0, |place| plan.spent(place));
    if spent > 0 {
        course.push(words(format!(
            ". {} on this section so far",
            duration(spent)
        )));
    }
    sheet.flow(course, Font::Body);
    sheet.y += 2.0;
    let mut size = 28;
    if let Piece::Name { text, name, act } = plan.lead_name(lead) {
        size = sheet.title(&text, &name, if narrow { 30 } else { 50 }, Some(act));
    }
    let tall = Font::Big(size).line() + 20.0;
    sheet.y = (sheet.y + 14.0).max(foot - 18.0 - tall - 12.0 - 44.0);
    let pages = place.and_then(|(at, index)| {
        let subject = &plan.subjects()[at];
        Some(
            match (subject.sections[index].page?, subject.last_page(index)) {
                (first, Some(last)) => (format!("{first} to {last}"), "pages"),
                (first, None) => (first.to_string(), "first page"),
            },
        )
    });
    let clock = today.clock.as_ref();
    let minutes = match clock {
        Some(clock) if plan.forgotten().is_none() => (
            clock.minutes(today.now).to_string(),
            format!("of {BLOCK} minutes"),
        ),
        _ => (BLOCK.to_string(), "minutes".into()),
    };
    let reading = place.and_then(|place| plan.reading(place));
    let pages = pages
        .iter()
        .map(|(text, of)| (&**text, &**of, reading.clone()));
    let minutes = (&*minutes.0, &*minutes.1, None);
    sheet.numbers(pages.chain([minutes]).collect(), size);
    sheet.y += 12.0;
    if clock.is_some() {
        running(sheet, plan, lead, id);
    } else {
        let x = sheet.button_of(sheet.x, "Start", true, 44.0, run(&["start"]));
        if put_first(plan.record) == Some(id) {
            let act = run(&["first", id, "--undo"]);
            sheet.link(x + 6.0, sheet.y + 12.0, NOT_NEXT, NOT_NEXT, act);
        }
        sheet.y += 44.0;
    }
}

/// The ways to start a course from its own page, or from the page of one step of it, or to end the
/// session that is under way there. `more` is a button that stands beside them.
pub fn go(
    sheet: &mut Sheet,
    plan: &Plan,
    subject: usize,
    only: Option<&Step>,
    more: Option<(&str, Act)>,
) {
    let today = plan.today;
    let own = &plan.subjects()[subject];
    let id = own.id.as_str();
    let here = |step: &Step| only.is_none_or(|only| step == only);
    let x = sheet.x;
    if let (Some(clock), Some(lead)) = (&today.clock, &today.next)
        && clock.subject == own.id
        && here(&clock.step)
    {
        running(sheet, plan, lead, id);
        return;
    }
    let mut next = x;
    let now = own.status == "active" && here(&own.step(today.date, 0));
    if now && today.clock.is_none() {
        next = sheet.button(next, "Start", true, run(&["start", id]));
    }
    if now
        && today
            .next
            .as_ref()
            .is_some_and(|lead| lead.subject != subject)
    {
        next = sheet.button(next, "Do this next", false, run(&["first", id]));
    }
    if now && today.clock.is_none() && put_first(plan.record) == Some(id) {
        next = sheet.button(next, NOT_NEXT, false, run(&["first", id, "--undo"]));
    }
    if let Some((text, act)) = more {
        next = sheet.button(next, text, false, act);
    }
    let label = only.and_then(|only| match only {
        Step::Section(section) => Some(own.sections[*section].label.as_str()),
        _ => None,
    });
    let mut y = sheet.y + 9.0;
    if next > x {
        sheet.y += 38.0;
        next += 6.0;
    } else {
        y = sheet.y;
        sheet.y += 20.0;
    }
    for (text, name, act) in openers(plan, subject, label) {
        if next + sheet.wide(text, Font::Body) > x + sheet.w {
            (next, y) = (x, sheet.y + 8.0);
            sheet.y += 28.0;
        }
        next = sheet.link(next, y, text, &name, act);
    }
}

/// What a course or a section opens outside the app.
fn openers(plan: &Plan, subject: usize, label: Option<&str>) -> Vec<(&'static str, String, Act)> {
    let mut links = Vec::new();
    if let Some((name, act)) = plan.tutor(subject) {
        links.push(("Tutor", name, act));
    }
    let subject = &plan.subjects()[subject];
    if subject.file.is_some() {
        let mut open = vec!["open", &subject.id, "book"];
        open.extend(label);
        links.push((
            "Open the book",
            format!("Open {}", subject.book),
            run(&open),
        ));
    }
    links
}

/// The ways to end a session, and what it is done with.
fn running(sheet: &mut Sheet, plan: &Plan, lead: &Lead, id: &str) {
    let x = sheet.x;
    let step = plan.today.clock.as_ref().map(|clock| &clock.step);
    let stop = |how: Option<&str>| {
        let mut words = vec!["stop", id];
        words.extend(how);
        run(&words)
    };
    let x = match step {
        Some(Step::Section(_)) => {
            let text = format!("Finish section {}", lead.label);
            sheet.button(x, &text, true, stop(Some("--finish")))
        }
        _ => {
            let x = sheet.button(x, "Passed", true, stop(Some("--passed")));
            sheet.button(x, "Not passed", false, stop(Some("--failed")))
        }
    };
    let mut x = sheet.button(x, "Stop here for now", false, stop(None)) + 6.0;
    let mut links = openers(plan, lead.subject, None);
    let discard = run(&["discard", id]);
    links.push(("Discard", "Discard this session".into(), discard));
    let wide: f64 = links
        .iter()
        .map(|(text, ..)| sheet.wide(text, Font::Body) + 18.0)
        .sum();
    let mut y = sheet.y + 9.0;
    sheet.y += 38.0;
    if x + wide > sheet.x + sheet.w + 18.0 {
        (x, y) = (sheet.x, sheet.y + 8.0);
        sheet.y += 28.0;
    }
    for (text, name, act) in links {
        x = sheet.link(x, y, text, &name, act);
    }
    if let Some(minutes) = plan.forgotten() {
        sheet.y += 10.0;
        let time = duration(minutes);
        let text = format!("The clock has run for {time}. It counts as {BLOCK} minutes.");
        sheet.paragraph(&text, Font::Body, Ink::Soft);
    }
}

// ---- The sitting -------------------------------------------------------------

/// One part of a sitting.
struct Part {
    minutes: i64,
    title: &'static str,
    under: String,
    name: String,
    act: Act,
}

/// The sitting as its parts, each as wide as it is long. They fill as the clock runs, and the one
/// it is in stands out. With the tutor it has no parts, and its minutes stand above already.
fn sitting(sheet: &mut Sheet, plan: &Plan, lead: &Lead) {
    #![expect(clippy::cast_precision_loss, reason = "a few minutes")]
    const SPACE: f64 = 4.0;
    const UNIT: &str = "min";
    let today = plan.today;
    let Some(place) = today.place_of(lead).filter(|_| !lead.tutor) else {
        return;
    };
    sheet.y += 16.0;
    let parts = parts(plan, place);
    let spent = today.clock.as_ref().map(|clock| clock.minutes(today.now));
    let mut left = spent.unwrap_or(0) as f64;
    let narrow = sheet.narrow();
    let (x, w, below) = (sheet.x, sheet.w, sheet.on);
    // A part too short for its words still shows them, unless they are long.
    let needs = |sheet: &Sheet, part: &Part| {
        let number = sheet.wide(&part.minutes.to_string(), Font::Big(28));
        let number = number + 5.0 + sheet.wide(UNIT, Font::Small);
        let title = sheet.wide(part.title, Font::Strong);
        let words = title.max(sheet.wide(&part.under, Font::Small));
        (14.0 + number + 14.0 + words + 16.0).min(w * 0.27)
    };
    let least: Vec<f64> = parts.iter().map(|part| needs(sheet, part)).collect();
    let all: f64 = parts.iter().map(|part| part.minutes as f64).sum();
    let free = w - SPACE * (parts.len() as f64 - 1.0);
    let share = |minutes: i64| minutes as f64 / all * free;
    // What the short ones get comes from the long ones.
    let over = |(part, least): (&Part, &f64)| share(part.minutes) - least;
    let over: Vec<f64> = parts.iter().zip(&least).map(over).collect();
    let short: f64 = over.iter().map(|over| (-over).max(0.0)).sum();
    let long: f64 = over.iter().map(|over| over.max(0.0)).sum();
    let wides: Vec<f64> = if narrow {
        vec![w; parts.len()]
    } else {
        let given =
            |(least, over): (&f64, &f64)| least + over.max(0.0) * (1.0 - short / long.max(1.0));
        least.iter().zip(&over).map(given).collect()
    };
    // What a video or a book is called is never cut off. It takes a second line, and where two
    // are not enough beside the number, all parts have theirs below it.
    let beside = |(part, wide): (&Part, &f64)| {
        let number = sheet.wide(&part.minutes.to_string(), Font::Big(28));
        wide - 14.0 - number - 5.0 - sheet.wide(UNIT, Font::Small) - 14.0 - 10.0
    };
    let mut rooms: Vec<f64> = parts.iter().zip(&wides).map(beside).collect();
    let tall = |(part, room): (&Part, &f64)| match &*part.under {
        "" => 0.0,
        under => sheet.tall(under, Font::Small, *room),
    };
    let fits = |(part, room): (&Part, &f64)| {
        let mut words = part.under.split(' ');
        words.all(|word| sheet.wide(word, Font::Small) <= *room)
            && tall((part, room)) <= Font::Small.line() * 2.0 + 1.0
    };
    let stacked = !parts.iter().zip(&rooms).all(fits);
    if stacked {
        rooms = wides.iter().map(|wide| wide - 28.0).collect();
    }
    let unders: Vec<f64> = parts.iter().zip(&rooms).map(tall).collect();
    let most = unders.iter().copied().fold(0.0, f64::max);
    let (least, rest) = if stacked {
        (0.0, 54.0)
    } else {
        (if narrow { 52.0 } else { 74.0 }, 36.0)
    };
    let h = f64::max(least, rest + most);
    let mut at = x;
    let places = wides.into_iter().zip(rooms.into_iter().zip(unders));
    for (part, (wide, (room, under))) in parts.into_iter().zip(places) {
        let y = sheet.y;
        let share = left / part.minutes as f64;
        let now = spent.is_some() && (0.0..1.0).contains(&share);
        sheet.on = if now { Ground::Blue } else { Ground::Panel };
        let item = sheet.put(at, y, wide, h, Shape::Tile);
        (item.name, item.act) = (part.name, Some(part.act));
        let number = part.minutes.to_string();
        let font = Font::Big(28);
        let size = sheet.wide(&number, font);
        let middle = if stacked {
            y + 8.0
        } else {
            y + (h - font.line()) / 2.0
        };
        sheet.text(at + 14.0, middle, size, &number, font, Ink::Ink);
        let unit = sheet.wide(UNIT, Font::Small);
        let foot = middle + font.line() - Font::Small.line() - 4.0;
        sheet.text(
            at + 14.0 + size + 5.0,
            foot,
            unit,
            UNIT,
            Font::Small,
            Ink::Soft,
        );
        let words = at + 14.0 + size + 5.0 + unit + 14.0;
        let (top, spot) = if stacked {
            (foot - 3.0, (at + 14.0, middle + font.line() + 2.0))
        } else {
            let top = y + (h - 20.0 - under) / 2.0;
            (top, (words, top + 20.0))
        };
        let end = at + wide - 10.0;
        sheet.text(words, top, end - words, part.title, Font::Strong, Ink::Ink);
        if !part.under.is_empty() {
            sheet.wrapped(spot.0, spot.1, room, &part.under, Font::Small, Ink::Soft);
        }
        if spent.is_some() {
            sheet.put(
                at,
                y + h - 5.0,
                wide,
                5.0,
                Shape::Bar(share.clamp(0.0, 1.0)),
            );
            left -= part.minutes as f64;
        }
        if narrow {
            sheet.y += h + SPACE;
        } else {
            at += wide + SPACE;
        }
    }
    sheet.y += if narrow { -SPACE } else { h };
    sheet.on = below;
}

/// Watch, read, solve, and say it back: together as long as one block.
fn parts(plan: &Plan, place: Place) -> Vec<Part> {
    /// A page of mathematics takes about so long, and a sitting has room for so much of it.
    const PAGE: i64 = 3;
    const READ: (i64, i64) = (15, 35);
    /// Less than this is not worth a part of its own.
    const LEAST: i64 = 5;
    const SAY: i64 = 5;
    /// What a video without a length is taken to be.
    const WATCH: i64 = 12;
    /// A lecture longer than the first is seen in parts as long as the second. Videos come second
    /// to the book and its exercises.
    const WHOLE: (i64, i64) = (20, 15);
    let subject = &plan.subjects()[place.0];
    let section = &subject.sections[place.1];
    let here = Act::Go(plan.section_page(place));
    let mut parts = Vec::new();
    let watched = crate::plan::watched(plan.record, &subject.id, plan.today.date);
    let next = || plan.video_for(place).filter(|video| video.status == "todo");
    let video = watched.or_else(next);
    let long = video.map_or(0, |video| video.minutes.unwrap_or(WATCH).max(1));
    let watch = if long > WHOLE.0 { WHOLE.1 } else { long };
    if let Some(video) = video {
        let title = plan::title(video);
        parts.push(Part {
            minutes: watch,
            title: if watched.is_some() {
                "Watched"
            } else {
                "Watch"
            },
            under: if long > watch && watched.is_none() {
                format!("Part of {title}")
            } else {
                title.into()
            },
            name: video.title.clone(),
            act: Act::Go(Page::Video(video.id)),
        });
    }
    let pages = match (section.page, subject.last_page(place.1)) {
        (Some(first), Some(last)) => last - first + 1,
        (Some(_), None) => 1,
        _ => 8,
    };
    // What earlier sittings have read is not read again, and its time goes to the exercises.
    let left = (pages * PAGE).max(READ.0) - plan.spent(place);
    let read = if left < LEAST { 0 } else { left.min(READ.1) };
    let (under, name, act) = match plan.own_book(place.0) {
        Some(book) => (
            book.short().into(),
            called(&book),
            Act::Go(Page::Book(book.key.clone())),
        ),
        None => (
            String::new(),
            format!("Read {}", plan.called(place)),
            here.clone(),
        ),
    };
    if read > 0 {
        parts.push(Part {
            minutes: read,
            title: "Read",
            under,
            name,
            act,
        });
    }
    let under = match section.set {
        0 => "Your tutor sets them".into(),
        set => format!(
            "{} of {} done",
            section.marked,
            plural(set.unsigned_abs() as usize, "exercise")
        ),
    };
    parts.push(Part {
        minutes: BLOCK - watch - read - SAY,
        title: "Solve",
        under,
        name: format!("Exercises of {}", plan.called(place)),
        act: here.clone(),
    });
    let tutor = plan.tutor(place.0);
    parts.push(Part {
        minutes: SAY,
        title: "Say it",
        under: String::new(),
        name: "Say it back to your tutor".into(),
        act: tutor.map_or(here, |(_, act)| act),
    });
    parts
}

// ---- Below the shelf ---------------------------------------------------------

/// The contents of a course's book, as it has them: chapters in columns, a square for each
/// section, and its page.
pub fn contents(sheet: &mut Sheet, plan: &Plan, subject: usize) {
    const SPACE: f64 = 28.0;
    const LEAST: f64 = 200.0;
    let chapters = plan.chapters(subject);
    let count = (1..=3)
        .rev()
        .find(|count| f64::from(*count) * (LEAST + SPACE) - SPACE <= sheet.w)
        .unwrap_or(1);
    let (x, whole, top) = (sheet.x, sheet.w, sheet.y);
    sheet.w = ((whole + SPACE) / f64::from(count) - SPACE).floor();
    // Each is put once to see how tall it is.
    let back = sheet.items.len();
    let tall: Vec<f64> = chapters
        .iter()
        .map(|chapter| {
            sheet.y = top;
            self::chapter(sheet, plan, subject, chapter);
            sheet.items.truncate(back);
            sheet.y - top + BETWEEN
        })
        .collect();
    let [first, second] = cuts(&tall, count);
    let mut bottom = top;
    sheet.y = top;
    for (index, chapter) in chapters.iter().enumerate() {
        if index > 0 && (index == first || index == second) {
            sheet.x += sheet.w + SPACE;
            sheet.y = top;
        }
        if sheet.y > top {
            sheet.y += BETWEEN;
        }
        self::chapter(sheet, plan, subject, chapter);
        bottom = bottom.max(sheet.y);
    }
    (sheet.x, sheet.w, sheet.y) = (x, whole, bottom);
}

/// Between two chapters in one column.
const BETWEEN: f64 = 20.0;

/// Where the second and the third column start, so that the longest is as short as it can be.
fn cuts(tall: &[f64], count: i32) -> [usize; 2] {
    let end = tall.len();
    let sum = |from: usize, to: usize| tall[from..to].iter().sum::<f64>();
    let one = [(end, end)].into_iter();
    let more = (1..end).flat_map(|first| (first + 1..=end).map(move |second| (first, second)));
    let all = one.chain(more.filter(|(_, second)| match count {
        1 => false,
        2 => *second == end,
        _ => true,
    }));
    let longest = |(first, second): (usize, usize)| {
        sum(0, first).max(sum(first, second)).max(sum(second, end))
    };
    let best = all.min_by(|one, other| longest(*one).total_cmp(&longest(*other)));
    best.map_or([end, end], |(first, second)| [first, second])
}

/// A chapter's name and its sections.
fn chapter(sheet: &mut Sheet, plan: &Plan, subject: usize, (name, sections): &(&str, Vec<usize>)) {
    if let Piece::Name { text, name, act } = plan.chapter_name(subject, name)
        && !text.is_empty()
    {
        let h = sheet.wrapped(sheet.x, sheet.y, sheet.w, &text, Font::Strong, Ink::Pen);
        let item = sheet.items.last_mut().expect("the chapter's name");
        (item.name, item.act) = (name, Some(act));
        sheet.y += h + 2.0;
    }
    for &section in sections {
        line(sheet, plan, (subject, section));
    }
}

fn line(sheet: &mut Sheet, plan: &Plan, place: Place) {
    let section = &plan.subjects()[place.0].sections[place.1];
    let mark = plan.mark(place);
    let font = if mark == Mark::Now {
        Font::Strong
    } else {
        Font::Body
    };
    let (x, w, y) = (sheet.x, sheet.w, sheet.y);
    let index = sheet.items.len();
    let state = if section.done { ", done" } else { "" };
    let item = sheet.put(x - 6.0, y, w + 12.0, 0.0, Shape::Row);
    item.name = format!("{}{state}", plan.called(place));
    item.act = Some(Act::Go(plan.section_page(place)));
    sheet.put(x, y + 9.0, 11.0, 11.0, Shape::Square(mark));
    let page = section.page.map(|page| format!("p. {page}"));
    let taken = page.map_or(0.0, |page| {
        sheet.right(x + w, y + 6.5, &page, Font::Small, Ink::Soft) + 10.0
    });
    let text = format!("{} {}", section.label, section.title);
    let room = w - 21.0 - taken;
    let h = sheet.wrapped(x + 21.0, y + 4.5, room, &text, font, Ink::Ink);
    sheet.items[index].at.h = h + 9.0;
    sheet.y += h + 9.0;
}

/// A coming turn as a line of a list.
pub fn turn(plan: &Plan, lead: &Lead, today: Day) -> Entry {
    let Piece::Name { name, act, .. } = plan.lead_name(lead) else {
        return Entry::default();
    };
    let tutor = if lead.tutor { ", with your tutor" } else { "" };
    let mut under = vec![plan.name(lead.subject)];
    if !tutor.is_empty() {
        under.push(Piece::Words(tutor.into()));
    }
    Entry {
        picture: plan.own_book(lead.subject).map(|book| cover(&book)),
        title: lead.line(),
        under,
        right: lead.day.map_or_else(String::new, |day| day.near(today)),
        name,
        act: Some(act),
        ..Entry::default()
    }
}

fn after(sheet: &mut Sheet, plan: &Plan) {
    let today = plan.today;
    // Until every course has begun, the check that says where to begin comes first. Once one is
    // finished, what begins is the next one on the path.
    let has = |status: &str| plan.subjects().iter().any(|row| row.status == status);
    let mut active = plan.subjects().iter().filter(|row| row.status == "active");
    let new = !has("done") && active.any(|row| row.done() == 0);
    let first = new && !today.open_checks.is_empty();
    if first {
        sheet.heading("Not taken yet");
        checks(sheet, plan, true);
    }
    if !today.then.is_empty() {
        sheet.heading("After this");
        let turns = today.then.iter();
        let turns = turns.map(|lead| turn(plan, lead, today.date)).collect();
        sheet.list(turns);
        sheet.y += 20.0;
    }
    if !first {
        checks(sheet, plan, false);
    }
}

/// The checks of no course that are still to be taken, and what they are for.
fn checks(sheet: &mut Sheet, plan: &Plan, told: bool) {
    let today = plan.today;
    if !today.open_checks.is_empty() {
        let checks = today.open_checks.iter().map(|exam| Entry {
            mark: Some(Mark::Open),
            // What it covers is on its page.
            title: exam.title.split(" (").next().unwrap_or(&exam.title).into(),
            under: told
                .then(|| words("It shows where to start each course."))
                .into_iter()
                .collect(),
            right: if told { "" } else { "Not taken" }.into(),
            name: format!("{}, not taken", exam.title),
            act: Some(Act::Go(plan.check_page(exam))),
            ..Entry::default()
        });
        sheet.list(checks.collect());
        sheet.y += 20.0;
    }
}

/// The week so far in one large number, and its days as columns: full for what was studied, an
/// outline for what is planned.
fn week(sheet: &mut Sheet, plan: &Plan) {
    #![expect(clippy::cast_precision_loss, reason = "a few minutes")]
    const TALL: f64 = 44.0;
    const STEP: f64 = 20.0;
    const WIDE: f64 = 14.0;
    let today = plan.today;
    let monday = today.date.monday();
    // The blocks that are left, as in the calendar. What was studied counts beside them.
    let running = today.clock.is_some();
    let blocks = ahead::days(plan.record, today.date, today.done, running);
    let blocks = blocks.take_while(|day| day.0 < monday.0 + 7);
    let blocks: Vec<Day> = blocks.filter(|_| today.next.is_some()).collect();
    let days: Vec<(i64, i64)> = (0..7)
        .map(|index| {
            let day = Day(monday.0 + index);
            let minutes: i64 = plan.sessions(day).map(|session| session.minutes).sum();
            let blocks = blocks.iter().filter(|block| **block == day);
            (minutes, minutes + blocks.map(|_| BLOCK).sum::<i64>())
        })
        .collect();
    let minutes: i64 = days.iter().map(|(minutes, _)| minutes).sum();
    let left = days.iter().map(|(_, planned)| planned).sum::<i64>() - minutes;
    if minutes + left == 0 {
        // As on the weekend before the first course begins.
        return;
    }
    let most = days.iter().map(|(minutes, planned)| minutes.max(planned));
    let most = most.max().copied().unwrap_or(1).max(1) as f64;
    let tile = sheet.tile(Ground::Blue, |sheet| {
        let (x, w, y) = (sheet.x, sheet.w, sheet.y);
        let bars = 7.0 * STEP - (STEP - WIDE);
        let time = duration(minutes);
        let beside = sheet.wide(&time, Font::Big(28)) <= w - bars - 12.0;
        let room = if beside { w - bars - 12.0 } else { w };
        sheet.number(x, (&time, "studied this week", None), 28, room);
        if left > 0 {
            let text = format!("{} still planned", duration(left));
            sheet.text(x, sheet.y, room, &text, Font::Body, Ink::Soft);
            sheet.y += Font::Body.line();
        }
        let y = if beside { y } else { sheet.y + 10.0 };
        for (index, (minutes, planned)) in days.iter().enumerate() {
            let at = x + w - bars + index as f64 * STEP;
            let column = |sheet: &mut Sheet, minutes: i64, shape: Shape| {
                let h = (minutes as f64 / most * TALL).max(3.0).round();
                sheet.put(at, y + TALL - h, WIDE, h, shape);
            };
            if planned > minutes {
                column(sheet, *planned, Shape::Planned);
            } else if *minutes == 0 {
                column(sheet, 0, Shape::Block(false));
            }
            if *minutes > 0 {
                column(sheet, *minutes, Shape::Block(true));
            }
            let day = Day(monday.0 + index as i64);
            let letter = &day.weekday_name()[..1];
            let ink = if day == today.date {
                Ink::Ink
            } else {
                Ink::Soft
            };
            let wide = sheet.wide(letter, Font::Small);
            let middle = at + (WIDE - wide) / 2.0;
            sheet.text(middle, y + TALL + 4.0, wide, letter, Font::Small, ink);
        }
        sheet.y = sheet.y.max(y + TALL + 4.0 + Font::Small.line());
    });
    let item = &mut sheet.items[tile];
    item.name = "This week in the calendar".into();
    item.act = Some(Act::Go(Page::Day(today.date)));
}
