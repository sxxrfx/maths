//! A section, one of its exercises, and a check.

use super::{
    Act, Font, Grade, Ground, Ink, Mark, Page, Shape,
    home::go,
    plan::{Plan, called, cover, plural, small},
    run,
    sheet::{Entry, GAP, Piece, Sheet, words},
    videos,
};
use crate::{
    day::duration,
    plan::{self, Place, Step},
    record::{Exam, Exercise, Video},
};

/// A section as a line: how it stands, its name and its page.
pub fn section_entry(plan: &Plan, place: Place, course: bool) -> Entry {
    let section = &plan.subjects()[place.0].sections[place.1];
    let mark = plan.mark(place);
    let state = if section.done { ", done" } else { "" };
    Entry {
        mark: Some(mark),
        label: section.label.clone(),
        title: section.title.clone(),
        strong: mark == Mark::Now,
        under: course.then(|| plan.name(place.0)).into_iter().collect(),
        right: section
            .page
            .map_or_else(String::new, |page| format!("p. {page}")),
        name: format!("{}{state}", plan.called(place)),
        act: Some(Act::Go(plan.section_page(place))),
        ..Entry::default()
    }
}

/// The check on a chapter as a line.
pub fn check_entry(plan: &Plan, subject: usize, chapter: &str) -> Entry {
    let state = plan.state(subject, chapter);
    let title = format!("Check: {chapter}");
    let id = &plan.subjects()[subject].id;
    Entry {
        mark: Some(if state.passed { Mark::Done } else { Mark::Open }),
        name: format!("{title}, {}", state.words.to_lowercase()),
        title,
        right: state.words,
        act: Some(Act::Go(Page::Check(format!("{id}/{chapter}")))),
        ..Entry::default()
    }
}

/// A check that is on no chapter as a line.
pub fn exam_entry(plan: &Plan, exam: &Exam) -> Entry {
    let state = result(exam);
    let passed = exam.status == "passed";
    Entry {
        mark: Some(if passed { Mark::Done } else { Mark::Open }),
        title: exam.title.clone(),
        name: format!("{}, {}", exam.title, state.to_lowercase()),
        right: state,
        act: Some(Act::Go(plan.check_page(exam))),
        ..Entry::default()
    }
}

/// What a check is called: by its chapter, whatever its own title is.
pub fn exam_title(exam: &Exam) -> String {
    let chapter = exam.chapter.as_ref().filter(|_| exam.kind == "chapter");
    chapter.map_or_else(|| exam.title.clone(), |chapter| format!("Check: {chapter}"))
}

/// `Passed, 4/5`.
pub fn result(exam: &Exam) -> String {
    let word = match exam.status.as_str() {
        "passed" => "Passed",
        "failed" => "Not passed",
        _ => return "Not taken".into(),
    };
    let score = exam.score.as_ref().filter(|score| !score.is_empty());
    score.map_or_else(|| word.into(), |score| format!("{word}, {score}"))
}

// ---- A section ---------------------------------------------------------------

pub fn section(sheet: &mut Sheet, plan: &Plan, id: &str, label: &str) {
    let Some(place) = plan::place(plan.subjects(), id, label) else {
        return;
    };
    let subject = &plan.subjects()[place.0];
    let section = &subject.sections[place.1];
    let picture = plan.own_book(place.0).map(|book| {
        let act = Act::Go(Page::Book(book.key.clone()));
        (cover(&book), called(&book), Some(act))
    });
    sheet.header(Ground::Blue, picture, |sheet| {
        let title = format!("{} {}", section.label, section.title);
        sheet.title(&title, &plan.called(place), 42, None);
        sheet.y += 6.0;
        let mut line = Vec::new();
        if let Some(book) = plan.book_name(place.0) {
            line.extend([words("In"), book]);
        }
        if !section.chapter.is_empty() {
            line.push(words(if line.is_empty() {
                "In chapter"
            } else {
                ", chapter"
            }));
            line.push(plan.chapter_name(place.0, &section.chapter));
        }
        line.push(words(if line.is_empty() { "For" } else { ", for" }));
        line.push(plan.name(place.0));
        sheet.flow(line, Font::Body);
        sheet.y += 14.0;
        let pages = match (section.page, subject.last_page(place.1)) {
            (Some(first), Some(last)) => Some((format!("{first} to {last}"), "pages")),
            (Some(first), None) => Some((first.to_string(), "first page")),
            (None, _) => None,
        };
        let solved = (section.set > 0).then(|| {
            let set = usize::try_from(section.set).unwrap_or(0);
            let caption = format!("of {} unaided", plural(set, "exercise"));
            (section.unaided.to_string(), caption)
        });
        let pages = pages.iter().map(|(text, of)| (&**text, *of));
        let solved = solved.iter().map(|(text, of)| (&**text, &**of));
        let numbers: Vec<_> = pages.chain(solved).collect();
        if !numbers.is_empty() {
            sheet.numbers(&numbers, 44);
        }
        if let Some(day) = section.done_on.filter(|_| section.done) {
            let (x, w) = (sheet.x, sheet.wide("Done", Font::Strong));
            sheet.y += 14.0;
            let item = sheet.text(x, sheet.y, w, "Done", Font::Strong, Ink::Ink);
            item.name = "Done".into();
            let text = small(&day.near(plan.today.date));
            let act = Act::Go(Page::Day(day));
            sheet.link(x + w + 5.0, sheet.y, &text, &day.long(), act);
            sheet.y += 20.0;
        }
        sheet.y += 14.0;
        let (text, what) = if section.done {
            ("Mark as not done", "todo")
        } else {
            ("Mark as done", "done")
        };
        let more = run(&["unit", what, id, label]);
        let step = Step::Section(place.1);
        go(sheet, plan, place.0, Some(&step), Some((text, more)));
    });
    let gap = if sheet.narrow() { 24.0 } else { 44.0 };
    let own: Vec<_> = own(plan, section.id);
    // The next one of the course is for what is still to be read.
    let wanted = |video: &&Video| !section.done || video.section == Some(section.id);
    let video = |sheet: &mut Sheet| {
        let Some(video) = plan.video_for(place).filter(wanted) else {
            return;
        };
        sheet.heading(if video.section == Some(section.id) {
            "Its video"
        } else {
            "Next video of the course"
        });
        let w = sheet.w;
        sheet.w = w.min(560.0);
        videos::card(sheet, video);
        sheet.w = w;
        sheet.y += 20.0;
    };
    sheet.columns(&[1.9, 1.0], gap, 260.0, |sheet, index| {
        if index == 0 {
            // Before there are exercises, the video is what to begin with.
            if own.is_empty() {
                video(sheet);
            }
            sheet.heading("Exercises");
            if own.is_empty() {
                let text = if section.done {
                    "None were set."
                } else {
                    "Your tutor sets them when you get here."
                };
                sheet.paragraph(text, Font::Body, Ink::Soft);
            }
            cells(sheet, (id, label), &own, None, section.done);
            sittings(sheet, plan, section.id);
            return;
        }
        if !own.is_empty() {
            video(sheet);
        }
        let needs = plan::needs(plan.subjects(), place);
        let opens = plan::opens(plan.subjects(), place);
        for (heading, places) in [("Builds on", needs), ("Leads to", opens)] {
            if !places.is_empty() {
                sheet.heading(heading);
                let lines = places.into_iter();
                let lines = lines.map(|other| section_entry(plan, other, other.0 != place.0));
                sheet.list(lines.collect());
                sheet.y += 20.0;
            }
        }
    });
}

/// The days a section was studied on.
fn sittings(sheet: &mut Sheet, plan: &Plan, section: i64) {
    let today = plan.today.date;
    let own = plan.record.sessions.iter();
    let own = own.filter(|session| session.section == Some(section));
    let entries: Vec<Entry> = own
        .map(|session| {
            let note = Some(session.note.trim()).filter(|note| !note.is_empty());
            Entry {
                title: session.day.near(today),
                under: note.map(words).into_iter().collect(),
                right: duration(session.minutes),
                name: format!("{}, {}", session.day.long(), duration(session.minutes)),
                act: Some(Act::Go(Page::Day(session.day))),
                ..Entry::default()
            }
        })
        .collect();
    if !entries.is_empty() {
        sheet.y += GAP;
        sheet.heading("Studied on");
        sheet.list(entries);
    }
}

// ---- Exercises ---------------------------------------------------------------

fn own<'a>(plan: &Plan<'a>, section: i64) -> Vec<&'a Exercise> {
    let all = plan.record.exercises.iter();
    all.filter(|exercise| exercise.section == section).collect()
}

fn grade(exercise: &Exercise) -> (Grade, &'static str) {
    match exercise.result.as_str() {
        "unaided" => (Grade::Unaided, "Solved unaided"),
        "hint" => (Grade::Hint, "Solved with a hint"),
        "unsolved" => (Grade::Unsolved, "Not solved"),
        _ => (Grade::ToDo, "To do"),
    }
}

/// The exercises of a section, the easy ones first, each in a cell with how it went. The first
/// that is still to do is marked as what to do now, unless the section is `done`.
fn cells(sheet: &mut Sheet, ids: (&str, &str), own: &[&Exercise], here: Option<&str>, done: bool) {
    let level = |exercise: &Exercise| match exercise.difficulty.as_str() {
        "hard" => "Hard",
        "medium" => "Medium",
        _ => "Routine",
    };
    let groups = ["Routine", "Medium", "Hard"].map(|name| {
        let own = own.iter().filter(|exercise| level(exercise) == name);
        (name, own.copied().collect::<Vec<_>>())
    });
    let mut all = groups.iter().flat_map(|(_, own)| own);
    let now = all.find(|exercise| !done && grade(exercise).0 == Grade::ToDo);
    let now = now.map(|exercise| &*exercise.label);
    let several = groups.iter().filter(|(_, own)| !own.is_empty()).count() > 1;
    let mut first = true;
    for (name, own) in groups.iter().filter(|(_, own)| !own.is_empty()) {
        if !std::mem::take(&mut first) {
            sheet.y += 14.0;
        }
        if several {
            sheet.paragraph(name, Font::Small, Ink::Soft);
            sheet.y += 4.0;
        }
        row(sheet, ids, own, (here, now));
    }
    legend(sheet, own);
}

/// What the shapes say that are neither solved nor still to do.
fn legend(sheet: &mut Sheet, own: &[&Exercise]) {
    let (x, mut next) = (sheet.x, sheet.x);
    for (shape, word) in [
        (Grade::Hint, "Solved with a hint"),
        (Grade::Unsolved, "Not solved"),
    ] {
        if !own.iter().any(|exercise| grade(exercise).0 == shape) {
            continue;
        }
        let y = sheet.y + 14.0;
        sheet.put(next, y + 3.5, 11.0, 11.0, Shape::Grade(shape));
        let w = sheet.wide(word, Font::Small);
        sheet
            .text(next + 19.0, y, w, word, Font::Small, Ink::Soft)
            .name = word.into();
        next += 19.0 + w + 20.0;
    }
    if next > x {
        sheet.y += 14.0 + Font::Small.line();
    }
}

fn row(
    sheet: &mut Sheet,
    (id, label): (&str, &str),
    own: &[&Exercise],
    (here, now): (Option<&str>, Option<&str>),
) {
    sheet.grid(own, 64.0, (6.0, 6.0), |sheet, exercise| {
        let (x, y, w) = (sheet.x, sheet.y, sheet.w);
        let (grade, state) = grade(exercise);
        let page = Page::Exercise(id.into(), label.into(), exercise.label.clone());
        sheet.on = Ground::Panel;
        let item = sheet.put(x, y, w, 38.0, Shape::Tile);
        item.name = format!(
            "Exercise {}, {}, {}",
            exercise.label,
            exercise.difficulty,
            state.to_lowercase()
        );
        item.act = Some(Act::Go(page));
        let shape = if now == Some(&*exercise.label) {
            Shape::Square(Mark::Now)
        } else {
            Shape::Grade(grade)
        };
        sheet.put(x + 10.0, y + 13.5, 11.0, 11.0, shape);
        let ink = if grade == Grade::ToDo {
            Ink::Ink
        } else {
            Ink::Soft
        };
        let room = w - 36.0;
        sheet.text(x + 29.0, y + 9.0, room, &exercise.label, Font::Body, ink);
        if here == Some(&*exercise.label) {
            sheet.put(x, y, w, 38.0, Shape::Ring);
        }
        sheet.on = Ground::Paper;
        sheet.y += 38.0;
    });
}

pub fn exercise(sheet: &mut Sheet, plan: &Plan, id: &str, label: &str, exercise: &str) {
    let Some(place) = plan::place(plan.subjects(), id, label) else {
        return;
    };
    let subject = &plan.subjects()[place.0];
    let own = own(plan, subject.sections[place.1].id);
    let Some(shown) = own.iter().find(|row| row.label == exercise) else {
        return;
    };
    let picture = plan.own_book(place.0).map(|book| {
        let act = Act::Go(Page::Book(book.key.clone()));
        (cover(&book), called(&book), Some(act))
    });
    let (grade, state) = grade(shown);
    sheet.header(Ground::Blue, picture, |sheet| {
        let title = format!("Exercise {exercise}");
        sheet.title(&title, &title, 42, None);
        sheet.y += 6.0;
        let hard = match shown.difficulty.as_str() {
            "hard" => "A hard one",
            "medium" => "A medium one",
            _ => "A routine one",
        };
        let line = vec![
            words(format!("{hard} of")),
            plan.section_name(place),
            words(", for"),
            plan.name(place.0),
        ];
        sheet.flow(line, Font::Body);
        sheet.flow(plan.pages(place), Font::Body);
        sheet.y += 18.0;
        let (x, y) = (sheet.x, sheet.y);
        sheet.put(x, y + 3.0, 16.0, 16.0, Shape::Grade(grade));
        sheet
            .text(
                x + 26.0,
                y,
                sheet.w - 26.0,
                state,
                Font::Serif(22),
                Ink::Ink,
            )
            .name = state.into();
        sheet.y = y + 24.0 + 18.0;
        let mut at = x;
        for (text, word) in [
            ("Solved unaided", "unaided"),
            ("Solved with a hint", "hint"),
            ("Not solved", "unsolved"),
            ("To do again", "assigned"),
        ] {
            if shown.result != word {
                let act = run(&["exercise", "mark", id, label, exercise, word]);
                at = sheet.button(at, text, false, act);
            }
        }
        sheet.y += 38.0;
    });
    sheet.heading("Exercises of the section");
    let done = subject.sections[place.1].done;
    cells(sheet, (id, label), &own, Some(exercise), done);
}

// ---- A check -----------------------------------------------------------------

pub fn check(sheet: &mut Sheet, plan: &Plan, key: &str) {
    let Some((chapter, exams)) = plan.check(key) else {
        return;
    };
    let exam = exams.last().copied();
    let subject = chapter.map(|(at, _)| at).or_else(|| {
        let id = exam?.subject.as_ref()?;
        plan.subjects().iter().position(|row| row.id == *id)
    });
    let picture = subject.and_then(|at| plan.own_book(at)).map(|book| {
        let act = Act::Go(Page::Book(book.key.clone()));
        (cover(&book), called(&book), Some(act))
    });
    let title = match (chapter, exam) {
        (Some((_, chapter)), _) => format!("Check: {chapter}"),
        (None, Some(exam)) => exam.title.clone(),
        (None, None) => String::new(),
    };
    let (state, open) = match chapter {
        Some((at, chapter)) => {
            let state = plan.state(at, chapter);
            let sections = plural(state.left, "more section");
            let words = match state.left {
                0 => state.words,
                _ if state.passed => state.words,
                _ => format!("Opens 3 days after {sections}"),
            };
            (words, state.open)
        }
        None => exam.map_or((String::new(), false), |exam| {
            (result(exam), exam.status != "passed")
        }),
    };
    let taken: Vec<&&Exam> = exams
        .iter()
        .filter(|exam| exam.status != "upcoming")
        .collect();
    // The one result is the large one already. Only its day is missing.
    let told = matches!(taken[..], [exam] if result(exam) == state);
    let once = taken
        .first()
        .filter(|_| told)
        .and_then(|exam| exam.taken_on);
    sheet.header(Ground::Blue, picture, |sheet| {
        sheet.title(&title, &title, 36, None);
        sheet.y += 8.0;
        match chapter {
            Some((at, chapter)) => {
                let line = vec![
                    words("On chapter"),
                    plan.chapter_name(at, chapter),
                    words(", for"),
                    plan.name(at),
                ];
                sheet.flow(line, Font::Body);
            }
            None if subject.is_none() => {
                let text = "It shows where to start each course.";
                sheet.paragraph(text, Font::Body, Ink::Soft);
            }
            None => sheet.flow(
                subject.map(|at| plan.name(at)).into_iter().collect(),
                Font::Body,
            ),
        }
        sheet.y += 14.0;
        let font = sheet.fit(&state, sheet.w, 30, 1);
        sheet.y += sheet.wrapped(sheet.x, sheet.y, sheet.w, &state, font, Ink::Ink);
        let item = sheet.items.last_mut().expect("how it stands");
        item.name.clone_from(&state);
        if let Some(day) = once {
            let day = Piece::Name {
                text: small(&day.near(plan.today.date)),
                name: day.long(),
                act: Act::Go(Page::Day(day)),
            };
            sheet.y += 6.0;
            sheet.flow(vec![words("Taken"), day], Font::Body);
        }
        // Where it is the next turn of its course, it starts and ends as a section does.
        if let Some((at, chapter)) = chapter {
            let own = &plan.subjects()[at];
            let step = Step::Check(chapter.into());
            let clock = plan.today.clock.as_ref();
            let running = clock.is_some_and(|clock| clock.subject == own.id && clock.step == step);
            let next = own.status == "active" && own.step(plan.today.date, 0) == step;
            if running || open && next {
                sheet.y += 18.0;
                go(sheet, plan, at, Some(&step), None);
                return;
            }
        }
        let tutor = match subject {
            Some(at) => plan.tutor(at),
            None => plan.today.planning.as_ref().map(|_| {
                let act = run(&["open", "planning"]);
                ("Open the Planning tutor".to_owned(), act)
            }),
        };
        if let Some((name, act)) = tutor.filter(|_| open) {
            sheet.y += 18.0;
            sheet.button(sheet.x, "Take it with your tutor", true, act);
            let item = sheet.items.last_mut().expect("the button");
            item.name = name;
            sheet.y += 38.0;
        }
    });
    if !taken.is_empty() && !told {
        sheet.heading(&plural(taken.len(), "attempt"));
        let entries = taken.iter().map(|exam| {
            let day = exam.taken_on;
            let title = day.map_or_else(|| exam.title.clone(), |day| day.near(plan.today.date));
            Entry {
                name: format!(
                    "{}, {}",
                    day.map_or_else(String::new, |day| day.long()),
                    result(exam)
                ),
                title,
                right: result(exam),
                act: day.map(|day| Act::Go(Page::Day(day))),
                ..Entry::default()
            }
        });
        sheet.list(entries.collect());
        sheet.y += GAP;
    }
    if let Some((at, chapter)) = chapter
        && let Some((_, sections)) = plan.chapter(&plan.subjects()[at].id, chapter)
    {
        sheet.heading("What it covers");
        let entries = sections.iter();
        let entries = entries.map(|index| section_entry(plan, (at, *index), false));
        sheet.list(entries.collect());
    }
}
