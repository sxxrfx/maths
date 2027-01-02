//! Videos: every course's, and one with its picture.

use super::{
    Act, Font, Ground, Ink, Mark, Page, Picture, Rect, Shape,
    books::by,
    courses::{phase, phases},
    plan::{self, Plan, cover, length, maker, still, title},
    run,
    sheet::{Entry, GAP, Piece, Sheet, words},
};
use crate::{day::duration, record::Video, shelf::Book};

/// What is to be watched: one video, or a series of lectures, which says its course where the
/// page does not.
#[derive(Clone)]
pub enum Film<'a> {
    One(&'a Video),
    Series(&'a Book, Option<Piece>),
}

pub fn films<'a>(videos: &[&'a Video], series: &[&'a Book]) -> Vec<Film<'a>> {
    let videos = videos.iter().map(|video| Film::One(video));
    let series = series.iter().map(|book| Film::Series(book, None));
    videos.chain(series).collect()
}

/// What a video is called where several are listed.
fn called(video: &Video) -> String {
    let watched = if video.status == "done" {
        ", watched"
    } else {
        ""
    };
    format!("{}{watched}", video.title)
}

/// A video as a line.
pub fn entry(video: &Video) -> Entry {
    Entry {
        picture: Some(still(video)),
        title: title(video).into(),
        under: maker(video).map(words).into_iter().collect(),
        right: length(video),
        name: called(video),
        act: Some(Act::Go(Page::Video(video.id))),
        ..Entry::default()
    }
}

/// A video as its picture, with its name, its maker and its length under it.
fn card(sheet: &mut Sheet, plan: &Plan, film: &Film) {
    let (name, page, picture, title, mark, line, course) = match film {
        Film::One(video) => {
            let mark = plan.video_mark(video);
            let length = length(video);
            let maker = maker(video).and_then(|maker| maker.split(',').next());
            let maker = maker.unwrap_or_default();
            // What is to be done with it comes first.
            let parts = match mark {
                Mark::Done => [&*length, maker, ""],
                Mark::Open => [maker, &*length, ""],
                _ => ["Next", maker, &*length],
            };
            let line: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
            let page = Page::Video(video.id);
            let line = line.join(", ");
            (
                called(video),
                page,
                still(video),
                title(video),
                mark,
                line,
                None,
            )
        }
        Film::Series(book, course) => {
            let page = Page::Book(book.key.clone());
            let course = course.clone();
            let title = book.short();
            (
                plan::called(book),
                page,
                cover(book),
                title,
                Mark::Open,
                by(book),
                course,
            )
        }
    };
    sheet.card(name, Act::Go(page), |sheet| {
        let (x, w, y) = (sheet.x, sheet.w, sheet.y);
        let h = (w * 9.0 / 16.0).round();
        sheet.put(x, y, w, h, Shape::Picture(picture));
        sheet.y += h + 8.0;
        sheet.y += sheet.wrapped(x, sheet.y, w, title, Font::Body, Ink::Ink) + 2.0;
        if !line.is_empty() {
            let mut left = x;
            if mark != Mark::Open {
                sheet.put(x, sheet.y + 2.5, 11.0, 11.0, Shape::Square(mark));
                left += 18.0;
            }
            let room = x + w - left;
            sheet.y += sheet.wrapped(left, sheet.y, room, &line, Font::Small, Ink::Soft);
        }
        if let Some(course) = course {
            sheet.y += 2.0;
            sheet.flow(vec![course], Font::Small);
        }
        sheet.y += 6.0;
    });
}

pub fn grid(sheet: &mut Sheet, plan: &Plan, films: &[Film]) {
    sheet.grid(films, 190.0, (20.0, 20.0), |sheet, film| {
        card(sheet, plan, film)
    });
}

/// The videos of a studied course, and its lectures.
fn of_subject<'a>(plan: &'a Plan, at: usize) -> Vec<Film<'a>> {
    let id = &plan.subjects()[at].id;
    let mut courses = plan.record.courses.iter();
    let course = courses.find(|row| row.subject.as_ref() == Some(id));
    let course = course.map_or(id, |row| &row.id);
    films(&plan.videos_of(id), &plan.lectures(course))
}

pub fn all(sheet: &mut Sheet, plan: &Plan) {
    let mut first = true;
    let mut gap = |sheet: &mut Sheet| {
        if !std::mem::take(&mut first) {
            sheet.y += GAP;
        }
    };
    for at in plan.in_turn() {
        let films = of_subject(plan, at);
        if !films.is_empty() {
            gap(sheet);
            sheet.heading_of(plan.name(at));
            grid(sheet, plan, &films);
        }
    }
    let studied = |id: &Option<String>| {
        let mut subjects = plan.subjects().iter();
        subjects.any(|subject| Some(&subject.id) == id.as_ref())
    };
    let courses = plan.record.courses.iter();
    let courses: Vec<_> = courses.filter(|row| !studied(&row.subject)).collect();
    for (number, courses) in phases(&courses) {
        let lectures = courses.iter().flat_map(|course| plan.lectures(&course.id));
        let films: Vec<Film> = lectures
            .map(|book| Film::Series(book, plan.course_of(book)))
            .collect();
        if !films.is_empty() {
            gap(sheet);
            sheet.heading(&format!("{number}. {}", phase(number)));
            grid(sheet, plan, &films);
        }
    }
    if first {
        sheet.paragraph("No videos yet.", Font::Body, Ink::Soft);
    }
}

/// A picture that plays what it is of, and beside it what there is to say about it.
fn player(
    sheet: &mut Sheet,
    picture: Picture,
    watch: Option<Act>,
    beside: impl Fn(&mut Sheet, Option<Act>),
) {
    sheet.tile(Ground::Panel, |sheet| {
        let gap = if sheet.narrow() { 20.0 } else { 32.0 };
        sheet.columns(&[1.3, 1.0], gap, 240.0, |sheet, index| {
            if index > 0 {
                return beside(sheet, watch.clone());
            }
            let at = Rect {
                x: sheet.x,
                y: sheet.y,
                w: sheet.w,
                h: (sheet.w * 9.0 / 16.0).round(),
            };
            let name = format!("Play {}", picture.title);
            sheet.picture(at, picture.clone(), name, watch.clone());
            sheet.y += at.h;
        });
    });
}

fn more(sheet: &mut Sheet, plan: &Plan, films: &[Film]) {
    if !films.is_empty() {
        sheet.y += 24.0;
        sheet.heading("More for the course");
        grid(sheet, plan, films);
    }
}

/// A series of lectures, which has its own place on the web.
pub fn series(sheet: &mut Sheet, plan: &Plan, book: &Book) {
    let link = book.link.clone().filter(|link| link.starts_with("http"));
    player(sheet, cover(book), link.map(Act::Web), |sheet, watch| {
        sheet.title(book.short(), &plan::called(book), 36, None);
        if let Some((_, rest)) = book.title.split_once(": ") {
            sheet.y += 2.0;
            sheet.paragraph(rest, Font::Serif(18), Ink::Soft);
        }
        sheet.y += 6.0;
        let by = by(book);
        if !by.is_empty() {
            sheet.paragraph(&format!("By {by}"), Font::Body, Ink::Soft);
        }
        if let Some(course) = plan.course_of(book) {
            sheet.flow(vec![words("Lectures for"), course], Font::Body);
        }
        if !book.why.is_empty() {
            sheet.y += 14.0;
            sheet.paragraph(&book.why, Font::Body, Ink::Ink);
        }
        if let Some(watch) = watch {
            sheet.y += 14.0;
            sheet.button(sheet.x, "Watch", true, watch);
            sheet.y += 38.0;
        }
    });
    let rows = plan.record.courses.iter();
    let mut rows = rows.filter(|row| row.id == book.course);
    let subject = rows.next().and_then(|row| row.subject.as_ref());
    let subject = subject.and_then(|id| plan.subjects().iter().position(|row| row.id == *id));
    let mut others = match subject {
        Some(at) => of_subject(plan, at),
        None => films(&[], &plan.lectures(&book.course)),
    };
    others.retain(|film| !matches!(film, Film::Series(other, _) if other.key == book.key));
    more(sheet, plan, &others);
}

pub fn video(sheet: &mut Sheet, plan: &Plan, id: i64) {
    let mut videos = plan.record.videos.iter();
    let Some(video) = videos.find(|video| video.id == id) else {
        return;
    };
    let watch = || Act::Web(video.url.clone());
    let subject = plan
        .subjects()
        .iter()
        .position(|row| row.id == video.subject);
    player(sheet, still(video), Some(watch()), |sheet, watch| {
        let size = sheet.title(title(video), &video.title, 36, None);
        sheet.y += 6.0;
        if let Some(maker) = maker(video) {
            sheet.paragraph(&format!("By {maker}"), Font::Body, Ink::Soft);
        }
        let place = video.section.and_then(|id| plan.place_of(id));
        let mut line: Vec<Piece> = Vec::new();
        if let Some(place) = place {
            line.extend([words("For"), plan.section_name(place), words(", in")]);
        } else if subject.is_some() {
            line.push(words("For"));
        }
        line.extend(subject.map(|at| plan.name(at)));
        sheet.flow(line, Font::Body);
        sheet.y += 14.0;
        if let Some(minutes) = video.minutes {
            let text = duration(minutes);
            let caption = if video.status == "done" {
                "watched"
            } else {
                "long"
            };
            sheet.number(sheet.x, (&text, caption, None), size, sheet.w);
            sheet.y += 14.0;
        }
        let id = video.id.to_string();
        let x = watch.map_or(sheet.x, |watch| sheet.button(sheet.x, "Watch", true, watch));
        let (text, what) = if video.status == "done" {
            ("Not watched after all", "todo")
        } else {
            ("Mark as watched", "done")
        };
        sheet.button(x, text, false, run(&["video", what, &id]));
        sheet.y += 38.0;
    });
    let mut others = match subject {
        Some(at) => of_subject(plan, at),
        None => films(&plan.videos_of(&video.subject), &[]),
    };
    others.retain(|film| !matches!(film, Film::One(other) if other.id == id));
    more(sheet, plan, &others);
}
