//! Time as charts: the weeks of a course, and the days of half a year. Each part says its exact
//! value under the pointer.

use super::{Act, CAPTION, Chart, Font, Grade, Ink, Page, Part, Rect, Shape, Time, sheet::Sheet};
use crate::{
    day::{Day, duration},
    today::Today,
};

/// A bar in as many parts as there are grades, each as long as its share.
pub fn split(sheet: &mut Sheet, grades: &[(Grade, i64, &str)]) {
    #![expect(clippy::cast_precision_loss, reason = "a course has few exercises")]
    const LEAST: f64 = 10.0;
    let grades = || grades.iter().filter(|(_, count, _)| *count > 0);
    let all: i64 = grades().map(|(_, count, _)| count).sum();
    let free = sheet.w - 3.0 * (grades().count() as f64 - 1.0) - LEAST * grades().count() as f64;
    let mut x = sheet.x;
    for (grade, count, _) in grades() {
        let w = LEAST + free * *count as f64 / all as f64;
        let y = sheet.y;
        sheet.put(x, y, w, 10.0, Shape::Grade(*grade));
        x += w + 3.0;
    }
    sheet.y += 10.0;
}

/// Puts a chart down, and a control on each part that has something to say.
fn chart(
    sheet: &mut Sheet,
    at: Rect,
    chart: Chart,
    reach: impl Fn(&Rect) -> Rect,
    act: impl Fn(usize) -> Option<Act>,
) {
    let parts = chart.parts.iter().enumerate();
    let cells: Vec<_> = parts
        .map(|(index, part)| {
            let words = if part.step > 0 { &*part.words } else { "" };
            let act = act(index).filter(|_| part.step > 0);
            (index, reach(&part.at), words.to_owned(), act)
        })
        .collect();
    sheet.put(at.x, at.y, at.w, at.h + CAPTION, Shape::Chart(chart));
    for (index, part, words, act) in cells {
        let (x, y) = (at.x + part.x, at.y + part.y);
        let item = sheet.put(x, y, part.w, part.h, Shape::Cell(index));
        (item.name, item.act) = (words, act);
    }
    sheet.y = at.y + at.h + CAPTION;
}

/// The part with the most, the latest of them if several have it.
fn most(minutes: &[i64]) -> (usize, i64) {
    let most = minutes.iter().copied().enumerate();
    most.max_by_key(|&(_, minutes)| minutes).unwrap_or_default()
}

fn said(minutes: i64) -> String {
    if minutes > 0 {
        duration(minutes)
    } else {
        "Nothing".into()
    }
}

/// The last weeks of a subject as columns. Each leads to the first day it was studied then.
pub fn weeks(sheet: &mut Sheet, today: &Today, subject: usize) {
    #![expect(clippy::cast_precision_loss, reason = "a few weeks of minutes")]
    const SPACE: f64 = 4.0;
    const TALL: f64 = 62.0;
    let (x, w) = (sheet.x, sheet.w);
    let count: usize = if w > 200.0 { 16 } else { 8 };
    let own = || {
        let sittings = today.sittings.iter();
        sittings.filter(|sitting| sitting.subject == Some(subject))
    };
    let span = 7 * (count as i64 - 1);
    // After a long break the chart stays with the weeks that have something.
    let last = own().next_back().map_or(today.date, |sitting| sitting.day);
    let end = today.date.monday().0;
    let start = if last.0 < end - span {
        last.monday().0 - span
    } else {
        end - span
    };
    let mut minutes = vec![0; count];
    let mut days = vec![None; count];
    for sitting in own() {
        let week = (sitting.day.0 - start).div_euclid(7);
        if let Some(week) = usize::try_from(week).ok().filter(|week| *week < count) {
            minutes[week] += sitting.minutes;
            days[week].get_or_insert(sitting.day);
        }
    }
    let (at, top) = most(&minutes);
    let step = (w + SPACE) / count as f64;
    let parts = minutes.iter().enumerate().map(|(index, &minutes)| {
        // A week without study leaves its foot, so the gap is seen to be one.
        let h = (minutes as f64 / top.max(1) as f64 * TALL).max(4.0);
        Part {
            at: Rect {
                x: index as f64 * step,
                y: TALL - h,
                w: step - SPACE,
                h,
            },
            step: u8::from(minutes > 0),
            words: format!(
                "{}, {}",
                said(minutes),
                Day(start + 7 * index as i64).week(today.date)
            ),
        }
    });
    let weeks = Chart {
        kind: Time::Weeks,
        parts: parts.collect(),
        at,
        lead: "",
    };
    let y = sheet.y;
    // The whole height of a column can be pointed at, however small it is.
    let reach = |part: &Rect| Rect {
        x: (part.x - SPACE / 2.0).max(0.0),
        y: 0.0,
        w: step.min(w - (part.x - SPACE / 2.0).max(0.0)),
        h: TALL,
    };
    chart(sheet, Rect { x, y, w, h: TALL }, weeks, reach, |week| {
        days[week].map(|day| Act::Go(Page::Day(day)))
    });
}

/// Half a year of days as squares, Monday at the top. Each leads to its day.
pub fn days(sheet: &mut Sheet, today: &Today) {
    #![expect(clippy::cast_precision_loss, reason = "half a year of days")]
    const WEEKS: i64 = 26;
    const SPACE: f64 = 3.0;
    const MOST: f64 = 18.0;
    let start = today.date.monday().0 - 7 * (WEEKS - 1);
    let mut minutes = vec![0; usize::try_from(today.date.0 - start + 1).unwrap_or(0)];
    for sitting in &today.sittings {
        let day = usize::try_from(sitting.day.0 - start).ok();
        if let Some(day) = day.and_then(|at| minutes.get_mut(at)) {
            *day += sitting.minutes;
        }
    }
    let (at, top) = most(&minutes);
    let most = top.max(1);
    let step = ((sheet.w + SPACE) / WEEKS as f64).min(MOST);
    let w = step * WEEKS as f64 - SPACE;
    let parts = minutes.iter().enumerate().map(|(index, &minutes)| {
        let day = Day(start + index as i64);
        Part {
            at: Rect {
                x: (index / 7) as f64 * step,
                y: (index % 7) as f64 * step,
                w: step - SPACE,
                h: step - SPACE,
            },
            step: u8::try_from((minutes * 4 + most - 1) / most).unwrap_or(4),
            words: format!("{}, {} {}", said(minutes), day.weekday_name(), day.short()),
        }
    });
    let days = Chart {
        kind: Time::Days,
        parts: parts.collect(),
        at,
        lead: if top > 0 { "Most: " } else { "" },
    };
    // Each month over the week its first day is in, if it has room there.
    let mut month = Day(start).month(1);
    while month <= today.date {
        let x = ((month.0 - start) / 7) as f64 * step;
        let name = month.short();
        let name = name.trim_start_matches("1 ");
        let w_name = sheet.wide(name, Font::Small);
        if x + w_name <= w {
            sheet.text(sheet.x + x, sheet.y, w_name, name, Font::Small, Ink::Soft);
        }
        month = month.month(1);
    }
    sheet.y += 20.0;
    let h = 7.0 * step - SPACE;
    let reach = |part: &Rect| Rect {
        w: step.min(w - part.x),
        h: step.min(h - part.y),
        ..*part
    };
    let at = Rect {
        x: sheet.x,
        y: sheet.y,
        w,
        h,
    };
    chart(sheet, at, days, reach, |index| {
        Some(Act::Go(Page::Day(Day(start + index as i64))))
    });
}
