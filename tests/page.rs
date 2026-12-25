//! What every page must hold to, whatever is on it.

mod common;

use common::Folder;
use maths::{
    page::{Act, Content, Font, Item, Page, Shape, WIDTH, lay_out},
    plan,
    today::Today,
};

/// Letters of one width stand in for real fonts.
fn measure(text: &str, font: Font, width: f64) -> (f64, f64) {
    let letter = match font {
        Font::Title => 16.0,
        Font::Clock => 11.0,
        Font::Row => 7.6,
        Font::Body | Font::Strong => 6.6,
    };
    let whole = text.chars().count() as f64 * letter;
    (
        whole.min(width),
        (whole / width).ceil().max(1.0) * font.line(),
    )
}

fn page(content: &Content) -> Vec<Item> {
    let picked = Some("2 Fractions");
    let (items, height) = lay_out(content, Some("Something went wrong."), picked, &measure);
    for item in &items {
        assert!(!item.name.contains("  "), "{item:?} has a gap in its name");
        assert!(
            item.at.x >= 0.0 && item.at.x + item.at.w <= WIDTH,
            "{item:?} is wider than the page"
        );
        assert!(
            item.at.y >= 0.0 && item.at.y + item.at.h <= height,
            "{item:?} is past the end"
        );
        assert!(
            item.act.is_none() || !item.name.is_empty(),
            "{item:?} does something but has no name"
        );
    }
    let words: Vec<&Item> = items
        .iter()
        .filter(|item| matches!(item.shape, Shape::Text { .. } | Shape::Button { .. }))
        .collect();
    for (index, one) in words.iter().enumerate() {
        for other in &words[index + 1..] {
            let (a, b) = (one.at, other.at);
            let apart =
                a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
            assert!(apart, "{one:?}\ncovers\n{other:?}");
        }
    }
    items
}

fn names(items: &[Item]) -> Vec<&str> {
    items
        .iter()
        .map(|item| item.name.as_str())
        .filter(|name| !name.is_empty())
        .collect()
}

fn today(folder: &Folder) -> Vec<Item> {
    page(&Content::Today(&Today::load(&folder.store())))
}

#[test]
fn today_offers_what_the_moment_allows() {
    let folder = Folder::new();
    folder.ok(&["pace", "1", "1", "1", "1", "1", "1", "1"]);
    folder.ok(&["ease", "off"]);
    assert!(names(&today(&folder)).contains(&"Start"));
    folder.ok(&["start", "--quiet"]);
    let running = today(&folder);
    assert!(
        names(&running).contains(&"Finish A") && names(&running).contains(&"Stop here for now")
    );
    assert!(!names(&running).contains(&"Start"));
    folder.ok(&["stop"]);
    let done = today(&folder);
    assert!(
        names(&done).contains(&"Done for today") && names(&done).contains(&"Undo the last session")
    );
}

#[test]
fn a_button_that_ends_or_takes_back_a_session_names_its_course() {
    let folder = Folder::new();
    folder.ok(&["log", "num", "50"]);
    let named = |course: &str, verbs: &[&str]| {
        let mut left = verbs.to_vec();
        for item in today(&folder) {
            let Some(Act::Run(words)) = item.act else {
                continue;
            };
            if ["stop", "discard", "undo"].contains(&&*words[0]) {
                assert_eq!(words[1], course, "{words:?}");
                left.retain(|verb| *verb != words[0]);
            }
        }
        assert!(left.is_empty(), "{left:?}");
    };
    named("num", &["undo"]);
    folder.ok(&["start", "geo", "--quiet"]);
    named("geo", &["stop", "discard"]);
    folder.ok(&["discard"]);
    folder.ok(&["log", "review", "20"]);
    named("review", &["undo"]);
}

#[test]
fn a_check_ends_in_passed_or_not() {
    let folder = Folder::new();
    folder.ok(&["unit", "done", "geo", "A"]);
    folder.ok(&["unit", "done", "geo", "B"]);
    folder.ok(&["start", "--quiet"]);
    let names: Vec<String> = names(&today(&folder))
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert!(names.contains(&"Passed".to_owned()) && names.contains(&"Not passed".to_owned()));
}

#[test]
fn the_other_pages_hold_together() {
    let folder = Folder::new();
    folder.ok(&[
        "exercise",
        "add",
        "num",
        "1.2",
        "1",
        "2",
        "--difficulty",
        "routine",
    ]);
    folder.ok(&["unit", "done", "num", "1.2"]);
    let today = Today::load(&folder.store());
    let exercises = &folder.store().record.exercises;
    for (at, subject) in today.subjects.iter().enumerate() {
        page(&Content::Subject(&today, subject));
        for section in 0..subject.sections.len() {
            page(&Content::Section(&today, (at, section), exercises));
        }
    }
    let courses = folder.ok(&["courses"]);
    page(&Content::Courses(&courses, None));
    let open = page(&Content::Courses(
        &courses,
        Some(&folder.ok(&["course", "num"])),
    ));
    assert!(names(&open).contains(&"Open One, A Book of Numbers"));
    page(&Content::Missing(Some("/old/maths.db".into())));
    page(&Content::Missing(None));
    page(&Content::Damaged(
        "Why".into(),
        vec!["2026-12-24".into(), "2026-12-23".into()],
    ));
}

#[test]
fn every_button_runs_a_command_that_exists() {
    let folder = Folder::new();
    folder.ok(&["set", "subject", "geo", "thread=t3code://threads/env/geo"]);
    let state = || {
        let today = Today::load(&folder.store());
        let mut items = page(&Content::Today(&today));
        for subject in &today.subjects {
            items.extend(page(&Content::Subject(&today, subject)));
        }
        items
    };
    let mut seen = 0;
    for start in [false, true] {
        for item in state() {
            let Some(Act::Run(words)) = item.act else {
                continue;
            };
            // From the same moment each time, so one press cannot spoil the next.
            let fresh = Folder::new();
            fresh.ok(&["set", "subject", "geo", "thread=t3code://threads/env/geo"]);
            if start {
                fresh.ok(&["start", "--quiet"]);
            }
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            fresh.ok(&words);
            seen += 1;
        }
        if !start {
            folder.ok(&["start", "--quiet"]);
        }
    }
    assert!(seen > 20);
}

#[test]
fn a_section_links_to_what_it_needs_and_opens() {
    let folder = Folder::new();
    folder.ok(&["set", "section", "num/1.2", "needs=1.1 geo/A"]);
    let today = Today::load(&folder.store());
    let to = |id: &str, label: &str| Some(Act::Go(Page::Section(id.into(), label.into())));
    let links = |id: &str, label: &str| -> Vec<Option<Act>> {
        let place = plan::place(&today.subjects, id, label).unwrap();
        let items = page(&Content::Section(&today, place, &[]));
        items.into_iter().map(|item| item.act).collect()
    };
    let both = links("num", "1.2");
    assert!(both.contains(&to("num", "1.1")) && both.contains(&to("geo", "A")));
    assert!(links("num", "1.1").contains(&to("num", "1.2")));
    assert!(links("geo", "A").contains(&to("num", "1.2")));
}

#[test]
fn two_sections_with_one_name_are_two_controls() {
    let folder = Folder::new();
    let twin = ["subject=geo", "label=1.1", "title=Counting", "status=done"];
    folder.ok(&[&["add", "section"][..], &twin].concat());
    folder.ok(&["set", "section", "num/1.2", "needs=num/1.1 geo/1.1"]);
    let today = Today::load(&folder.store());
    let place = plan::place(&today.subjects, "num", "1.2").unwrap();
    let items = page(&Content::Section(&today, place, &[]));
    let mut names: Vec<_> = items
        .iter()
        .filter(|item| item.act.is_some())
        .map(|item| &item.name)
        .collect();
    let all = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), all, "{names:?}");
}
