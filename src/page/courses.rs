//! Courses: all of them, one, and one chapter of its book.

use std::fmt::Write as _;

use super::{
    Act, Font, Grade, Ground, Ink, Page, Rect, Shape, books, charts,
    home::{contents, go},
    plan::{self, Course, Plan, called, cover, plural, small},
    section::{check_entry, exam_entry, section_entry},
    sheet::{Entry, GAP, Piece, Sheet, words},
    videos,
};
use crate::{
    about,
    day::{Day, duration},
    plan::{Section, Step, Subject},
    record,
    shelf::Book,
};

const PHASES: [&str; 5] = [
    "First proofs",
    "Undergraduate core",
    "Upper undergraduate",
    "Graduate core",
    "Beyond the core",
];

pub fn phase(phase: i64) -> &'static str {
    let index = usize::try_from(phase - 1).ok();
    let name = index.and_then(|index| PHASES.get(index));
    name.copied().unwrap_or("More")
}

/// The phases that these courses are in, each with its own.
pub fn phases<'c>(courses: &[&'c record::Course]) -> Vec<(i64, Vec<&'c record::Course>)> {
    let mut phases: Vec<(i64, Vec<&record::Course>)> = Vec::new();
    for course in courses {
        match phases.iter_mut().find(|(phase, _)| *phase == course.phase) {
            Some((_, own)) => own.push(course),
            None => phases.push((course.phase, vec![course])),
        }
    }
    phases.sort_by_key(|(phase, _)| *phase);
    phases
}

// ---- All of them -------------------------------------------------------------

pub fn all(sheet: &mut Sheet, plan: &Plan) {
    #![expect(clippy::cast_precision_loss, reason = "a few courses")]
    const LEAST: f64 = 400.0;
    const SPACE: f64 = 12.0;
    let courses = plan.in_turn();
    if !courses.is_empty() {
        sheet.heading("Your courses");
    }
    let wide = |count: usize| (sheet.w + SPACE) / count as f64 - SPACE;
    let count = (1..=courses.len())
        .rev()
        .find(|&count| wide(count) >= LEAST);
    // Four stand as two and two, not as three and one.
    let least = match count.unwrap_or(1) {
        count @ 3.. if courses.len() % count == 1 => wide(count - 1),
        _ => LEAST,
    };
    sheet.grid(&courses, least, (SPACE, SPACE), |sheet, &subject| {
        progress(sheet, plan, subject)
    });
    let studied = |row: &&record::Course| match plan.page_of(&row.id) {
        Page::Course(id) => !plan.subjects().iter().any(|subject| subject.id == id),
        _ => false,
    };
    let later: Vec<_> = plan.record.courses.iter().filter(studied).collect();
    for (number, courses) in phases(&later) {
        sheet.y += GAP;
        sheet.heading(&format!("{number}. {}", phase(number)));
        let entries: Vec<_> = courses.iter().map(|row| course_entry(plan, row)).collect();
        sheet.grid(&entries, 290.0, (24.0, 0.0), |sheet, entry| {
            sheet.list(vec![entry.clone()]);
        });
    }
    sheet.y += GAP;
    so_far(sheet, plan);
}

/// Everything that was studied, and the last half year day by day.
fn so_far(sheet: &mut Sheet, plan: &Plan) {
    let today = plan.today;
    let count = |of: fn(&Subject) -> usize| plan.subjects().iter().map(of).sum::<usize>();
    let (done, sections) = (
        count(Subject::done),
        count(|subject| subject.sections.len()),
    );
    let minutes: i64 = today.sittings.iter().map(|sitting| sitting.minutes).sum();
    let gap = if sheet.narrow() { 24.0 } else { 44.0 };
    sheet.heading("So far");
    sheet.columns(&[1.0, 1.0], gap, 260.0, |sheet, index| {
        if index > 0 {
            charts::days(sheet, today);
            return;
        }
        let caption = format!("of {sections} sections done");
        let (done, minutes) = (done.to_string(), duration(minutes));
        let calendar = (
            format!("{minutes} studied, in the calendar"),
            Act::Go(Page::Day(today.date)),
        );
        let all = vec![
            (&*done, &*caption, None),
            (&*minutes, "studied", Some(calendar)),
        ];
        sheet.numbers(all, 28);
    });
}

/// A course that is not studied yet, as a line.
pub fn course_entry(plan: &Plan, row: &record::Course) -> Entry {
    let book = plan.books().iter();
    let book = book
        .filter(|book| book.course == row.id)
        .find(|book| book.plan);
    let state = match row.status.as_str() {
        "next" => "Next",
        "done" => "Done",
        _ => "",
    };
    Entry {
        picture: book.map(cover),
        title: row.title.clone(),
        under: book
            .map(|book| plan::book_name(book, &row.title))
            .into_iter()
            .collect(),
        right: state.into(),
        name: row.title.clone(),
        act: Some(Act::Go(plan.page_of(&row.id))),
        ..Entry::default()
    }
}

/// A studied course on a tile: its book, where it stands and how far it is.
fn progress(sheet: &mut Sheet, plan: &Plan, at: usize) {
    let subject = &plan.subjects()[at];
    let go = Act::Go(Page::Course(subject.id.clone()));
    let index = sheet.tile(Ground::Panel, |sheet| {
        let (x, w, top) = (sheet.x, sheet.w, sheet.y);
        let book = plan.own_book(at);
        if let Some(book) = &book {
            let place = Rect {
                x,
                y: top,
                w: 66.0,
                h: 99.0,
            };
            let act = Act::Go(Page::Book(book.key.clone()));
            sheet.picture(place, cover(book), called(book), Some(act));
            (sheet.x, sheet.w) = (x + 84.0, w - 84.0);
        }
        // The tile itself is called by the name.
        let font = sheet.fit(&subject.name, sheet.w, 30, 1);
        sheet.y += sheet.wrapped(sheet.x, sheet.y, sheet.w, &subject.name, font, Ink::Ink);
        sheet.text(
            sheet.x,
            sheet.y,
            sheet.w,
            &sections_done(subject),
            Font::Body,
            Ink::Soft,
        );
        sheet.y += 26.0;
        let here = match subject.step(plan.today.date, 0) {
            _ if subject.rests().is_some() => None,
            Step::Check(chapter) => Some((" the check of", plan.check_name(at, &chapter))),
            _ => subject.now().map(|now| ("", plan.section_name((at, now)))),
        };
        if let Some((what, name)) = here {
            let first = plan.today.next.as_ref();
            let first = first.is_some_and(|lead| lead.subject == at);
            let here = if first { "Now" } else { "At" };
            sheet.flow(vec![words(format!("{here}{what}")), name], Font::Body);
        }
        if let Some((day, _)) = plan.finished(at) {
            sheet.flow(vec![words("Finished"), day_name(plan, day)], Font::Body);
        } else if let Some(rests) = subject.rests() {
            sheet.paragraph(rests, Font::Body, Ink::Ink);
        }
        sheet.y += 10.0;
        let strip = plan.strip(at);
        sheet.y += sheet.strip(sheet.x, sheet.y, sheet.w, &strip);
        (sheet.x, sheet.w) = (x, w);
        if book.is_some() {
            sheet.y = sheet.y.max(top + 99.0);
        }
    });
    let item = &mut sheet.items[index];
    (item.name, item.act) = (subject.name.clone(), Some(go));
}

// ---- One ---------------------------------------------------------------------

pub fn course(sheet: &mut Sheet, plan: &Plan, id: &str) {
    let Some(course) = plan.course(id) else {
        return;
    };
    let list = course.row.map_or(id, |row| &row.id);
    let books: Vec<&Book> = {
        let books = plan.books().iter();
        books
            .filter(|book| book.course == list || course.subject.is_some() && book.key == id)
            .collect()
    };
    head(sheet, plan, &course, &books);
    let (series, books): (Vec<&Book>, Vec<&Book>) =
        books.into_iter().partition(|book| book.lectures());
    let (chosen, more): (Vec<&Book>, Vec<&Book>) =
        books.into_iter().partition(|book| book.plan || book.chosen);
    let single = course.subject.map(|at| &*plan.subjects()[at].id);
    let single = single.map_or_else(Vec::new, |id| plan.videos_of(id));
    let videos = |sheet: &mut Sheet| {
        let films = videos::films(&single, &series);
        if !films.is_empty() {
            sheet.y += GAP;
            sheet.heading("Videos");
            videos::grid(sheet, plan, &films);
        }
    };
    let Some(at) = course.subject else {
        let heading = if chosen.len() == 1 {
            "Its book"
        } else {
            "Its books"
        };
        books::entries(sheet, heading, &chosen);
        videos(sheet);
        if !(chosen.is_empty() && series.is_empty()) && !more.is_empty() {
            sheet.y += GAP;
        }
        books::entries(sheet, "Other books for it", &more);
        return;
    };
    let subject = &plan.subjects()[at];
    let gap = if sheet.narrow() { 24.0 } else { 44.0 };
    sheet.columns(&[1.9, 1.0], gap, 260.0, |sheet, index| match index {
        0 => contents(sheet, plan, at),
        _ => {
            if !chosen.is_empty() {
                sheet.heading(if chosen.len() == 1 { "Book" } else { "Books" });
                sheet.list(chosen.iter().map(|book| books::entry(book)).collect());
                sheet.y += 20.0;
            }
            checks(sheet, plan, at);
            skills(sheet, subject);
        }
    });
    results(sheet, plan, at);
    videos(sheet);
    if !more.is_empty() {
        sheet.y += GAP;
        books::entries(sheet, "Other books for it", &more);
    }
}

/// What a course is about, where the reader is in it, and the way to go on.
fn head(sheet: &mut Sheet, plan: &Plan, course: &Course, books: &[&Book]) {
    let own = course.subject.and_then(|at| plan.own_book(at));
    let main = || {
        books
            .iter()
            .find(|book| book.plan)
            .map(|book| (*book).clone())
    };
    let picture = own.or_else(main).map(|book| {
        let act = Act::Go(Page::Book(book.key.clone()));
        (cover(&book), called(&book), Some(act))
    });
    sheet.header(Ground::Blue, picture, |sheet| {
        sheet.title(course.name, course.name, 50, None);
        sheet.y += 4.0;
        if let Some(at) = course.subject {
            let subject = &plan.subjects()[at];
            sheet.paragraph(&sections_done(subject), Font::Body, Ink::Soft);
            sheet.y += 14.0;
            let here = where_at(sheet, plan, at);
            if let (false, Some((day, exam))) = (here, plan.finished(at)) {
                let result = exam.result().to_lowercase();
                let line = vec![
                    words("Finished"),
                    day_name(plan, day),
                    words("."),
                    Piece::Name {
                        text: exam.title.clone(),
                        name: exam.title.clone(),
                        act: Act::Go(plan.check_page(exam)),
                    },
                    words(format!(": {result}.")),
                ];
                sheet.flow(line, Font::Body);
            } else if !here && !subject.sections.is_empty() {
                let next = match subject.status.as_str() {
                    "done" => "Finished.",
                    _ => "Every section is done. The final assessment comes next.",
                };
                sheet.paragraph(next, Font::Body, Ink::Soft);
            }
            if let (true, Some(rests)) = (here, subject.rests()) {
                sheet.y += 14.0;
                let text = format!("{rests}. The Planning tutor can give it turns.");
                sheet.paragraph(&text, Font::Body, Ink::Ink);
            }
            sheet.y += 14.0;
            go(sheet, plan, at, None, None);
        }
        if let Some(row) = course.row {
            words_on(sheet, plan, row, course.subject.is_some());
        }
    });
}

/// `3 of 16 sections done`.
fn sections_done(subject: &Subject) -> String {
    match subject.sections.len() {
        0 => "No sections yet".into(),
        all => format!("{} of {} done", subject.done(), plural(all, "section")),
    }
}

fn day_name(plan: &Plan, day: Day) -> Piece {
    Piece::Name {
        text: small(&day.near(plan.today.date)),
        name: day.long(),
        act: Act::Go(Page::Day(day)),
    }
}

/// The check or the section a course has come to, and its pages; nothing at its end.
fn where_at(sheet: &mut Sheet, plan: &Plan, at: usize) -> bool {
    let subject = &plan.subjects()[at];
    if subject.status == "done" {
        return false;
    }
    let (before, place, pages) = match (subject.step(plan.today.date, 0), subject.now()) {
        (Step::Check(chapter), _) => ("Check: ", plan.check_name(at, &chapter), Vec::new()),
        (_, Some(now)) => ("", plan.section_name((at, now)), plan.pages((at, now))),
        _ => return false,
    };
    if let Piece::Name { text, name, act } = place {
        sheet.title(&format!("{before}{text}"), &name, 30, Some(act));
    }
    if !pages.is_empty() {
        sheet.y += 4.0;
        sheet.flow(pages, Font::Body);
    }
    true
}

/// What a course is about, where it belongs, and which courses come before and after it.
fn words_on(sheet: &mut Sheet, plan: &Plan, row: &record::Course, studied: bool) {
    if studied {
        sheet.y += 14.0;
    }
    if let Some(words) = about::words(&row.id) {
        let font = if studied { Font::Body } else { Font::Serif(18) };
        sheet.paragraph(words, font, Ink::Ink);
        sheet.y += if studied { 6.0 } else { 12.0 };
    }
    if !row.note.is_empty() {
        sheet.paragraph(&row.note, Font::Body, Ink::Ink);
        sheet.y += 6.0;
    }
    let others = [
        ("Builds on", about::needs(&row.id)),
        ("Leads to", about::opens(&row.id)),
    ];
    for (what, ids) in others {
        let courses = plan.record.courses.iter();
        let names = courses.filter(|other| ids.contains(&&*other.id));
        let mut line = vec![words(what)];
        for (index, other) in names.enumerate() {
            if index > 0 {
                line.push(words(","));
            }
            line.push(Piece::Name {
                text: other.title.clone(),
                name: other.title.clone(),
                act: Act::Go(plan.page_of(&other.id)),
            });
        }
        if line.len() > 1 {
            line.push(words("."));
            sheet.flow(line, Font::Body);
            sheet.y += 4.0;
        }
    }
    let mut facts = String::from(".");
    if !row.strand.is_empty() {
        _ = write!(facts, " Part of {}.", row.strand.replace('-', " "));
    }
    if !row.harvard.is_empty() {
        _ = write!(facts, " At Harvard: {}.", row.harvard);
    }
    let phase = format!("Phase {}, {}", row.phase, phase(row.phase).to_lowercase());
    let phase = Piece::Name {
        name: phase.clone(),
        text: phase,
        act: Act::Go(Page::Courses),
    };
    sheet.flow(vec![phase, words(facts)], Font::Body);
}

/// The checks that were taken or can be taken, and the ones with a day.
fn checks(sheet: &mut Sheet, plan: &Plan, at: usize) {
    let subject = &plan.subjects()[at];
    let chapters = plan.chapters(at).into_iter();
    let chapters = chapters
        .filter(|(name, _)| !name.is_empty())
        .filter(|(name, _)| {
            let taken = subject
                .exams
                .iter()
                .any(|exam| exam.kind == "chapter" && exam.chapter.as_deref() == Some(name));
            taken || subject.check_opens(name).is_some()
        });
    let mut entries: Vec<Entry> = chapters
        .map(|(name, _)| check_entry(plan, at, name))
        .collect();
    let rest = subject.exams.iter();
    for (at, exam) in rest.enumerate() {
        // Of several attempts the last one counts.
        let later = subject.exams[at + 1..].iter().any(|other| other.same(exam));
        if later || matches!(plan.check_page(exam), Page::Check(key) if key.contains('/')) {
            continue;
        }
        entries.push(exam_entry(plan, exam));
    }
    if !entries.is_empty() {
        sheet.heading("Checks");
        sheet.list(entries);
        sheet.y += 20.0;
    }
}

fn skills(sheet: &mut Sheet, subject: &Subject) {
    #![expect(clippy::cast_precision_loss, reason = "five steps")]
    const STEP: f64 = 15.0;
    if subject.skills.is_empty() {
        return;
    }
    sheet.heading("Skills, as your tutor sees them");
    for (skill, level) in &subject.skills {
        let (x, y) = (sheet.x + sheet.w - 5.0 * STEP + 3.0, sheet.y);
        let room = sheet.w - 5.0 * STEP - 10.0;
        let h = sheet.wrapped(sheet.x, y + 4.0, room, skill, Font::Body, Ink::Ink);
        let item = sheet.items.last_mut().expect("the skill was just put down");
        item.name = format!("{skill}, level {level} of 5");
        for index in 0..5 {
            let there = index < *level;
            let x = x + index as f64 * STEP;
            sheet.put(x, y + 10.0, STEP - 3.0, 8.0, Shape::Block(there));
        }
        sheet.y += h + 8.0;
    }
}

/// The sections that have exercises of a kind, by their labels.
fn where_from(plan: &Plan, at: usize, word: &str, count: fn(&Section) -> i64) -> Vec<Piece> {
    let sections = plan.subjects()[at].sections.iter().enumerate();
    let mut line = Vec::new();
    for (index, section) in sections.filter(|(_, section)| count(section) > 0) {
        if !line.is_empty() {
            line.push(words(","));
        }
        line.push(Piece::Name {
            text: section.label.clone(),
            name: format!("{}, {} {word}", plan.called((at, index)), count(section)),
            act: Act::Go(plan.section_page((at, index))),
        });
    }
    line
}

/// How long it was studied, week by week, and how its exercises went.
fn results(sheet: &mut Sheet, plan: &Plan, at: usize) {
    let subject = &plan.subjects()[at];
    let count = |of: fn(&Section) -> i64| subject.sections.iter().map(of).sum::<i64>();
    let (set, marked) = (
        count(|section| section.set),
        count(|section| section.marked),
    );
    let (time, practice) = (subject.sessions > 0, marked > 0);
    if !time && !practice {
        return;
    }
    sheet.y += GAP;
    let weeks = |sheet: &mut Sheet| {
        let caption = format!("in {}", plural(subject.sessions, "session"));
        let time = duration(subject.minutes);
        let mut days = plan.today.sittings.iter();
        let last = days.rfind(|sitting| sitting.subject == Some(at));
        let calendar = last.map(|last| {
            let name = format!("{time} {caption}, in the calendar");
            (name, Act::Go(Page::Day(last.day)))
        });
        sheet.number(sheet.x, (&time, &caption, calendar), 34, sheet.w);
        sheet.y += 14.0;
        charts::weeks(sheet, plan.today, at);
    };
    let (unaided, hints) = (
        count(|section| section.unaided),
        count(|section| section.hints),
    );
    let grades = [
        (Grade::Unaided, unaided, "unaided"),
        (Grade::Hint, hints, "with a hint"),
        (Grade::Unsolved, count(Section::unsolved), "unsolved"),
        (Grade::ToDo, set - marked, "to do"),
    ];
    let exercises = |sheet: &mut Sheet| {
        let caption = format!("of {set} exercises solved unaided");
        let unaided = unaided.to_string();
        sheet.number(sheet.x, (&unaided, &caption, None), 34, sheet.w);
        sheet.y += 14.0;
        charts::split(sheet, &grades);
        sheet.y += 10.0;
        for (grade, count, word) in grades.iter().filter(|(_, count, _)| *count > 0) {
            let (x, y) = (sheet.x, sheet.y);
            sheet.put(x, y + 4.5, 11.0, 11.0, Shape::Grade(*grade));
            let text = format!("{count} {word}");
            let w = sheet.w;
            (sheet.x, sheet.w) = (x + 19.0, w - 19.0);
            let of: Option<fn(&Section) -> i64> = match grade {
                Grade::Unaided => None,
                Grade::Hint => Some(|section| section.hints),
                Grade::Unsolved => Some(Section::unsolved),
                Grade::ToDo => Some(|section| section.set - section.marked),
            };
            let mut line = vec![words(text)];
            if let Some(of) = of {
                let sections = where_from(plan, at, word, of);
                let s = if sections.len() == 1 { "" } else { "s" };
                line = vec![words(format!("{count} {word}, in section{s}"))];
                line.extend(sections);
            }
            sheet.flow(line, Font::Body);
            (sheet.x, sheet.w) = (x, w);
            sheet.y += 2.0;
        }
    };
    let both = time && practice;
    let parts: &[f64] = if both { &[1.0, 1.0] } else { &[1.0] };
    let mut tiles = Vec::new();
    let top = sheet.y;
    sheet.columns(parts, 12.0, 240.0, |sheet, index| {
        tiles.push(if time && index == 0 {
            sheet.tile(Ground::Panel, weeks)
        } else {
            sheet.tile(Ground::Panel, exercises)
        });
    });
    // Tiles side by side end together.
    for tile in tiles {
        if sheet.items[tile].at.y <= top {
            let bottom = sheet.y - top;
            let beside = both && sheet.items[tile].at.w < sheet.w;
            if beside {
                sheet.items[tile].at.h = bottom;
            }
        }
    }
}

// ---- A chapter ---------------------------------------------------------------

pub fn chapter(sheet: &mut Sheet, plan: &Plan, id: &str, name: &str) {
    let Some((at, sections)) = plan.chapter(id, name) else {
        return;
    };
    let subject = &plan.subjects()[at];
    let picture = plan.own_book(at).map(|book| {
        let act = Act::Go(Page::Book(book.key.clone()));
        (cover(&book), called(&book), Some(act))
    });
    let done = sections
        .iter()
        .filter(|index| subject.sections[**index].done);
    let done = done.count();
    sheet.header(Ground::Blue, picture, |sheet| {
        let size = sheet.title(name, name, 42, None);
        sheet.y += 6.0;
        let pages = plan.span(at, &sections);
        let mut line = Vec::new();
        if let Some(book) = plan.book_name(at) {
            line.push(words(if pages.is_empty() {
                "From"
            } else {
                "A chapter of"
            }));
            line.push(book);
            line.push(words(", for"));
        } else {
            line.push(words("A chapter of"));
        }
        line.push(plan.name(at));
        sheet.flow(line, Font::Body);
        sheet.y += 14.0;
        let (done, caption) = (
            done.to_string(),
            format!("of {} done", plural(sections.len(), "section")),
        );
        let of = match pages.contains(' ') {
            true => "pages",
            false => "first page",
        };
        // The book opens where the chapter begins.
        let paged = |index: &&usize| subject.sections[**index].page.is_some();
        let first = sections.iter().find(paged);
        let reading = first.and_then(|index| plan.reading((at, *index)));
        let reading = reading.map(|(_, act)| (format!("Pages {pages}: {name}"), act));
        let mut numbers = vec![(&*pages, of, reading), (&*done, &*caption, None)];
        numbers.retain(|(number, ..)| !number.is_empty());
        sheet.numbers(numbers, size);
    });
    let gap = if sheet.narrow() { 24.0 } else { 44.0 };
    sheet.columns(&[1.9, 1.0], gap, 260.0, |sheet, index| {
        if index == 0 {
            sheet.heading("Sections");
            let entries = sections.iter();
            let entries = entries.map(|index| section_entry(plan, (at, *index), false));
            sheet.list(entries.collect());
            return;
        }
        sheet.heading("Check");
        sheet.list(vec![check_entry(plan, at, name)]);
        let own = |video: &&record::Video| {
            let mut sections = sections.iter();
            sections.any(|index| video.section == Some(subject.sections[*index].id))
        };
        let videos = plan.record.videos.iter().filter(own);
        let videos: Vec<Entry> = videos.map(videos::entry).collect();
        if !videos.is_empty() {
            sheet.y += 20.0;
            sheet.heading("Videos");
            sheet.list(videos);
        }
    });
}
