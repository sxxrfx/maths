//! What every page must hold to, whatever is on it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::{Chance, Trial, words};
use crate::{
    day::Day,
    page::{
        Act, Content, Font, Ground, Ink, Item, Laid, NARROW, Outcome, Page, Shape, has, lay_out,
    },
    record::Video,
    shelf, store,
};

/// From the narrowest window to a wide one.
const WIDTHS: [f64; 6] = [440.0, 560.0, 720.0, 920.0, 1120.0, 1600.0];
const USUAL: f64 = 1120.0;

/// Letters of one width stand in for real fonts.
fn measure(text: &str, font: Font, width: f64) -> (f64, f64) {
    let letter = match font {
        Font::Big(size) => f64::from(size) * 0.55,
        Font::Serif(size) => f64::from(size) * 0.5,
        Font::Small => 6.2,
        Font::Body | Font::Strong => 7.0,
    };
    let whole = text.chars().count() as f64 * letter;
    (
        whole.min(width),
        (whole / width).ceil().max(1.0) * font.line(),
    )
}

fn laid(content: &Content, width: f64) -> Vec<Item> {
    let notice = Some("Something went wrong.");
    let Laid {
        items, height, bar, ..
    } = lay_out(content, notice, width, &measure);
    for item in &items {
        assert!(!item.name.contains("  "), "{item:?} has a gap in its name");
        assert!(
            item.at.x >= 0.0 && item.at.x + item.at.w <= width + 0.01,
            "{item:?} is wider than {width}"
        );
        assert!(
            item.at.y >= 0.0 && item.at.y + item.at.h <= height,
            "{item:?} is past the end, {height}"
        );
        assert!(
            item.act.is_none() || !item.name.is_empty(),
            "{item:?} does something but has no name"
        );
    }
    assert!(bar <= items.len());
    let words: Vec<&Item> = items
        .iter()
        .filter(|item| {
            let words = matches!(
                item.shape,
                Shape::Text { .. } | Shape::Button { .. } | Shape::Picture(_)
            );
            words && item.at.w > 0.0
        })
        .collect();
    for (index, one) in words.iter().enumerate() {
        for other in &words[index + 1..] {
            let (a, b) = (one.at, other.at);
            let apart =
                a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
            assert!(apart, "at {width}: {one:?}\ncovers\n{other:?}");
        }
    }
    items
}

fn shown(trial: &Trial, page: &Page, ended: bool, width: f64) -> Vec<Item> {
    let outcome = if ended {
        Outcome::Recorded
    } else {
        Outcome::Open
    };
    after(trial, page, &outcome, width)
}

fn after(trial: &Trial, page: &Page, outcome: &Outcome, width: f64) -> Vec<Item> {
    let (record, today) = (trial.record(), trial.today());
    let content = Content::Plan {
        record: &record,
        today: &today,
        page,
        outcome,
        back: true,
    };
    laid(&content, width)
}

fn page(trial: &Trial, page: &Page) -> Vec<Item> {
    shown(trial, page, false, USUAL)
}

fn of(text: &str) -> Page {
    Page::read(text, Day(0)).unwrap_or_else(|| panic!("{text} is no page"))
}

fn names(items: &[Item]) -> Vec<&str> {
    items
        .iter()
        .map(|item| item.name.as_str())
        .filter(|name| !name.is_empty())
        .collect()
}

fn today(trial: &Trial) -> Vec<Item> {
    page(trial, &Page::Today)
}

/// Every page that a press leads to from the first one, with how it was reached. Days go on for
/// ever, so only those near today are followed.
fn walk(trial: &Trial, width: f64) -> BTreeMap<String, (Page, Vec<Item>)> {
    let today = trial.today().date;
    let mut pages = BTreeMap::new();
    let mut left = VecDeque::from([Page::Today]);
    while let Some(page) = left.pop_front() {
        let far = matches!(page, Page::Day(day) if (day.0 - today.0).abs() > 40);
        if far || pages.contains_key(&page.to_string()) {
            continue;
        }
        let (record, now) = (trial.record(), trial.today());
        assert!(has(&record, &now, &page), "{page} is a dead end");
        assert_eq!(Page::read(&page.to_string(), today).as_ref(), Some(&page));
        let items = shown(trial, &page, false, width);
        for item in &items {
            if let Some(Act::Go(next)) = &item.act {
                left.push_back(next.clone());
            }
        }
        pages.insert(page.to_string(), (page, items));
    }
    pages
}

/// Whatever was done before, every page holds together, no two of its controls share a name, and
/// each does something that works.
#[test]
fn every_page_holds_and_every_control_works_at_any_moment() {
    const DONE: [&str; 18] = [
        "start --quiet",
        "start num --quiet",
        "stop",
        "stop --finish --minutes 754",
        "stop --passed --score 4/5",
        "stop --failed",
        "check 1 failed --score 1/5",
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
    let moments = |seed: u64| {
        let mut pressed = 0;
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
            let width = *chance.of(&WIDTHS);
            let mut pages: Vec<_> = walk(&trial, width).into_values().collect();
            pages.push((Page::Today, shown(&trial, &Page::Today, true, width)));
            for (page, items) in pages {
                let mut names: Vec<_> = items.iter().filter(|item| item.act.is_some()).collect();
                names.sort_by_key(|item| &item.name);
                for two in names.windows(2) {
                    let same = two[0].name == two[1].name && two[0].act != two[1].act;
                    assert!(!same, "{page}, seed {seed}: {}: {two:?}", said.join("; "));
                }
                for item in items {
                    let Some(Act::Run(words)) = item.act else {
                        continue;
                    };
                    // From the same moment each time, so one press cannot spoil the next.
                    let before = trial.files.borrow().clone();
                    let words: Vec<&str> = words.iter().map(String::as_str).collect();
                    if let Err(error) = trial.run(&words) {
                        panic!(
                            "{page}, seed {seed}: {}: {words:?}: {error}",
                            said.join("; ")
                        );
                    }
                    trial.files.replace(before);
                    pressed += 1;
                }
            }
        }
        pressed
    };
    let pressed: usize = std::thread::scope(|scope| {
        let all: Vec<_> = (1..=8)
            .map(|seed| scope.spawn(move || moments(seed)))
            .collect();
        all.into_iter().map(|one| one.join().unwrap()).sum()
    });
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
    offers(&["Start"], &["Finish section A", "Done for today"]);
    trial.ok("start --quiet");
    offers(
        &["Finish section A", "Stop here for now"],
        &["Start", "Passed"],
    );
    trial.ok("stop");
    offers(
        &["Done for today", "Undo the last session"],
        &["Finish section A"],
    );
    trial.ok("unit done geo A\nunit done geo B\nfirst geo\nstart --quiet");
    offers(&["Passed", "Not passed"], &["Start"]);
}

#[test]
fn what_was_put_first_can_go_back() {
    let trial = Trial::new();
    let back = |own: &Page| {
        let way = |item: &Item| item.name == "Don't do it next";
        let found = page(&trial, own).into_iter().find(way);
        found.map(|item| item.act.unwrap())
    };
    let (num, geo) = (of("num"), of("geo"));
    assert_eq!((back(&Page::Today), back(&num)), (None, None));
    trial.ok("first num");
    let Some(Act::Run(words)) = back(&Page::Today) else {
        panic!("no way back");
    };
    assert_eq!(back(&num), Some(Act::Run(words.clone())));
    assert_eq!(back(&geo), None);
    trial.ok(&words.join(" "));
    assert_eq!((back(&Page::Today), back(&num)), (None, None));
    trial.ok("first num\nstart num --quiet");
    assert_eq!((back(&Page::Today), back(&num)), (None, None));
    trial.ok("stop num");
    assert_eq!((back(&Page::Today), back(&num)), (None, None));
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
fn a_discarded_session_can_go_on() {
    let trial = Trial::new();
    let discarded = Outcome::Discarded("geo".into(), 55);
    let way = |width| {
        let items = after(&trial, &Page::Today, &discarded, width);
        let mut acts = items.into_iter().filter_map(|item| item.act);
        acts.find(|act| matches!(act, Act::Run(words) if words.iter().any(|word| word == "55")))
    };
    for width in WIDTHS {
        let Some(Act::Run(words)) = way(width) else {
            panic!("no way back at {width}");
        };
        trial.ok(&words.join(" "));
        assert_eq!(way(width), None, "it goes on already");
        let clock = trial.today().clock.unwrap();
        assert_eq!(
            (&*clock.subject, clock.minutes(trial.today().now)),
            ("geo", 55)
        );
        trial.ok("discard geo");
    }
}

#[test]
fn a_page_without_data_offers_a_way_on() {
    let missing = laid(&Content::Missing(Some("/old/maths.db".into())), USUAL);
    let import = |item: &Item| matches!(&item.act, Some(Act::Run(words)) if words[..] == ["import", "/old/maths.db"]);
    assert!(missing.iter().any(import));
    assert!(!laid(&Content::Missing(None), USUAL).iter().any(import));
    let days = ["2026-12-24", "2026-12-23"].map(String::from);
    let damaged = laid(&Content::Damaged("Why".into(), days.to_vec()), USUAL);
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
    let name = |from: &str, to: &str| {
        let links = page(&trial, &of(from));
        let to = Some(Act::Go(of(to)));
        let link = links.iter().find(|item| item.act == to);
        link.unwrap_or_else(|| panic!("{from} has no {to:?}"))
            .name
            .clone()
    };
    name("num/1.2", "geo/A");
    assert_ne!(name("num/1.2", "num/1.1"), name("num/1.2", "geo/1.1"));
    name("num/1.1", "num/1.2");
    name("geo/A", "num/1.2");
}

// ---- Every mention is a way ----------------------------------------------------

/// A plan with something of every kind: exercises, a video for a section, checks that were
/// passed and failed, and a course whose books have a page.
fn full() -> Trial {
    let trial = Trial::new();
    trial.ok(
        "add video subject=geo section=A \"title=Ms B: Points in a plane\" url=https://example.org/p minutes=14
         add video subject=geo \"title=Lines at last\" url=https://example.org/l
         set section num/1.2 \"needs=1.1 geo/A\"
         set section geo/A \"chapter=First shapes\"
         set section geo/B \"chapter=First shapes\"
         add course id=la \"title=Flat things\" phase=1
         add course id=ode \"title=Things that move\" phase=2
         add book course=num kind=video \"title=Counting aloud: Lectures\" \"author=Ms B, Uni A\" edition=2019 url=https://example.org/s \"why=Slow and clear.\"
         add book course=ode kind=video \"title=Flows\" \"author=Mr C\" url=https://example.org/f
         skill set geo Seeing 4
         setting planning t3code://threads/env/plan
         pace 2 1 2 1 1 0 0
         ease off
         log num 50 --finish --day 2026-12-15
         check num failed --score 2/5
         log num 30 --kind tutor --day 2026-12-22
         log geo 40 --day 2026-12-23
         exercise add geo A 1 2 3 --difficulty medium
         start geo --quiet",
    );
    trial
}

#[test]
fn a_course_says_what_it_is_about_and_shows_its_lectures() {
    let trial = full();
    let of = |course: &str| page(&trial, &Page::Course(course.into()));
    let leads = |items: &[Item], name: &str| {
        let item = items.iter().find(|item| item.name == name);
        item.and_then(|item| item.act.clone())
    };
    let ode = of("ode");
    let about = crate::about::words("ode").unwrap();
    let said = names(&ode);
    assert!(said.contains(&about), "{said:?}");
    // Calculus is not on this path, so nothing is said of it.
    let builds = said.iter().position(|name| *name == "Builds on").unwrap();
    assert_eq!(said[builds + 1], "Flat things");
    let flat = Act::Go(Page::Course("la".into()));
    assert_eq!(leads(&ode, "Flat things"), Some(flat));
    let moving = Act::Go(Page::Course("ode".into()));
    assert_eq!(leads(&of("la"), "Things that move"), Some(moving));

    // Lectures are among the videos of a course and of all courses, and not among the books.
    let name = "Counting aloud: Lectures by Ms B, Uni A";
    let Some(Act::Go(series)) = leads(&of("num"), name) else {
        panic!("{:?}", names(&of("num")));
    };
    let videos = page(&trial, &Page::Videos);
    assert_eq!(leads(&videos, name), Some(Act::Go(series.clone())));
    assert!(leads(&videos, "Flows by Mr C").is_some());
    let items = page(&trial, &series);
    let said = names(&items);
    for words in ["By Ms B, Uni A, 2019", "Lectures for", "Slow and clear."] {
        assert!(said.contains(&words), "{words}: {said:?}");
    }
    let watch = Act::Web("https://example.org/s".into());
    assert_eq!(leads(&items, "Watch"), Some(watch));
    assert!(leads(&items, "Adding up, watched").is_some(), "{said:?}");
}

#[test]
fn from_the_calendar_to_a_page_of_a_book() {
    let trial = full();
    let day = page(&trial, &Page::Day(trial.today().date));
    let go = |items: &[Item], name: &str| -> Page {
        let find = |item: &&Item| item.name == name && matches!(item.act, Some(Act::Go(_)));
        match items.iter().find(find).map(|item| item.act.clone()) {
            Some(Some(Act::Go(page))) => page,
            _ => panic!("nothing is called {name}: {:?}", names(items)),
        }
    };
    let course = go(&day, "Numbers");
    assert_eq!(course, Page::Course("num".into()));
    let book = go(&page(&trial, &course), "A Book of Numbers by One");
    assert_eq!(book, Page::Book("num".into()));
    let items = page(&trial, &book);
    let cover = items.iter().find_map(|item| match &item.shape {
        Shape::Picture(picture) => Some(picture.clone()),
        _ => None,
    });
    assert_eq!(cover.unwrap().link.unwrap(), "https://example.org/c.jpg");
    let said = names(&items);
    for words in ["Clear", "One, 2nd edition", "Uni A Math 1, web page"] {
        assert!(said.contains(&words), "{words}: {said:?}");
    }
    let chapter = go(&items, "1 Whole numbers, chapter");
    assert_eq!(
        chapter,
        Page::Chapter("num".into(), "1 Whole numbers".into())
    );
    let says = |text: &str| {
        let has = |item: &Item| matches!(&item.shape, Shape::Text { text: own, .. } if own == text);
        items.iter().any(has)
    };
    assert!(says("pages 5 to 19"));
    let section = go(&page(&trial, &chapter), "1.1 Counting, Numbers, done");
    assert_eq!(section, Page::Section("num".into(), "1.1".into()));
}

/// Every course, chapter, section, exercise, book, video and check has a page that a press leads
/// to, and wherever one of them is named, a press on its name goes there.
#[test]
fn whatever_is_named_leads_to_its_page() {
    let trial = full();
    let (record, today) = (trial.record(), trial.today());
    let mut things: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut named = |name: &str, page: Page| {
        let pages = things.entry(name.to_owned()).or_default();
        pages.insert(page.to_string());
    };
    for subject in &today.subjects {
        named(&subject.name, Page::Course(subject.id.clone()));
        for section in &subject.sections {
            let (id, label) = (subject.id.clone(), section.label.clone());
            named(
                &format!("{label} {}", section.title),
                Page::Section(id.clone(), label.clone()),
            );
            named(&section.title, Page::Section(id.clone(), label));
            if !section.chapter.is_empty() {
                named(
                    &section.chapter,
                    Page::Chapter(id.clone(), section.chapter.clone()),
                );
                let key = format!("{id}/{}", section.chapter);
                named(&format!("Check: {}", section.chapter), Page::Check(key));
            }
        }
    }
    for course in record.courses.iter().filter(|row| row.subject.is_none()) {
        named(&course.title, Page::Course(course.id.clone()));
    }
    for book in shelf::load(&record).unwrap() {
        named(book.short(), Page::Book(book.key.clone()));
    }
    for video in &record.videos {
        let title = video.title.split_once(": ");
        let title = title.map_or(&*video.title, |(_, title)| title);
        named(title, Page::Video(video.id));
    }
    for exam in record.exams.iter().filter(|exam| exam.subject.is_none()) {
        named(&exam.title, Page::Check(exam.id.to_string()));
    }

    for width in WIDTHS {
        let pages = walk(&trial, width);
        for page in things.values().flatten() {
            assert!(pages.contains_key(page), "nothing leads to {page}");
        }
        assert!(pages.contains_key("geo/A/2"), "an exercise has a page");
        for (own, (_, items)) in &pages {
            for item in items {
                let Shape::Text { text, .. } = &item.shape else {
                    continue;
                };
                let Some(wanted) = things.get(text) else {
                    continue;
                };
                let (x, y) = (item.at.x + item.at.w / 2.0, item.at.y + item.at.h / 2.0);
                let over = items
                    .iter()
                    .rfind(|item| item.stops() && item.at.holds(x, y));
                let goes = match over.and_then(|item| item.act.as_ref()) {
                    Some(Act::Go(page)) => wanted.contains(&page.to_string()),
                    _ => wanted.contains(own),
                };
                assert!(goes, "{own} at {width}: {text} leads to {over:?}");
            }
        }
    }
}

#[test]
fn a_page_whose_thing_is_gone_shows_today() {
    let trial = full();
    let today = names(&today(&trial)).join("\n");
    for gone in [
        "nothing",
        "num/9.9",
        "video:99",
        "book:99",
        "check:99",
        "chapter:num/9",
    ] {
        let (record, now) = (trial.record(), trial.today());
        assert!(!has(&record, &now, &of(gone)), "{gone}");
        assert_eq!(names(&page(&trial, &of(gone))).join("\n"), today, "{gone}");
    }
}

/// A page begins with the name of what it is about, and no number on it is as tall as that.
#[test]
fn the_name_is_the_largest_on_each_page() {
    let trial = full();
    for width in [NARROW - 1.0, 820.0, USUAL] {
        for (own, (_, items)) in walk(&trial, width) {
            let tall = |wanted: fn(&Font) -> bool| {
                let fonts = items.iter().filter_map(|item| match &item.shape {
                    Shape::Text { font, .. } if wanted(font) => Some(font.tall()),
                    _ => None,
                });
                fonts.fold(0.0, f64::max)
            };
            let name = tall(|font| matches!(font, Font::Serif(_)));
            let number = tall(|font| matches!(font, Font::Big(_)));
            assert!(
                name == 0.0 || number < name,
                "{own} at {width}: {number}, {name}"
            );
            let main = |item: &&Item| matches!(item.shape, Shape::Button { main: true, .. });
            assert!(items.iter().filter(main).count() <= 1, "{own}");
        }
    }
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
    let subject = |id: &str| page(&trial, &Page::Course(id.into()));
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
    let half = page(&trial, &Page::Courses);
    assert!(parts(&half).iter().all(|day| day.starts_with("Nothing, ")));
    let steps = half.iter().filter_map(|item| match &item.shape {
        Shape::Chart(chart) => Some(chart.parts.iter().map(|part| part.step)),
        _ => None,
    });
    assert_eq!(
        steps.flatten().max(),
        Some(0),
        "an empty day is drawn as one of study"
    );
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
    let last = items.iter().find(|item| item.name == weeks[2]).unwrap();
    let first_day = Act::Go(Page::Day(Day::parse("2026-12-23").unwrap()));
    assert_eq!(last.act, Some(first_day), "a week leads to its days");
    let names = names(&items);
    for name in [
        "4 h 20 min in 4 sessions, in the calendar",
        "1 of 2 exercises solved unaided",
        "1 unaided",
        "1.1 Counting, Numbers, 1 with a hint",
    ] {
        assert!(names.contains(&name), "{name}: {names:?}");
    }
    let half = page(&trial, &Page::Courses);
    assert!(super::page::parts(&half).contains(&"1 h 35 min, Wednesday 23 Dec"));
}

#[test]
fn a_long_name_is_never_cut_off() {
    let trial = Trial::new();
    let long = "Introduction to Commutative Algebra and Algebraic Geometry for Beginners";
    trial.ok(&format!("set subject geo \"name={long}\""));
    trial.ok(&format!("set section geo/A \"title={long}, Part One\""));
    for own in ["subject=geo section=A", "subject=num section=1.2"] {
        let video = format!("add video {own} minutes=14 url=https://example.org/p");
        trial.ok(&format!("{video} \"title={long}\""));
    }
    trial.ok("set subject num name=Donaudampfschifffahrtsgesellschaft");
    trial.ok("start geo --quiet\nstop geo --finish --minutes 754\nlog num 1440");
    for width in WIDTHS {
        for (own, (_, items)) in walk(&trial, width) {
            for item in items {
                let Shape::Text {
                    text,
                    font,
                    wrap,
                    ink,
                    ..
                } = &item.shape
                else {
                    continue;
                };
                // A cell of the month has little room, and the day beside it says the whole name.
                let cell = own.to_string().starts_with("20") && *font == Font::Small;
                if text == "•••" || cell && *ink != Ink::Pen {
                    continue;
                }
                let (w, h) = measure(text, *font, if *wrap { item.at.w } else { 1e4 });
                let fits = w <= item.at.w + 0.5 && h <= item.at.h + 0.5;
                assert!(fits, "{own} at {width}: {item:?}");
            }
        }
    }
}

#[test]
fn the_end_of_a_session_is_told_with_its_time_and_its_section() {
    let trial = Trial::new();
    trial.ok("start num --quiet\nstop num --finish --minutes 50");
    let week = "This week in the calendar";
    let told = |ended: bool| {
        let items = shown(&trial, &Page::Today, ended, USUAL);
        let end = items.iter().position(|item| item.name == week).unwrap();
        let blue = items[..end].iter().filter(|item| item.on == Ground::Blue);
        blue.map(|item| item.name.clone()).collect::<Vec<_>>()
    };
    let words = told(true);
    for name in [
        "50 min of",
        "Numbers",
        "1.2 Adding, Numbers",
        "Undo the last session",
    ] {
        assert!(words.iter().any(|word| word == name), "{name}: {words:?}");
    }
    assert!(!told(false).contains(&"50 min of".to_owned()));
}

#[test]
fn a_book_with_the_name_of_its_course_is_told_by_its_author() {
    let trial = Trial::new();
    trial.ok("set subject num \"book=Author One, Numbers\"
         set section num/1.2 \"chapter=Part II Counting on\"");
    let line = told(&page(&trial, &of("num/1.2")));
    let words = "In Author One's Numbers, Part II Counting on, for Numbers";
    assert!(line.replace(" ,", ",").contains(words), "{line}");
}

/// What comes next is counted from today, so it says nothing of a day that is past.
#[test]
fn only_a_day_to_come_says_when_the_next_block_is() {
    let trial = full();
    let today = trial.today().date;
    let says = |day: Day| {
        let items = page(&trial, &Page::Day(day));
        let mut said = names(&items).into_iter();
        said.any(|name| name.starts_with("The next block is on"))
    };
    let past = Day::parse("2026-12-20").unwrap();
    assert!(past < today && !says(past));
    assert!((1..14).any(|days| says(Day(today.0 + days))));
}

#[test]
fn a_month_shows_what_was_studied_and_what_is_planned() {
    let trial = full();
    let calendar = |width: f64| shown(&trial, &of("2026-12-23"), false, width);
    let items = calendar(USUAL);
    let said = names(&items);
    for name in [
        "Tuesday 15 December, 50 min studied",
        "Wednesday 23 December, 40 min studied",
        "Monday 28 December, 2 h 30 min planned",
        "40 min studied",
        "Day before",
        "Month after",
    ] {
        assert!(said.contains(&name), "{name}: {said:?}");
    }
    let ring = |item: &&Item| matches!(item.shape, Shape::Ring);
    assert_eq!(items.iter().filter(ring).count(), 1);
    // The names of the courses stay, also where the day stands below its month. Where there is
    // no room for them a full square is a block that was studied, an outline one that is planned.
    let course = "Numbers, studied, Tuesday 15 December";
    for width in [720.0, 820.0, USUAL] {
        assert!(names(&calendar(width)).contains(&course), "{width}");
    }
    let small = calendar(440.0);
    for square in [Shape::Block(true), Shape::Planned] {
        assert!(small.iter().any(|item| item.shape == square), "{square:?}");
    }
}

/// A running session is in reach from everywhere, and the page it is on does not say it twice.
#[test]
fn a_running_session_is_told_on_every_other_page() {
    let trial = full();
    for width in WIDTHS {
        for (own, (page, items)) in walk(&trial, width) {
            let told = |item: &&Item| item.name.starts_with("Under way: A ");
            let told: Vec<&Item> = items.iter().filter(told).collect();
            if page == Page::Today {
                assert!(told.is_empty(), "{width}");
                continue;
            }
            assert_eq!(told.len(), 1, "{own} at {width}");
            assert_eq!(told[0].act, Some(Act::Go(Page::Today)));
        }
    }
    trial.ok("stop geo");
    let items = page(&trial, &Page::Courses);
    assert!(!names(&items).iter().any(|name| name.starts_with("Under")));
}

/// What starts a section stands under its pages, where the way to end it appears.
#[test]
fn start_and_finish_stand_in_one_place() {
    let trial = Trial::new();
    for width in WIDTHS {
        let button = || {
            let items = shown(&trial, &Page::Today, false, width);
            let main = |item: &&Item| matches!(item.shape, Shape::Button { main: true, .. });
            let item = items.iter().find(main).expect("a button to press first");
            (item.at.x, item.at.y, item.name.clone())
        };
        let start = button();
        trial.ok("start --quiet");
        let finish = button();
        trial.ok("discard");
        assert_eq!(start.2, "Start");
        assert!(finish.2.starts_with("Finish "), "{finish:?}");
        assert_eq!((start.0, start.1), (finish.0, finish.1), "{width}");
    }
}

#[test]
fn a_check_can_be_taken_once_it_is_open() {
    let trial = Trial::new();
    trial.ok("set section geo/A \"chapter=Shapes\"\nset section geo/B \"chapter=Shapes\"");
    trial.ok("set subject geo thread=t3code://threads/env/geo");
    let take = |trial: &Trial| {
        let items = page(trial, &of("check:geo/Shapes"));
        let button = |item: &Item| matches!(item.shape, Shape::Button { .. });
        let said = names(&items).join("\n");
        (items.iter().any(button), said)
    };
    let (offered, said) = take(&trial);
    assert!(
        !offered && said.contains("Opens 3 days after 2 more sections"),
        "{said}"
    );
    // A later chapter waits for the sections before it as well.
    trial.ok("add section subject=geo label=Z title=Arcs chapter=Circles");
    let said = names(&page(&trial, &of("check:geo/Circles"))).join("\n");
    assert!(
        said.contains("Opens 3 days after 3 more sections"),
        "{said}"
    );
    trial.ok("unit done geo A\nunit done geo B");
    assert!(!take(&trial).0);
    trial.later(3);
    assert!(take(&trial).0);
}

#[test]
fn a_check_is_told_where_its_course_stands_and_when_it_ends() {
    let trial = Trial::new();
    trial.ok("set section geo/A \"chapter=Shapes\"\nset section geo/B \"chapter=Shapes\"");
    trial.ok("unit done geo A\nunit done geo B");
    trial.later(3);
    let name = "Check: Shapes, Géométrie";
    for place in ["geo", "courses"] {
        let items = page(&trial, &of(place));
        assert!(names(&items).contains(&name), "{place}");
    }
    trial.ok("start geo --quiet");
    for place in ["check:geo/Shapes", "geo", "today"] {
        let items = page(&trial, &of(place));
        let names = names(&items);
        for button in ["Passed", "Not passed"] {
            assert!(names.contains(&button), "{button} on {place}: {names:?}");
        }
    }
    trial.ok("stop geo --passed --score 4/5 --minutes 50");
    let items = shown(&trial, &Page::Today, true, USUAL);
    let title = items.iter().find_map(|item| match &item.shape {
        Shape::Text { text, .. } if item.on == Ground::Blue => Some(text.as_str()),
        _ => None,
    });
    assert_eq!(title, Some("Shapes: passed, 4/5"));
    trial.ok("undo geo\nstart geo --quiet\nstop geo --failed --minutes 50");
    let items = shown(&trial, &Page::Today, true, USUAL);
    let told = names(&items).join("\n");
    assert!(told.contains("Opens Thursday"), "{told}");
}

#[test]
fn a_long_lecture_leaves_time_for_the_exercises() {
    let trial = Trial::new();
    trial.ok("add video subject=geo section=A title=Counting url=https://example.org/l");
    let number = trial.record().videos.last().unwrap().id;
    for (minutes, part, under) in [(20, 20, "Counting"), (79, 15, "Part of Counting")] {
        trial.ok(&format!("set video {number} minutes={minutes}"));
        let items = today(&trial);
        let text = |item: &Item| match &item.shape {
            Shape::Text { text, font, .. } => Some((text.clone(), *font)),
            _ => None,
        };
        let texts: Vec<_> = items.iter().filter_map(text).collect();
        assert!(texts.iter().any(|(text, _)| text == under), "{texts:?}");
        let parts = texts.iter().filter(|(_, font)| *font == Font::Big(28));
        let parts: Vec<i64> = parts.filter_map(|(text, _)| text.parse().ok()).collect();
        assert_eq!((parts[0], parts.iter().sum::<i64>()), (part, 75));
    }
}

/// What stands on a page, in one piece.
fn told(items: &[Item]) -> String {
    let texts = items.iter().filter_map(|item| match &item.shape {
        Shape::Text { text, .. } => Some(text.as_str()),
        _ => None,
    });
    texts.collect::<Vec<_>>().join(" ")
}

#[test]
fn a_day_keeps_how_its_check_went_and_what_it_finished() {
    let trial = Trial::new();
    trial.ok("set section geo/A \"chapter=Shapes\"\nset section geo/B \"chapter=Shapes\"");
    trial.ok("unit done geo A\nstart geo --quiet\nstop geo --finish --note Later");
    let finished = Page::Day(trial.today().date);
    trial.later(3);
    trial.ok("start geo --quiet\nstop geo --failed\ncheck geo failed --score 2/5");
    let failed = Page::Day(trial.today().date);
    trial.later(3);
    trial.ok("check geo passed --score 4/5");
    let passed = Page::Day(trial.today().date);
    for (day, words) in [
        (finished, ". Finished. Later"),
        (failed, ". Not passed, 2/5"),
        (passed, ". Passed, 4/5"),
    ] {
        let text = told(&page(&trial, &day));
        assert!(text.contains(words), "{words} on {day}: {text}");
    }
    let text = told(&page(&trial, &of("check:geo/Shapes")));
    assert!(text.contains("2 attempts"), "{text}");
}

/// The wrong button costs no minutes: the other one is offered until the next session.
#[test]
fn the_end_of_a_session_can_be_put_right() {
    let trial = Trial::new();
    let press = |name: &str| {
        let items = shown(&trial, &Page::Today, true, USUAL);
        let item = items.iter().find(|item| item.name == name);
        let Some(Act::Run(words)) = item.and_then(|item| item.act.clone()) else {
            panic!("{name}: {:?}", names(&items));
        };
        trial.ok(&words.join(" "));
    };
    trial.ok("start geo --quiet\nstop geo --finish --minutes 75");
    press("Mark as not done: A Points, Géométrie");
    let text = told(&page(&trial, &Page::Today));
    assert!(text.contains("A Points , 1 h 15 min."), "{text}");
    press("Mark as done: A Points, Géométrie");
    let today = trial.record();
    assert_eq!(today.sessions.last().unwrap().minutes, 75);
    assert!(today.sessions.last().unwrap().finished);
    trial.ok("unit done geo B\nstart geo --quiet\nstop geo --failed --minutes 50");
    press("Mark as passed");
    press("Mark as not passed");
    let today = trial.record();
    assert_eq!(today.sessions.last().unwrap().minutes, 50);
    assert_eq!(today.exams.last().unwrap().status, "failed");
}

#[test]
fn a_section_begun_earlier_goes_on_with_its_exercises() {
    let trial = Trial::new();
    let sitting = || {
        let items = today(&trial);
        let parts = items.iter().filter_map(|item| match &item.shape {
            Shape::Text { text, font, .. } if *font == Font::Big(28) => text.parse::<i64>().ok(),
            _ => None,
        });
        (parts.collect::<Vec<_>>(), told(&items))
    };
    trial.ok("order num geo");
    // Eleven pages are 33 minutes.
    assert_eq!(sitting().0, [33, 37, 5]);
    trial.ok("log num 10\nfirst num");
    let (parts, text) = sitting();
    assert_eq!(parts, [23, 47, 5]);
    assert!(text.contains("10 min on this section so far"), "{text}");
    trial.ok("log num 50 --again\nfirst num");
    assert_eq!(sitting().0, [70, 5]);
}

/// The check that says where to begin comes before the courses, until each of them has begun.
#[test]
fn the_placement_check_comes_first_until_every_course_has_begun() {
    let trial = Trial::new();
    let before = |one: &str, other: &str| {
        let text = told(&today(&trial));
        text.find(one).expect(one) < text.find(other).expect(other)
    };
    assert!(before("Placement", "After this"));
    trial.ok("unit done geo A");
    assert!(before("After this", "Placement"));
    // A new course on the path is not where one begins.
    trial.ok("unit done geo B\ncheck geo passed");
    trial.ok("add subject id=later \"name=Something later\" \"book=Two, Shapes\"\nadd section subject=later label=1 title=One\norder num later num");
    assert!(before("After this", "Placement"));
}

#[test]
fn a_finished_section_says_when_it_was_done() {
    let trial = Trial::new();
    let text = || told(&page(&trial, &of("geo/A")));
    assert!(!text().contains("Done"), "{}", text());
    trial.ok("unit done geo A");
    assert!(text().contains("Done today"), "{}", text());
}

/// A clock that was forgotten does not count the night as study, and the page says so.
#[test]
fn a_clock_left_running_overnight_counts_as_one_block() {
    let trial = Trial::new();
    trial.ok("start geo --quiet");
    trial.later(1);
    for place in ["today", "geo"] {
        let items = page(&trial, &of(place));
        let text = told(&items);
        let says = "The clock has run for 24 h. It counts as 75 minutes.";
        assert!(text.contains(says), "{place}: {text}");
        let stop = items.iter().find(|item| item.name == "Stop here for now");
        let Some(Some(Act::Run(words))) = stop.map(|item| item.act.clone()) else {
            panic!("{place} does not stop the clock");
        };
        let before = trial.files.borrow().clone();
        trial.ok(&words.join(" "));
        assert_eq!(trial.record().sessions.last().unwrap().minutes, 75);
        trial.files.replace(before);
    }
}

/// With every course finished, Today says so and shows the way on, and nobody reads on in a
/// finished book.
#[test]
fn the_end_of_every_course_leads_to_the_next_one() {
    let trial = full();
    trial.ok("discard");
    let reading = |trial: &Trial| told(&page(trial, &Page::Books)).contains("What you read now");
    assert!(reading(&trial));
    for id in ["geo", "num"] {
        assert!(!told(&page(&trial, &of(id))).contains("Finished"));
        trial.ok(&format!(
            "add exam subject={id} \"title=Final of {id}\" kind=final"
        ));
        let exams = trial.record().exams;
        let exam = exams.iter().rfind(|exam| exam.kind == "final").unwrap();
        trial.ok(&format!("check {} passed --score 9/10", exam.id));
        let items = page(&trial, &of(id));
        let text = told(&items);
        let says = format!("Finished today . Final of {id} : passed, 9/10.");
        assert!(text.contains(&says), "{text}");
        assert!(names(&items).contains(&&*format!("Final of {id}")));
    }
    assert!(!reading(&trial));
    let courses = told(&page(&trial, &Page::Courses));
    assert_eq!(courses.matches("Finished today").count(), 2, "{courses}");
    let items = today(&trial);
    let text = told(&items);
    assert!(text.contains("Every course is finished"), "{text}");
    assert!(text.contains("Next on the path"), "{text}");
    assert!(names(&items).contains(&"Open the Planning tutor"));
    walk(&trial, USUAL);
    // A course that waits has no turn either, but it is not finished.
    trial.ok("set subject geo status=queued");
    assert!(told(&today(&trial)).contains("No course is in the order"));
}

/// A course has one final assessment and then no more turns, also far ahead in the calendar.
#[test]
fn the_calendar_ends_each_course_with_one_final_assessment() {
    let trial = Trial::new();
    trial.ok("ease off\npace 2 2 2 2 2 2 2");
    let mut finals = 0;
    for days in 0..40 {
        let day = Day(trial.today().date.0 + days);
        finals += told(&page(&trial, &Page::Day(day)))
            .matches("Final assessment")
            .count();
    }
    assert_eq!(finals, 2);
}

/// From a course one sees in which sections an exercise was left unsolved, and gets there.
#[test]
fn unsolved_exercises_are_found_from_their_course() {
    let trial = Trial::new();
    trial.ok("exercise add geo A 1 2 3 --difficulty routine\nexercise mark geo A 1 2 unsolved");
    let items = page(&trial, &of("geo"));
    let text = told(&items);
    assert!(text.contains("2 unsolved, in section A"), "{text}");
    let there = |item: &&Item| item.name.ends_with("2 unsolved");
    let link = items.iter().find(there).expect("a way to them");
    assert_eq!(link.act, Some(Act::Go(of("geo/A"))));
}

/// In the month, the name of a course says whether it was studied or is planned, and when.
#[test]
fn a_course_in_the_month_says_how_and_when() {
    let trial = Trial::new();
    trial.ok("log num 50");
    let items = page(&trial, &Page::Day(trial.today().date));
    let names = names(&items);
    for name in [
        "Numbers, studied, Friday 25 December",
        "Géométrie, planned, Monday 28 December",
    ] {
        assert!(names.contains(&name), "{name} in {names:?}");
    }
}

/// What is planned for the week is told apart from what was studied in it.
#[test]
fn the_week_does_not_take_a_plan_for_study() {
    let trial = Trial::new();
    trial.ok("pace 1 1 1 1 1 1 1\nease off");
    let bars = || {
        let items = today(&trial);
        let count = |shape| items.iter().filter(|item| item.shape == shape).count();
        (
            count(Shape::Block(true)),
            count(Shape::Planned),
            told(&items),
        )
    };
    let (studied, planned, says) = bars();
    assert_eq!((studied, planned), (0, 3), "{says}");
    assert!(says.contains("0 min studied this week"), "{says}");
    assert!(says.contains("3 h 45 min still planned"), "{says}");
    trial.ok("log num 75");
    let (studied, planned, says) = bars();
    assert_eq!((studied, planned), (1, 2), "{says}");
    assert!(says.contains("2 h 30 min still planned"), "{says}");
}

/// The video that is wanted next is marked among the others of its course, and one that was
/// watched is not.
#[test]
fn the_next_video_is_marked() {
    let trial = Trial::new();
    trial.ok("add video subject=geo title=First url=https://example.org/1 minutes=9");
    trial.ok("add video subject=geo title=Second url=https://example.org/2 minutes=7");
    let videos = || told(&page(&trial, &Page::Videos));
    assert_eq!(videos().matches("Next, ").count(), 1, "{}", videos());
    assert!(videos().contains("Next, 9 min"), "{}", videos());
    let first = trial
        .record()
        .videos
        .iter()
        .find(|row| row.title == "First")
        .unwrap()
        .id;
    trial.ok(&format!("video done {first}"));
    assert!(videos().contains("Next, 7 min"), "{}", videos());
}

/// A sitting asks for one video. Once it was watched it stays there as watched, and who forgot to
/// say so is asked when the sitting has ended.
#[test]
fn a_sitting_asks_for_one_video() {
    const ASKED: &str = "Mark the video as watched: Channel: First";
    let trial = Trial::new();
    trial.ok("add video subject=geo \"title=Channel: First\" url=https://example.org/1 minutes=9");
    trial.ok("add video subject=geo \"title=Channel: Second\" url=https://example.org/2 minutes=7");
    let first = |row: &&Video| row.title.ends_with("First");
    let first = trial.record().videos.iter().find(first).unwrap().id;
    let text = || told(&today(&trial));
    trial.ok("first geo\nstart geo --quiet");
    assert!(text().contains("9 min Watch First"), "{}", text());
    trial.ok(&format!("video done {first}"));
    assert!(text().contains("9 min Watched First"), "{}", text());
    trial.ok("stop geo --minutes 50");
    assert!(!names(&today(&trial)).contains(&ASKED));
    trial.ok(&format!("video todo {first}"));
    for ended in [true, false] {
        let items = shown(&trial, &Page::Today, ended, USUAL);
        let asked = items.iter().find(|item| item.name == ASKED);
        let done = ["video", "done", &first.to_string()].map(String::from);
        let asked = asked.and_then(|item| item.act.clone());
        assert_eq!(asked, Some(Act::Run(done.to_vec())), "{ended}");
    }
    trial.ok(&format!("video done {first}\nfirst geo"));
    assert!(!names(&today(&trial)).contains(&ASKED));
    assert!(text().contains("7 min Watch Second"), "{}", text());
}

/// It ended today and is taken back today, but the evening is where it belongs, with its video.
#[test]
fn a_session_over_midnight_ends_like_any_other() {
    let trial = Trial::new();
    trial.ok("add video subject=geo title=First url=https://example.org/1 minutes=9");
    trial.ok("add video subject=geo title=Second url=https://example.org/2 minutes=7");
    let first = trial
        .record()
        .videos
        .iter()
        .map(|row| row.id)
        .max()
        .unwrap()
        - 1;
    trial.ok("start geo --minutes 1440 --quiet");
    trial.ok(&format!("video done {first}\nstop geo --minutes 50"));
    let ended = shown(&trial, &Page::Today, true, USUAL);
    assert!(told(&ended).contains("50 min"), "{}", told(&ended));
    let undo = "Undo the last session";
    assert!(names(&ended).contains(&undo));
    assert!(!names(&today(&trial)).contains(&undo));
    trial.ok("first geo");
    let text = told(&today(&trial));
    assert!(text.contains("7 min Watch Second"), "{text}");
}

/// What is still planned is counted in blocks, as in the calendar, however short the sessions were.
#[test]
fn the_week_plans_what_the_calendar_plans() {
    let trial = Trial::new();
    trial.ok("ease off\npace 0 0 0 0 3 0 0\nlog geo 45");
    let text = || told(&today(&trial));
    assert!(text().contains("2 h 30 min still planned"), "{}", text());
    trial.ok("log num 45\nlog geo 45 --again");
    assert!(text().contains("Done for today"), "{}", text());
    assert!(!text().contains("still planned"), "{}", text());
}

#[test]
fn a_course_without_turns_says_so() {
    let trial = Trial::new();
    let courses = || told(&page(&trial, &Page::Courses));
    let own = || told(&page(&trial, &of("geo")));
    assert!(courses().contains("At A Points") || courses().contains("Now A Points"));
    let way = "The Planning tutor can give it turns.";
    assert!(!own().contains(way));
    trial.ok("set subject geo status=queued");
    assert!(courses().contains("Not started") && !courses().contains("A Points"));
    assert!(own().contains(&format!("Not started. {way}")), "{}", own());
    trial.ok("set subject geo status=active\nlog geo 50\nset subject geo status=queued");
    assert!(courses().contains("Put aside"), "{}", courses());
    assert!(own().contains(&format!("Put aside. {way}")), "{}", own());
    // Studied, but left out of the order.
    trial.ok("set subject geo status=active");
    assert!(!own().contains(way) && !courses().contains("Put aside"));
    let agreed = trial.ok("order num");
    assert!(
        agreed.to_string().contains("has no turn in it."),
        "{agreed}"
    );
    assert!(own().contains(&format!("Put aside. {way}")), "{}", own());
    trial.ok("first geo");
    assert!(!own().contains(way) && !courses().contains("Put aside"));
}

#[test]
fn a_note_of_several_lines_is_shown_in_one() {
    let trial = Trial::new();
    let note = "One.\n\nTwo: $x^2$\nthree";
    trial.run(&["log", "geo", "50", "--note", note]).unwrap();
    assert_eq!(trial.record().sessions.last().unwrap().note, note);
    for at in [Page::Day(trial.today().date), of("geo/A")] {
        let text = told(&page(&trial, &at));
        assert!(text.contains("One. Two: $x^2$ three"), "{text}");
    }
}

/// A tutor reads at the start of a session which checks are open, also far from their turn.
#[test]
fn an_open_check_is_named_once() {
    let trial = Trial::new();
    let count = || trial.today().text().matches("1 Whole numbers").count();
    trial.ok("unit done num 1.2");
    trial.later(3);
    assert_eq!(count(), 1, "in its turn: {}", trial.today().text());
    trial.ok("add section subject=geo label=C title=Planes\nadd section subject=geo label=D title=Solids");
    trial.ok("order geo geo geo geo geo num");
    let text = trial.today().text();
    assert!(
        text.contains("Check of Numbers not taken: 1 Whole numbers"),
        "{text}"
    );
    assert_eq!(count(), 1);
}

#[test]
fn chapters_of_a_book_have_its_cover() {
    let trial = Trial::new();
    for (author, title) in [("One", "chapters 2-3"), ("Two", "chapters 4-5")] {
        trial.ok(&format!(
            "add book course=later author={author} \"title=A Book of Numbers, {title}\""
        ));
    }
    let shelf = shelf::load(&trial.record()).unwrap();
    let parts = shelf
        .iter()
        .filter(|book| book.title.contains(", chapters"));
    let covers: Vec<_> = parts.map(|book| book.cover.as_deref()).collect();
    assert_eq!(covers, [Some("https://example.org/c.jpg"), None]);
}

/// The path offers a course only until it is studied.
#[test]
fn a_new_course_takes_its_place_on_the_path() {
    let trial = Trial::new();
    let said = trial.ok("add subject id=shapes \"name=Something Later\" \"book=Two, Shapes\"");
    assert!(
        said.to_string().contains("Something later on the path"),
        "{said}"
    );
    let record = trial.record();
    let tied = |id: &str| {
        let course = record.courses.iter().find(|row| row.id == id);
        course.unwrap().subject.clone()
    };
    assert_eq!(tied("later").as_deref(), Some("shapes"));
    assert_eq!(tied("num").as_deref(), Some("num"));
    let items = page(&trial, &Page::Courses);
    let named = |item: &&Item| item.name.to_lowercase() == "something later";
    assert_eq!(items.iter().filter(named).count(), 1, "{:?}", names(&items));
    assert!(told(&page(&trial, &of("shapes"))).contains("No sections yet"));
    trial.ok("remove subject shapes");
    let record = trial.record();
    assert!(
        record
            .courses
            .iter()
            .all(|row| row.subject.as_deref() != Some("shapes"))
    );
}

/// The Planning tutor names a book; its picture is known from the reading list.
#[test]
fn a_new_course_has_the_cover_of_its_book() {
    const KNOWN: Option<&str> = Some("https://example.org/c.jpg");
    let trial = Trial::new();
    let cover = || {
        let record = trial.record();
        let subject = record.subjects.into_iter().find(|row| row.id == "later");
        subject.unwrap().cover
    };
    let chapters = "\"title=Shapes (chapters 7 to 12)\" cover=https://example.org/c.jpg";
    trial.ok(&format!(
        "add book course=later \"author=Two, Three & Four\" {chapters}"
    ));
    trial.ok("add subject id=later name=Later \"book=Two, Three and Four, Shapes (3rd ed.)\"");
    assert_eq!(cover().as_deref(), KNOWN);
    // Another author's book of the same name has its own picture, and here none is known.
    trial.ok("set subject later \"book=Five, Shapes\"");
    assert_eq!(cover(), None);
    trial.ok("set subject later cover=https://example.org/own.jpg");
    trial.ok("set subject later \"book=Five, Shapes (2nd ed.)\"");
    assert_eq!(cover().as_deref(), Some("https://example.org/own.jpg"));
    trial.ok("set subject later \"book=Two, Shapes: A First Course\"");
    assert_eq!(cover().as_deref(), KNOWN);
}

/// Before the first course has begun there is no week to tell of.
#[test]
fn a_week_without_study_or_a_plan_is_left_out() {
    const WEEK: &str = "This week in the calendar";
    let trial = Trial::new();
    trial.ok("pace 1 1 1 1 1 1 1");
    assert!(names(&today(&trial)).contains(&WEEK));
    trial.ok("pace 1 0 0 0 0 0 0");
    assert!(!names(&today(&trial)).contains(&WEEK));
}

/// Courses stand two and two rather than three and one.
#[test]
fn no_course_stands_alone_in_its_row() {
    let trial = Trial::new();
    trial.ok("add subject id=alg name=Algebra\nadd subject id=top name=Topology");
    let items = shown(&trial, &Page::Courses, false, 1440.0);
    let names = ["Numbers", "Géométrie", "Algebra", "Topology"];
    let tops = names.map(|name| {
        let item = items.iter().find(|item| item.name == name);
        item.unwrap_or_else(|| panic!("{name}: {:?}", self::names(&items)))
            .at
            .y
    });
    let alone = |top: &f64| {
        tops.iter()
            .filter(|other| (*other - top).abs() < 30.0)
            .count()
    };
    assert!(tops.iter().all(|top| alone(top) == 2), "{tops:?}");
}

/// Pages are named by the number printed on them, and open where the file has them.
#[test]
fn page_numbers_are_those_printed_in_the_book() {
    let trial = full();
    trial.ok("discard\nunit todo num 1.2\nset subject num front=4\nfirst num");
    let mut record = trial.record();
    record.subjects[0].file = Some("/books/numbers.pdf".into());
    let file = store::file(&trial);
    trial.files.borrow_mut().insert(file, record.write());
    let chapter = Page::Chapter("num".into(), "1 Whole numbers".into());
    let day = trial.today().date;
    for own in [Page::Today, of("num/1.2"), of("num"), Page::Day(day)] {
        let items = page(&trial, &own);
        let pages = |item: &&Item| item.name == "Pages 5 to 15: 1.2 Adding, Numbers";
        let found = items.iter().find(pages);
        let act = found.and_then(|item| item.act.clone());
        let wanted = ["open", "num", "book", "1.2"].map(String::from);
        assert_eq!(
            act,
            Some(Act::Run(wanted.into())),
            "{own}: {:?}",
            names(&items)
        );
    }
    let said = told(&page(&trial, &chapter));
    assert!(said.contains("1 to 15"), "{said}");
    let book = page(&trial, &Page::Book("num".into()));
    assert!(names(&book).contains(&"Open at page 5"));
    let said = told(&book);
    for words in ["You are on page 5, in", "Page 5 is page 1 of the book"] {
        assert!(said.contains(words), "{words}: {said}");
    }
    let section = trial.ok("subject num 1.2");
    assert_eq!(
        (&section["page"], &section["printed"]),
        (&9.into(), &5.into())
    );
    // Another file may have other pages in front.
    trial.ok("set subject num file=https://example.org/others.pdf");
    assert_eq!(trial.record().subjects[0].front, None);
}

#[test]
fn page_numbers_stay_in_one_line() {
    let trial = full();
    trial.ok("discard\nset section geo/A page=210\nset section geo/B page=224\nfirst geo");
    let mut told = 0;
    for width in (440..1400).step_by(8) {
        for item in shown(&trial, &of("2026-12-25"), false, f64::from(width)) {
            let Shape::Text { text, .. } = &item.shape else {
                continue;
            };
            if let Some((_, numbers)) = text.split_once("Pages") {
                assert!(numbers.starts_with(" 210 to 223"), "at {width}: {text}");
                told += 1;
            }
        }
    }
    assert!(told > 100, "{told}");
}

/// The word before a name goes to the next line with it.
#[test]
fn no_line_ends_with_the_word_before_a_name() {
    let trial = full();
    for width in WIDTHS {
        for (own, (_, items)) in walk(&trial, width) {
            for pair in items.windows(2) {
                let text = |item: &Item| match &item.shape {
                    Shape::Text { text, .. } if item.at.w > 0.0 => Some(text.clone()),
                    _ => None,
                };
                let (Some(words), Some(_)) = (text(&pair[0]), text(&pair[1])) else {
                    continue;
                };
                let apart = pair[1].at.y > pair[0].at.y && pair[1].act.is_some();
                let hangs = pair[0].act.is_none() && words.ends_with(" of");
                assert!(!(apart && hangs), "{own} at {width}: {words}");
            }
        }
    }
}
