//! Videos: every course's, and one with its picture.

use super::{
    Act, Font, Ground, Ink, Mark, Page, Rect, Shape,
    plan::{Plan, length, maker, still, title},
    run,
    sheet::{Entry, GAP, Piece, Sheet, words},
};
use crate::{day::duration, record::Video};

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

/// A video as its picture, with its name and length under it.
fn card(sheet: &mut Sheet, plan: &Plan, video: &Video) {
    let act = Act::Go(Page::Video(video.id));
    sheet.card(called(video), act, |sheet| {
        let (x, w, y) = (sheet.x, sheet.w, sheet.y);
        let h = (w * 9.0 / 16.0).round();
        sheet.put(x, y, w, h, Shape::Picture(still(video)));
        sheet.y += h + 8.0;
        sheet.y += sheet.wrapped(x, sheet.y, w, title(video), Font::Body, Ink::Ink) + 2.0;
        let mark = plan.video_mark(video);
        let next = (mark != Mark::Done && mark != Mark::Open).then(|| "Next".to_owned());
        let length = Some(length(video)).filter(|length| !length.is_empty());
        let line: Vec<String> = next.into_iter().chain(length).collect();
        if !line.is_empty() {
            let mut left = x;
            if mark != Mark::Open {
                sheet.put(x, sheet.y + 2.5, 11.0, 11.0, Shape::Square(mark));
                left += 18.0;
            }
            let line = line.join(", ");
            sheet.text(left, sheet.y, w - 18.0, &line, Font::Small, Ink::Soft);
            sheet.y += 16.0;
        }
        sheet.y += 6.0;
    });
}

pub fn grid(sheet: &mut Sheet, plan: &Plan, videos: &[&Video]) {
    sheet.grid(videos, 190.0, (20.0, 20.0), |sheet, video| {
        card(sheet, plan, video)
    });
}

pub fn all(sheet: &mut Sheet, plan: &Plan) {
    let mut first = true;
    for at in plan.in_turn() {
        let videos = plan.videos_of(&plan.subjects()[at].id);
        if videos.is_empty() {
            continue;
        }
        if !std::mem::take(&mut first) {
            sheet.y += GAP;
        }
        sheet.heading_of(plan.name(at));
        grid(sheet, plan, &videos);
    }
    if first {
        sheet.paragraph("No videos yet.", Font::Body, Ink::Soft);
    }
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
    sheet.tile(Ground::Panel, |sheet| {
        let gap = if sheet.narrow() { 20.0 } else { 32.0 };
        sheet.columns(&[1.3, 1.0], gap, 240.0, |sheet, index| {
            if index == 0 {
                let at = Rect {
                    x: sheet.x,
                    y: sheet.y,
                    w: sheet.w,
                    h: (sheet.w * 9.0 / 16.0).round(),
                };
                let name = format!("Play {}", title(video));
                sheet.picture(at, still(video), name, Some(watch()));
                sheet.y += at.h;
                return;
            }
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
            let x = sheet.button(sheet.x, "Watch", true, watch());
            let (text, what) = if video.status == "done" {
                ("Not watched after all", "todo")
            } else {
                ("Mark as watched", "done")
            };
            sheet.button(x, text, false, run(&["video", what, &id]));
            sheet.y += 38.0;
        });
    });
    let others = plan.videos_of(&video.subject).into_iter();
    let others: Vec<&Video> = others.filter(|other| other.id != id).collect();
    if !others.is_empty() {
        sheet.y += 24.0;
        sheet.heading("More for the course");
        grid(sheet, plan, &others);
    }
}
