//! Books: the ones in use, and one with all there is to know about it.

use super::{
    Act, Font, Ground, Ink, Page, Shape,
    courses::{phase, phases},
    plan::{Plan, called, cover},
    run,
    section::section_entry,
    sheet::{Entry, GAP, Piece, Sheet, words},
};
use crate::{launch::has_pages, record::Course, shelf::Book};

/// What a book is for its course.
fn role(book: &Book) -> &'static str {
    match (book.kind.as_str(), book.role.as_str()) {
        ("video", _) => "Lectures",
        ("notes", _) => "Notes",
        _ if book.plan => "Main book",
        (_, "problems") => "Problems",
        (_, "reference") => "Reference",
        (_, "main") => "Standard text",
        _ => "Alternative",
    }
}

/// `Axler, 4th edition`.
fn by(book: &Book) -> String {
    let mut by = book.author.clone();
    let edition = book.edition();
    if !edition.is_empty() {
        by += if by.is_empty() { "" } else { ", " };
        by += &edition;
    }
    by
}

pub fn entry(book: &Book) -> Entry {
    Entry {
        picture: Some(cover(book)),
        title: book.short().into(),
        under: Some(by(book))
            .filter(|by| !by.is_empty())
            .map(words)
            .into_iter()
            .collect(),
        right: role(book).into(),
        name: called(book),
        act: Some(Act::Go(Page::Book(book.key.clone()))),
        ..Entry::default()
    }
}

/// Books under a heading, in as many columns as fit.
pub fn entries(sheet: &mut Sheet, heading: &str, books: &[&Book]) {
    if books.is_empty() {
        return;
    }
    sheet.heading(heading);
    sheet.grid(books, 290.0, (24.0, 0.0), |sheet, book| {
        sheet.list(vec![entry(book)])
    });
}

/// A cover with the book's name under it, and the course it is for.
fn card(sheet: &mut Sheet, book: &Book, course: Piece, line: &str) {
    let name = called(book);
    let act = Act::Go(Page::Book(book.key.clone()));
    sheet.card(name, act, |sheet| {
        let (x, w, y) = (sheet.x, sheet.w, sheet.y);
        let h = (w * 1.5).round();
        let item = sheet.put(x, y, w, h, Shape::Picture(cover(book)));
        item.name = String::new();
        sheet.y += h + 8.0;
        let title = book.short();
        sheet.y += sheet.wrapped(x, sheet.y, w, title, Font::Body, Ink::Ink) + 2.0;
        if !line.is_empty() {
            sheet.y += sheet.wrapped(x, sheet.y, w, line, Font::Small, Ink::Soft) + 2.0;
        }
        sheet.flow(vec![course], Font::Small);
        sheet.y += 6.0;
    });
}

pub fn all(sheet: &mut Sheet, plan: &Plan) {
    let studied: Vec<(usize, Book)> = plan
        .in_turn()
        .into_iter()
        .filter(|&at| plan.subjects()[at].status != "done")
        .filter_map(|at| Some((at, plan.own_book(at)?)))
        .collect();
    if !studied.is_empty() {
        sheet.heading("What you read now");
        sheet.grid(&studied, 150.0, (28.0, 28.0), |sheet, (at, book)| {
            let subject = &plan.subjects()[*at];
            let page = subject.now().and_then(|now| subject.sections[now].page);
            let line = page.map_or_else(String::new, |page| format!("On page {page}"));
            card(sheet, book, plan.name(*at), &line);
        });
    }
    let chosen = |course: &Course| -> Vec<&Book> {
        let books = plan.books().iter();
        let own = books.filter(|book| book.course == course.id && (book.plan || book.chosen));
        own.filter(|book| !studied.iter().any(|(_, other)| other.key == book.key))
            .collect()
    };
    let courses: Vec<&Course> = plan.record.courses.iter().collect();
    let mut shown = studied.len();
    for (number, courses) in phases(&courses) {
        let books: Vec<(&Course, &Book)> = courses
            .into_iter()
            .flat_map(|course| chosen(course).into_iter().map(move |book| (course, book)))
            .collect();
        if books.is_empty() {
            continue;
        }
        if shown > 0 {
            sheet.y += GAP;
        }
        sheet.heading(&format!("{number}. {}", phase(number)));
        sheet.grid(&books, 104.0, (20.0, 20.0), |sheet, (course, book)| {
            let name = Piece::Name {
                text: course.title.clone(),
                name: course.title.clone(),
                act: Act::Go(plan.page_of(&course.id)),
            };
            card(sheet, book, name, "");
        });
        shown += books.len();
    }
    let rest = plan.books().len().saturating_sub(shown);
    if rest > 0 {
        sheet.y += GAP;
        let courses = Piece::Name {
            text: "the pages of their courses".into(),
            name: "The pages of their courses".into(),
            act: Act::Go(Page::Courses),
        };
        let line = format!("The other {rest} books, notes and lectures are on");
        sheet.flow(vec![words(line), courses], Font::Body);
    }
}

pub fn book(sheet: &mut Sheet, plan: &Plan, key: &str) {
    let Some(book) = plan.books().iter().find(|book| book.key == key) else {
        return;
    };
    // A studied course's book.
    let own = plan.subjects().iter().position(|row| row.id == key);
    let now = own.and_then(|at| Some((at, plan.subjects()[at].now()?)));
    let open = own.filter(|at| plan.subjects()[*at].file.is_some());
    let page = now.and_then(|(at, now)| plan.subjects()[at].sections[now].page);
    let title = book.short();
    sheet.header(
        Ground::Brown,
        Some((cover(book), String::new(), None)),
        |sheet| {
            sheet.title(title, &called(book), 42, None);
            if let Some((_, rest)) = book.title.split_once(": ") {
                sheet.y += 2.0;
                sheet.paragraph(rest, Font::Serif(18), Ink::Soft);
            }
            sheet.y += 6.0;
            let by = by(book);
            if !by.is_empty() {
                sheet.paragraph(&by, Font::Body, Ink::Soft);
            }
            if let Some(place) = now {
                sheet.y += 10.0;
                let words_of = page.map_or_else(
                    || "You are in".into(),
                    |page| format!("You are on page {page}, in"),
                );
                sheet.flow(vec![words(words_of), plan.section_name(place)], Font::Body);
            }
            sheet.y += 16.0;
            let mut x = sheet.x;
            let before = x;
            if let Some(at) = open {
                let subject = &plan.subjects()[at];
                let there = subject.file.as_deref().is_some_and(has_pages);
                let text = page.filter(|_| there).map_or_else(
                    || "Open the book".into(),
                    |page| format!("Open at page {page}"),
                );
                let act = run(&["open", &subject.id, "book"]);
                x = sheet.button(x, &text, true, act);
            }
            if let Some(link) = book.link.as_ref().filter(|link| link.starts_with("http")) {
                let text = match book.kind.as_str() {
                    "video" => "Watch the lectures",
                    _ => "Read it online",
                };
                x = sheet.button(x, text, open.is_none(), Act::Web(link.clone()));
            }
            if x > before {
                sheet.y += 38.0;
            }
        },
    );
    let gap = if sheet.narrow() { 24.0 } else { 44.0 };
    sheet.columns(&[1.9, 1.0], gap, 260.0, |sheet, index| {
        if index == 0 {
            if !book.why.is_empty() {
                sheet.paragraph(&book.why, Font::Serif(18), Ink::Ink);
                sheet.y += 24.0;
            }
            if let Some(at) = own {
                chapters(sheet, plan, at);
            }
            return;
        }
        facts(sheet, plan, book);
        uses(sheet, book);
    });
    let others = plan.books().iter();
    let others: Vec<&Book> = others
        .filter(|other| other.course == book.course && other.key != book.key)
        .collect();
    if !others.is_empty() {
        sheet.y += GAP;
        entries(sheet, "Other books for the course", &others);
    }
}

/// The chapters of a book, each with its pages and how far it is read.
fn chapters(sheet: &mut Sheet, plan: &Plan, at: usize) {
    let subject = &plan.subjects()[at];
    let chapters = plan.chapters(at);
    if chapters.iter().all(|(name, _)| name.is_empty()) {
        if !subject.sections.is_empty() {
            sheet.heading("Sections");
            let places = (0..subject.sections.len()).map(|index| (at, index));
            sheet.list(
                places
                    .map(|place| section_entry(plan, place, false))
                    .collect(),
            );
        }
        return;
    }
    sheet.heading("Chapters");
    let entries = chapters.into_iter().map(|(name, sections)| {
        let marks = sections.iter().map(|index| plan.mark((at, *index)));
        let pages = plan.span(at, &sections);
        let Piece::Name { text, name, act } = plan.chapter_name(at, name) else {
            return Entry::default();
        };
        Entry {
            title: text,
            strip: vec![marks.collect()],
            right: match pages.as_str() {
                "" => pages,
                _ if pages.contains(' ') => format!("pages {pages}"),
                _ => format!("from page {pages}"),
            },
            name,
            act: Some(act),
            ..Entry::default()
        }
    });
    sheet.list(entries.collect());
}

/// What there is to know about a book, line by line.
fn facts(sheet: &mut Sheet, plan: &Plan, book: &Book) {
    let course = plan.record.courses.iter().find(|row| row.id == book.course);
    let course = course.map(|row| (row.title.clone(), Act::Go(plan.page_of(&row.id))));
    let course = course.or_else(|| {
        let at = plan
            .subjects()
            .iter()
            .position(|row| row.id == book.course)?;
        let subject = &plan.subjects()[at];
        let act = Act::Go(Page::Course(subject.id.clone()));
        Some((subject.name.clone(), act))
    });
    if let Some((text, act)) = course {
        fact(
            sheet,
            "Course",
            vec![Piece::Name {
                name: text.clone(),
                text,
                act,
            }],
        );
    }
    let level = match book.level.as_str() {
        "gentle" => "Gentle",
        "demanding" => "Demanding",
        "standard" => "Standard",
        _ => "",
    };
    for (what, value) in [("Role", role(book)), ("Level", level)] {
        if !value.is_empty() {
            fact(sheet, what, vec![words(value)]);
        }
    }
    // What a reader of the PDF shows is another number than the page has printed on it.
    let own = plan.record.subjects.iter().find(|row| row.id == book.key);
    if let Some(front) = own.and_then(|row| row.front).filter(|front| *front > 0) {
        let value = format!("Page {} is page 1 of the book", front + 1);
        fact(sheet, "PDF", vec![words(value)]);
    }
    sheet.y += 20.0;
}

fn fact(sheet: &mut Sheet, what: &str, value: Vec<Piece>) {
    const LEFT: f64 = 76.0;
    let (x, w, y) = (sheet.x, sheet.w, sheet.y);
    sheet
        .text(x, y, LEFT - 8.0, what, Font::Body, Ink::Soft)
        .name = what.into();
    (sheet.x, sheet.w) = (x + LEFT, w - LEFT);
    let first = sheet.items.len();
    sheet.flow(value, Font::Body);
    for item in &mut sheet.items[first..] {
        if let Shape::Text { ink, .. } = &mut item.shape
            && *ink == Ink::Soft
        {
            *ink = Ink::Ink;
        }
    }
    (sheet.x, sheet.w) = (x, w);
    sheet.y += 6.0;
}

/// The departments that assign a book.
fn uses(sheet: &mut Sheet, book: &Book) {
    if book.uses.is_empty() {
        return;
    }
    sheet.heading("Used at");
    let mut seen = Vec::new();
    let uses = book.uses.iter().map(|by| {
        let title = by.university.clone();
        let mut name = format!("{title} {}", by.course).trim().to_owned();
        if by.link.is_some() {
            name += ", web page";
        }
        // The same course may be there twice, with two pages.
        let times = seen.iter().filter(|other| **other == name).count();
        seen.push(name.clone());
        if times > 0 {
            name += &format!(" {}", times + 1);
        }
        Entry {
            title,
            under: Some(by.course.as_str())
                .filter(|course| !course.is_empty())
                .map(words)
                .into_iter()
                .collect(),
            name,
            act: by.link.clone().map(Act::Web),
            ..Entry::default()
        }
    });
    sheet.list(uses.collect());
}
