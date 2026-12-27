//! What every page must hold to, whatever is on it.

use super::{Chance, Trial, words};
use crate::{
    page::{Act, Content, Font, Ground, Item, Page, Shape, WIDTH, lay_out},
    plan,
};

/// Letters of one width stand in for real fonts.
fn measure(text: &str, font: Font, width: f64) -> (f64, f64) {
    let letter = match font {
        Font::Big(size) => f64::from(size) * 0.55,
        Font::Row => 7.0,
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

fn today(trial: &Trial) -> Vec<Item> {
    page(&Content::Today(&trial.today()))
}

/// Every page there is at this moment.
fn pages(trial: &Trial) -> Vec<Vec<Item>> {
    let (today, exercises) = (trial.today(), trial.record().exercises);
    let courses = trial.ok("courses");
    let book = trial.ok("course num");
    let mut pages = vec![
        page(&Content::Today(&today)),
        page(&Content::Ended(&today)),
        page(&Content::Courses(&today, &courses, None)),
        page(&Content::Courses(&today, &courses, Some(&book))),
    ];
    for (at, subject) in today.subjects.iter().enumerate() {
        pages.push(page(&Content::Subject(&today, subject)));
        let sections = 0..subject.sections.len();
        pages.extend(
            sections.map(|section| page(&Content::Section(&today, (at, section), &exercises))),
        );
    }
    pages
}

/// Whatever was done before, every page holds together, no two of its controls share a name, and
/// each does something that works.
#[test]
fn every_page_holds_and_every_control_works_at_any_moment() {
    const DONE: [&str; 16] = [
        "start --quiet",
        "start num --quiet",
        "stop",
        "stop --finish --minutes 754",
        "stop --passed --score 4/5",
        "log num 1440 --again",
        "log geo 30 --finish --again",
        "log review 20 --day 2026-12-01",
        "undo",
        "unit done num 1.2",
        "exercise add num 1.2 1 2 --difficulty routine",
        "set section num/1.2 \"needs=1.1 geo/A\"",
        "add video subject=geo section=A title=Points url=https://example.org/p",
        "set subject geo thread=t3code://threads/env/geo",
        "skill set geo Seeing 4",
        "pace 1 1 1 1 1 1 1",
    ];
    let mut pressed = 0;
    for seed in 1..=8 {
        let mut chance = Chance(seed * 0x9e37_79b9);
        let trial = Trial::new();
        let mut said = Vec::new();
        for _ in 0..12 {
            let line = *chance.of(&DONE);
            if trial.run(&words(line)).is_err() {
                continue;
            }
            said.push(line);
            trial.later(chance.below(3) as i64);
            for items in pages(&trial) {
                let mut names: Vec<_> = items.iter().filter(|item| item.act.is_some()).collect();
                names.sort_by_key(|item| &item.name);
                for two in names.windows(2) {
                    let same = two[0].name == two[1].name && two[0].act != two[1].act;
                    assert!(!same, "seed {seed}: {}: {two:?}", said.join("; "));
                }
                for item in items {
                    let Some(Act::Run(words)) = item.act else {
                        continue;
                    };
                    // From the same moment each time, so one press cannot spoil the next.
                    let before = trial.files.borrow().clone();
                    let words: Vec<&str> = words.iter().map(String::as_str).collect();
                    if let Err(error) = trial.run(&words) {
                        panic!("seed {seed}: {}: {words:?}: {error}", said.join("; "));
                    }
                    trial.files.replace(before);
                    pressed += 1;
                }
            }
        }
    }
    assert!(pressed > 500, "{pressed}");
}

#[test]
fn today_offers_what_the_moment_allows() {
    let trial = Trial::new();
    trial.ok("pace 1 1 1 1 1 1 1\nease off");
    let offers = |here: &[&str], not: &[&str]| {
        let items = today(&trial);
        let names = names(&items);
        here.iter()
            .for_each(|name| assert!(names.contains(name), "{name}: {names:?}"));
        not.iter()
            .for_each(|name| assert!(!names.contains(name), "{name}: {names:?}"));
    };
    offers(&["Start"], &["Finish A", "Done for today"]);
    trial.ok("start --quiet");
    offers(&["Finish A", "Stop here for now"], &["Start", "Passed"]);
    trial.ok("stop");
    offers(&["Done for today", "Undo the last session"], &["Finish A"]);
    trial.ok("unit done geo A\nunit done geo B\nfirst geo\nstart --quiet");
    offers(&["Passed", "Not passed"], &["Start"]);
}

#[test]
fn a_button_that_ends_or_takes_back_a_session_names_its_course() {
    let trial = Trial::new();
    let named = |course: &str, verbs: &[&str]| {
        let mut left = verbs.to_vec();
        for item in today(&trial) {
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
    trial.ok("log num 50");
    named("num", &["undo"]);
    trial.ok("start geo --quiet");
    named("geo", &["stop", "discard"]);
    trial.ok("discard\nlog review 20");
    named("review", &["undo"]);
}

#[test]
fn a_page_without_data_offers_a_way_on() {
    let missing = page(&Content::Missing(Some("/old/maths.db".into())));
    let import = |item: &Item| matches!(&item.act, Some(Act::Run(words)) if words[..] == ["import", "/old/maths.db"]);
    assert!(missing.iter().any(import));
    assert!(!page(&Content::Missing(None)).iter().any(import));
    let days = ["2026-12-24", "2026-12-23"].map(String::from);
    let damaged = page(&Content::Damaged("Why".into(), days.to_vec()));
    for day in &days {
        let back = |item: &Item| matches!(&item.act, Some(Act::Run(words)) if words[..] == ["restore", day]);
        assert!(damaged.iter().any(back), "{day}");
    }
}

#[test]
fn a_section_links_to_what_it_needs_and_opens() {
    let trial = Trial::new();
    // Two sections with one name, in two books.
    trial.ok("add section subject=geo label=1.1 title=Counting status=done");
    trial.ok("set section num/1.2 \"needs=1.1 geo/A geo/1.1\"");
    let today = trial.today();
    let to = |id: &str, label: &str| Some(Act::Go(Page::Section(id.into(), label.into())));
    let links = |id: &str, label: &str| -> Vec<(String, Option<Act>)> {
        let place = plan::place(&today.subjects, id, label).unwrap();
        let items = page(&Content::Section(&today, place, &[]));
        items
            .into_iter()
            .map(|item| (item.name, item.act))
            .collect()
    };
    let name = |id: &str, label: &str, to: Option<Act>| {
        let links = links(id, label);
        let link = links.iter().find(|(_, act)| *act == to);
        link.unwrap_or_else(|| panic!("{id}/{label} has no {to:?}"))
            .0
            .clone()
    };
    name("num", "1.2", to("geo", "A"));
    assert_ne!(
        name("num", "1.2", to("num", "1.1")),
        name("num", "1.2", to("geo", "1.1"))
    );
    name("num", "1.1", to("num", "1.2"));
    name("geo", "A", to("num", "1.2"));
}

/// The time on each part of the only chart, in the order they are drawn.
fn parts(items: &[Item]) -> Vec<&str> {
    let mut charts = items.iter().filter_map(|item| match &item.shape {
        Shape::Chart(chart) => Some(chart),
        _ => None,
    });
    let chart = charts.next().expect("the page has a chart");
    assert!(charts.next().is_none(), "one chart is enough");
    assert!(chart.at < chart.parts.len());
    for part in &chart.parts {
        assert!(part.at.x >= 0.0 && part.at.y >= 0.0 && part.step <= 4);
    }
    chart.parts.iter().map(|part| part.words.as_str()).collect()
}

#[test]
fn charts_hold_with_nothing_one_session_many_and_a_long_break() {
    let trial = Trial::new();
    trial.ok("add subject id=new name=New");
    let courses = trial.ok("courses");
    let subject = |id: &str| {
        let today = trial.today();
        let subject = today.subjects.iter().find(|subject| subject.id == id);
        page(&Content::Subject(&today, subject.unwrap()))
    };
    let chart = |item: &Item| matches!(item.shape, Shape::Chart(_));
    assert!(!subject("new").iter().any(chart));

    trial.ok("log new 1");
    let items = subject("new");
    let weeks = parts(&items);
    assert_eq!(weeks[15..], ["1 min, 21 to 27 Dec"]);
    assert!(weeks[..15].iter().all(|week| week.starts_with("Nothing, ")));
    let named = |item: &&Item| matches!(item.shape, Shape::Cell(_)) && !item.name.is_empty();
    assert_eq!(items.iter().filter(named).count(), 1);

    // Two years later the course still shows its own weeks, and the half year is empty.
    trial.later(730);
    assert!(
        parts(&subject("new"))
            .last()
            .unwrap()
            .starts_with("1 min, ")
    );
    let half = page(&Content::Courses(&trial.today(), &courses, None));
    if half.iter().any(chart) {
        assert!(parts(&half).iter().all(|day| day.starts_with("Nothing, ")));
    }
    trial.later(-730);

    trial.ok(
        "log num 40 --day 2026-12-15\nlog num 95 --day 2026-12-23\nlog num 75 --day 2026-12-24",
    );
    let items = subject("num");
    let weeks = [
        "50 min, 7 to 13 Dec",
        "40 min, 14 to 20 Dec",
        "2 h 50 min, 21 to 27 Dec",
    ];
    let parts = parts(&items);
    assert_eq!(parts[parts.len() - 3..], weeks);
    let names = names(&items);
    for name in [
        "4 h",
        "and 20 min in 4 sessions",
        "1 of 2",
        "1 unaided",
        "1 with a hint",
    ] {
        assert!(names.contains(&name), "{name}: {names:?}");
    }
    let half = page(&Content::Courses(&trial.today(), &courses, None));
    assert!(super::page::parts(&half).contains(&"1 h 35 min, Wednesday 23 Dec"));
}

#[test]
fn a_long_name_is_never_cut_off_in_large_letters_or_on_a_tile() {
    let trial = Trial::new();
    let long = "Introduction to Commutative Algebra and Algebraic Geometry for Beginners";
    trial.ok(&format!("set subject geo \"name={long}\""));
    trial.ok(&format!("set section geo/A \"title={long}, Part One\""));
    trial.ok("set subject num name=Donaudampfschifffahrtsgesellschaft");
    trial.ok("start geo --quiet\nstop geo --finish --minutes 754\nlog num 1440");
    for item in pages(&trial).iter().flatten() {
        let Shape::Text {
            text, font, wrap, ..
        } = &item.shape
        else {
            continue;
        };
        if !matches!(font, Font::Big(_)) && item.on == Ground::Paper {
            continue;
        }
        let (w, h) = measure(text, *font, if *wrap { item.at.w } else { 1e4 });
        assert!(w <= item.at.w + 0.5 && h <= item.at.h + 0.5, "{item:?}");
    }
}

#[test]
fn the_end_of_a_session_is_told_with_its_time_and_its_section() {
    let trial = Trial::new();
    trial.ok("start num --quiet\nstop num --finish --minutes 50");
    let today = trial.today();
    let told = |items: &[Item]| {
        let mint = items.iter().filter(|item| item.on == Ground::Mint);
        mint.map(|item| item.name.clone()).collect::<Vec<_>>()
    };
    let words = told(&page(&Content::Ended(&today)));
    for name in [
        "50 min",
        "Numbers: 1.2 Adding is done.",
        "Undo the last session",
    ] {
        assert!(words.iter().any(|word| word == name), "{name}: {words:?}");
    }
    assert!(told(&page(&Content::Today(&today))).is_empty());
}
