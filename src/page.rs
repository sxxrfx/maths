//! What the panel shows, as a list of shapes with places. Nothing here knows about macOS:
//! the app draws the list, finds clicks in it and reads it out, and a test can check it.

use std::path::PathBuf;

use serde_json::Value;

use crate::{
    day::duration,
    plan::{self, Place, Section, Step, Subject},
    record::Exercise,
    today::{Lead, Today},
};

pub const WIDTH: f64 = 420.0;
const MARGIN: f64 = 24.0;
const INNER: f64 = WIDTH - 2.0 * MARGIN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Font {
    /// The one thing to do.
    Title,
    /// The running clock.
    Clock,
    /// Names of sections and courses.
    Row,
    Body,
    Strong,
}

impl Font {
    pub fn line(self) -> f64 {
        match self {
            Self::Title => 40.0,
            Self::Clock => 28.0,
            Self::Row => 22.0,
            Self::Body | Self::Strong => 18.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Ink,
    Soft,
    Pen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Open,
    /// Where the subject stands.
    Now,
    Done,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// Cut off with an ellipsis unless it may wrap.
    Text {
        text: String,
        font: Font,
        ink: Ink,
        right: bool,
        wrap: bool,
    },
    Button {
        text: String,
        main: bool,
    },
    Square(Mark),
    /// One small square per section, with the place of each.
    Strip(Vec<(f64, f64, Mark)>),
    /// Every section of a subject and the lines between those that build on each other.
    Map(Map),
    /// One of the map's squares, which draws it.
    Cell(usize),
    /// How many of five.
    Level(i64),
    Line,
    /// Nothing but the highlight under the pointer.
    Row,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    /// Middle of each square from the map's corner, its mark, and its section's label and title.
    pub cells: Vec<(f64, f64, Mark, String, String)>,
    /// From the section that is needed to the one that needs it.
    pub lines: Vec<(usize, usize)>,
    /// The square whose lines and name stand out while the pointer is on no other.
    pub at: usize,
    /// How far squares are apart in a row.
    pub step: f64,
}

/// How far the map's rows are apart.
pub const MAP_ROW: f64 = 30.0;

/// What pressing something does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Runs a command, the same one an agent would.
    Run(Vec<String>),
    Go(Page),
    /// Shows a chapter's sections or a course's books in place of another's.
    Pick(String),
    Web(String),
    Menu,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Today,
    Subject(String),
    /// A subject and one of its sections' labels.
    Section(String, String),
    Courses,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn holds(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub at: Rect,
    pub shape: Shape,
    pub act: Option<Act>,
    /// What a screen reader and `maths press` call it. Empty when another item says the same.
    pub name: String,
}

pub enum Content<'a> {
    Today(&'a Today),
    Subject(&'a Today, &'a Subject),
    Section(&'a Today, Place, &'a [Exercise]),
    /// Every course, and the one whose books are shown.
    Courses(&'a Value, Option<&'a Value>),
    /// No data yet, and where the old app's is if it is on this Mac.
    Missing(Option<PathBuf>),
    /// The data cannot be used, why, and the days of the saved copies.
    Damaged(String, Vec<String>),
}

/// Text size for a font, no wider than the last number.
pub type Measure<'a> = &'a dyn Fn(&str, Font, f64) -> (f64, f64);

/// Lays a page out and says how tall it is.
pub fn lay_out(
    content: &Content,
    notice: Option<&str>,
    picked: Option<&str>,
    measure: Measure,
) -> (Vec<Item>, f64) {
    let mut sheet = Sheet {
        items: Vec::new(),
        y: 20.0,
        measure,
    };
    match content {
        Content::Today(today) => today_page(&mut sheet, today, notice),
        Content::Subject(today, subject) => {
            subject_page(&mut sheet, today, subject, picked, notice)
        }
        Content::Section(today, place, exercises) => {
            section_page(&mut sheet, today, *place, exercises, notice)
        }
        Content::Courses(courses, open) => courses_page(&mut sheet, courses, *open, notice),
        Content::Missing(old) => missing_page(&mut sheet, old.as_ref(), notice),
        Content::Damaged(why, copies) => damaged_page(&mut sheet, why, copies, notice),
    }
    (sheet.items, (sheet.y + 22.0).ceil())
}

fn words(command: &[&str]) -> Option<Act> {
    Some(Act::Run(command.iter().map(ToString::to_string).collect()))
}

struct Sheet<'a> {
    items: Vec<Item>,
    y: f64,
    measure: Measure<'a>,
}

impl Sheet<'_> {
    fn put(&mut self, x: f64, y: f64, w: f64, h: f64, shape: Shape) -> &mut Item {
        self.items.push(Item {
            at: Rect { x, y, w, h },
            shape,
            act: None,
            name: String::new(),
        });
        self.items.last_mut().expect("an item was just added")
    }

    /// One line of text at a place, cut off at `w`.
    fn text(&mut self, x: f64, y: f64, w: f64, text: &str, font: Font, ink: Ink) -> &mut Item {
        let shape = Shape::Text {
            text: text.into(),
            font,
            ink,
            right: false,
            wrap: false,
        };
        self.put(x, y, w, font.line(), shape)
    }

    fn right(&mut self, y: f64, text: &str, ink: Ink) -> f64 {
        let w = (self.measure)(text, Font::Body, INNER).0.ceil();
        let shape = Shape::Text {
            text: text.into(),
            font: Font::Body,
            ink,
            right: true,
            wrap: false,
        };
        self.put(WIDTH - MARGIN - w, y, w, Font::Body.line(), shape);
        w
    }

    /// A paragraph across the page, read out as written.
    fn paragraph(&mut self, x: f64, text: &str, font: Font, ink: Ink) {
        let w = WIDTH - MARGIN - x;
        let h = (self.measure)(text, font, w).1;
        let shape = Shape::Text {
            text: text.into(),
            font,
            ink,
            right: false,
            wrap: true,
        };
        let y = self.y;
        self.put(x, y, w, h, shape).name = text.into();
        self.y += h;
    }

    /// Words that do something, as wide as they are; gives where the next may start.
    fn link(&mut self, x: f64, y: f64, text: &str, name: &str, act: Option<Act>) -> f64 {
        let w = (self.measure)(text, Font::Body, WIDTH - MARGIN - x)
            .0
            .ceil();
        let item = self.text(x, y, w, text, Font::Body, Ink::Pen);
        item.name = name.into();
        item.act = act;
        x + w + 18.0
    }

    fn button(&mut self, x: f64, text: &str, main: bool, act: Option<Act>) -> f64 {
        let w = (self.measure)(text, Font::Strong, INNER).0.ceil() + 36.0;
        let y = self.y;
        let item = self.put(
            x,
            y,
            w,
            36.0,
            Shape::Button {
                text: text.into(),
                main,
            },
        );
        item.name = text.into();
        item.act = act;
        x + w + 10.0
    }

    /// A pressable strip across the page, under what is drawn on it next.
    fn row(&mut self, h: f64, name: String, act: Option<Act>) -> f64 {
        let y = self.y;
        let item = self.put(MARGIN - 8.0, y, INNER + 16.0, h, Shape::Row);
        item.name = name;
        item.act = act;
        self.y += h;
        y
    }

    fn rule(&mut self) {
        let y = self.y + 22.0;
        self.put(MARGIN, y, INNER, 1.0, Shape::Line);
        self.y = y + 15.0;
    }

    fn back(&mut self, name: &str, page: Page) {
        let y = self.y + 3.0;
        self.link(
            MARGIN,
            y,
            &format!("‹ {name}"),
            &format!("Back to {name}"),
            Some(Act::Go(page)),
        );
        self.y += 38.0;
    }

    /// A section's number stands beside its name, so a long name wraps under itself.
    fn heading(&mut self, label: &str, title: &str) {
        let mut x = MARGIN;
        if !label.is_empty() {
            let w = (self.measure)(label, Font::Title, INNER).0.ceil();
            let y = self.y;
            self.text(x, y, w, label, Font::Title, Ink::Pen).name = format!("Section {label}");
            x += w + 14.0;
        }
        self.paragraph(x, title, Font::Title, Ink::Ink);
    }

    fn notice(&mut self, notice: Option<&str>) {
        if let Some(notice) = notice {
            self.y += 14.0;
            self.paragraph(MARGIN, notice, Font::Strong, Ink::Ink);
        }
    }
}

// ---- Today -------------------------------------------------------------------

fn today_page(sheet: &mut Sheet, today: &Today, notice: Option<&str>) {
    let mut date = today.date.long();
    if today.target == 0 {
        date += ", free day";
    }
    let y = sheet.y;
    // The day's blocks sit left of the menu, one square each.
    let menu = WIDTH - MARGIN - 20.0;
    let item = sheet.put(menu - 4.0, y - 2.0, 30.0, 28.0, Shape::Row);
    item.name = "Settings".into();
    item.act = Some(Act::Menu);
    sheet.right(y + 4.0, "•••", Ink::Soft);
    let blocks = today
        .target
        .max(if today.target == 0 { 0 } else { today.done });
    let mut x = menu - 6.0;
    for block in (0..blocks).rev() {
        x -= 17.0;
        sheet.put(
            x,
            y + 6.5,
            11.0,
            11.0,
            Shape::Square(if block < today.done {
                Mark::Done
            } else {
                Mark::Open
            }),
        );
    }
    let item = sheet.text(
        MARGIN,
        y + 3.0,
        x - MARGIN - 8.0,
        &date,
        Font::Body,
        Ink::Soft,
    );
    item.name = match today.target {
        0 => date.clone(),
        target => format!("{date}, {} of {target} blocks done", today.done),
    };
    sheet.y += 24.0;
    sheet.notice(notice);

    if today.finished() {
        sheet.y += 26.0;
        sheet.paragraph(MARGIN, "Done for today", Font::Title, Ink::Ink);
        sheet.y += 6.0;
        undo_line(sheet, today);
        sheet.y += 12.0;
        let y = sheet.y;
        sheet.link(MARGIN, y, "Do one more", "Do one more", words(&["start"]));
        sheet.y += 18.0;
        let coming: Vec<&Lead> = today.next.iter().chain(&today.then).collect();
        turns(sheet, today, "Next time", &coming);
    } else if let Some(lead) = &today.next {
        lead_block(sheet, today, lead);
        if today.clock.is_none() && today.last.is_some() {
            sheet.y += 14.0;
            undo_line(sheet, today);
        }
        turns(sheet, today, "Then", &today.then.iter().collect::<Vec<_>>());
    } else {
        sheet.y += 26.0;
        sheet.paragraph(MARGIN, "No courses in the order", Font::Title, Ink::Ink);
        sheet.y += 6.0;
        sheet.paragraph(
            MARGIN,
            "Agree one with the Planning tutor, or with `maths order proofs la calc`.",
            Font::Body,
            Ink::Soft,
        );
    }

    sheet.rule();
    for subject in &today.subjects {
        subject_strip(sheet, subject);
    }
    for check in &today.open_checks {
        let y = sheet.y;
        // What it covers is in its name for screen readers.
        let short = check.title.split(" (").next().unwrap_or(&check.title);
        sheet
            .text(MARGIN, y, INNER - 60.0, short, Font::Body, Ink::Ink)
            .name = format!("{}, not taken", check.title);
        if today.planning.is_some() {
            let x = WIDTH - MARGIN - (sheet.measure)("Take it", Font::Body, INNER).0.ceil();
            sheet.link(
                x,
                y,
                "Take it",
                "Take the placement check with the Planning tutor",
                words(&["open", "planning"]),
            );
        }
        sheet.y += 18.0 + 14.0;
    }
    let y = sheet.y;
    sheet.link(
        MARGIN,
        y,
        "All courses",
        "All courses",
        Some(Act::Go(Page::Courses)),
    );
    sheet.y += 18.0;
}

fn undo_line(sheet: &mut Sheet, today: &Today) {
    let mut text = if today.finished() {
        format!("{} today. ", duration(today.minutes))
    } else {
        String::new()
    };
    if let Some(last) = &today.last {
        text += &format!("{}, {}.", last.subject, duration(last.minutes));
    }
    let y = sheet.y;
    let w = (sheet.measure)(&text, Font::Body, INNER - 50.0).0.ceil();
    sheet
        .text(MARGIN, y, w, &text, Font::Body, Ink::Soft)
        .name
        .clone_from(&text);
    if let Some(last) = &today.last {
        sheet.link(
            MARGIN + w + 6.0,
            y,
            "Undo",
            "Undo the last session",
            words(&["undo", &last.id]),
        );
    }
    sheet.y += 18.0;
}

fn lead_block(sheet: &mut Sheet, today: &Today, lead: &Lead) {
    let subject = &today.subjects[lead.subject];
    let id = subject.id.as_str();
    sheet.y += 26.0;
    let kind = if lead.tutor {
        format!("{}, with your tutor", subject.name)
    } else {
        subject.name.clone()
    };
    sheet.paragraph(MARGIN, &kind, Font::Strong, Ink::Ink);
    sheet.y += 4.0;
    sheet.heading(&lead.label, &lead.title);
    sheet.y += 6.0;
    sheet.paragraph(MARGIN, &today.place(lead), Font::Body, Ink::Soft);

    if let Some(clock) = &today.clock {
        let y = sheet.y + 14.0;
        let time = duration(clock.minutes(today.now));
        let w = (sheet.measure)(&time, Font::Clock, INNER).0.ceil();
        sheet.text(MARGIN, y, w, &time, Font::Clock, Ink::Ink).name =
            format!("Studying for {time}");
        sheet.y = y + 40.0;
        let x = match &clock.step {
            Step::Section(_) => sheet.button(
                MARGIN,
                &format!("Finish {}", lead.label),
                true,
                words(&["stop", id, "--finish"]),
            ),
            Step::Check(_) | Step::Final => {
                let x = sheet.button(MARGIN, "Passed", true, words(&["stop", id, "--passed"]));
                sheet.button(x, "Not passed", false, words(&["stop", id, "--failed"]))
            }
        };
        sheet.button(x, "Stop here for now", false, words(&["stop", id]));
        sheet.y += 36.0 + 14.0;
        let y = sheet.y;
        let x = openers(sheet, today, lead.subject, None, MARGIN, y);
        sheet.link(
            x,
            y,
            "Discard",
            "Discard this session",
            words(&["discard", id]),
        );
        sheet.y += 18.0;
        return;
    }
    if let Some(place) = today.place_of(lead) {
        ties(sheet, today, place, 2);
    }
    sheet.y += 20.0;
    let x = sheet.button(MARGIN, "Start", true, words(&["start"]));
    if let (Some(video), Step::Section(_)) = (&subject.video, &lead.step) {
        // The channel's name in front of every title says nothing new.
        let title = video
            .title
            .split_once(": ")
            .map_or(video.title.as_str(), |(_, title)| title);
        let y = sheet.y + 9.0;
        let w = WIDTH - MARGIN - x - 8.0;
        let item = sheet.text(
            x + 8.0,
            y,
            w,
            &format!("Watch: {title}"),
            Font::Body,
            Ink::Pen,
        );
        item.name = format!("Watch {}", video.title);
        item.act = words(&["open", id, "video"]);
    }
    sheet.y += 36.0;
}

/// Links to the subject's tutor and book, those it has.
fn openers(
    sheet: &mut Sheet,
    today: &Today,
    index: usize,
    section: Option<&str>,
    mut x: f64,
    y: f64,
) -> f64 {
    let subject = &today.subjects[index];
    if today.thread(index).is_some() {
        x = sheet.link(
            x,
            y,
            "Tutor",
            &format!("Open the {} tutor", subject.name),
            words(&["open", &subject.id, "tutor"]),
        );
    }
    if subject.file.is_some() {
        x = sheet.link(
            x,
            y,
            "Book",
            &format!("Open {}", subject.book),
            match section {
                Some(label) => words(&["open", &subject.id, "book", label]),
                None => words(&["open", &subject.id, "book"]),
            },
        );
    }
    x
}

/// What a section needs and what it opens, each a link to its own page. No more than `most`
/// of either are listed, or one more when a line saying so would take its place.
fn ties(sheet: &mut Sheet, today: &Today, place: Place, most: usize) {
    const LEFT: f64 = MARGIN + 52.0;
    let subjects = &today.subjects;
    let sides = [
        ("Needs", plan::needs(subjects, place)),
        ("Opens", plan::opens(subjects, place)),
    ];
    let labels = sides
        .iter()
        .flat_map(|(_, places)| places)
        .map(|&(subject, section)| {
            (sheet.measure)(&subjects[subject].sections[section].label, Font::Row, 80.0).0
        })
        .fold(0.0, f64::max)
        .ceil()
        + 10.0;
    if sides.iter().any(|(_, places)| !places.is_empty()) {
        sheet.y += 12.0;
    }
    for (word, places) in sides {
        if !places.is_empty() {
            let y = sheet.y + 4.0;
            sheet
                .text(MARGIN, y, 44.0, word, Font::Body, Ink::Soft)
                .name = word.into();
        }
        let shown = if places.len() > most + 1 {
            most
        } else {
            places.len()
        };
        for &(at, index) in &places[..shown] {
            let (subject, section) = (&subjects[at], &subjects[at].sections[index]);
            let y = sheet.y;
            let state = if section.done { "done" } else { "not done" };
            let row = sheet.put(
                LEFT - 8.0,
                y,
                WIDTH - MARGIN - LEFT + 16.0,
                26.0,
                Shape::Row,
            );
            // Two books may each have a `1.1 Introduction`.
            let whose = if at == place.0 {
                String::new()
            } else {
                format!(" in {}", subject.name)
            };
            row.name = format!("{} {}{whose}, {state}", section.label, section.title);
            row.act = Some(Act::Go(Page::Section(
                subject.id.clone(),
                section.label.clone(),
            )));
            let mark = mark(section, subject.now() == Some(index));
            sheet.put(LEFT, y + 8.5, 9.0, 9.0, Shape::Square(mark));
            sheet.text(
                LEFT + 19.0,
                y + 2.0,
                labels,
                &section.label,
                Font::Row,
                Ink::Soft,
            );
            let taken = if at == place.0 {
                0.0
            } else {
                sheet.right(y + 4.0, &subject.name, Ink::Soft) + 10.0
            };
            let x = LEFT + 19.0 + labels;
            sheet.text(
                x,
                y + 2.0,
                WIDTH - MARGIN - x - taken,
                &section.title,
                Font::Row,
                Ink::Ink,
            );
            sheet.y += 26.0;
        }
        if shown < places.len() {
            let (subject, section) = (&subjects[place.0], &subjects[place.0].sections[place.1]);
            let page = Page::Section(subject.id.clone(), section.label.clone());
            let more = format!("{} more", places.len() - shown);
            let name = format!("{more} that {} opens", section.label);
            let y = sheet.y + 4.0;
            sheet.link(LEFT, y, &more, &name, Some(Act::Go(page)));
            sheet.y += 26.0;
        }
    }
}

/// Coming turns. Pressing one puts it first.
fn turns(sheet: &mut Sheet, today: &Today, heading: &str, leads: &[&Lead]) {
    if leads.is_empty() {
        return;
    }
    sheet.rule();
    sheet.paragraph(MARGIN, heading, Font::Body, Ink::Soft);
    sheet.y += 4.0;
    let names = leads
        .iter()
        .map(|lead| (sheet.measure)(&today.subjects[lead.subject].name, Font::Body, 160.0).0);
    let names = names.fold(0.0, f64::max).ceil() + 16.0;
    let labels = leads
        .iter()
        .map(|lead| (sheet.measure)(&lead.label, Font::Row, 80.0).0)
        .fold(0.0, f64::max)
        .ceil()
        + 10.0;
    for lead in leads {
        let subject = &today.subjects[lead.subject];
        let name = format!("Do {} first: {} {}", subject.name, lead.label, lead.title);
        let y = sheet.row(28.0, name, words(&["first", &subject.id]));
        sheet.text(
            MARGIN,
            y + 4.0,
            names - 8.0,
            &subject.name,
            Font::Body,
            Ink::Ink,
        );
        let mut x = MARGIN + names;
        if !lead.label.is_empty() {
            sheet.text(x, y + 3.0, labels, &lead.label, Font::Row, Ink::Soft);
            x += labels;
        }
        let tutor = if lead.tutor {
            sheet.right(y + 4.0, "tutor", Ink::Soft) + 8.0
        } else {
            0.0
        };
        sheet.text(
            x,
            y + 3.0,
            WIDTH - MARGIN - x - tutor,
            &lead.title,
            Font::Row,
            Ink::Ink,
        );
    }
}

fn subject_strip(sheet: &mut Sheet, subject: &Subject) {
    let now = subject.now();
    let mut cells = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    for (index, section) in subject.sections.iter().enumerate() {
        if index > 0 && section.chapter != subject.sections[index - 1].chapter {
            x += 4.0;
        }
        if x + 6.0 > INNER {
            (x, y) = (0.0, y + 8.0);
        }
        cells.push((x, y, mark(section, Some(index) == now)));
        x += 8.0;
    }
    let count = format!("{} of {}", subject.done(), subject.sections.len());
    let top = sheet.y;
    let name = format!("{}, {count} sections done", subject.name);
    sheet.y -= 6.0;
    sheet.row(
        18.0 + 5.0 + y + 6.0 + 12.0,
        name,
        Some(Act::Go(Page::Subject(subject.id.clone()))),
    );
    sheet.text(
        MARGIN,
        top,
        INNER - 80.0,
        &subject.name,
        Font::Body,
        Ink::Ink,
    );
    sheet.right(top, &count, Ink::Soft);
    sheet.put(MARGIN, top + 23.0, INNER, y + 6.0, Shape::Strip(cells));
    sheet.y = top + 23.0 + y + 6.0 + 14.0;
}

fn mark(section: &Section, now: bool) -> Mark {
    match (section.done, now) {
        (true, _) => Mark::Done,
        (false, true) => Mark::Now,
        (false, false) => Mark::Open,
    }
}

// ---- One subject -------------------------------------------------------------

fn subject_page(
    sheet: &mut Sheet,
    today: &Today,
    subject: &Subject,
    picked: Option<&str>,
    notice: Option<&str>,
) {
    sheet.back("Today", Page::Today);
    sheet.paragraph(MARGIN, &subject.name, Font::Title, Ink::Ink);
    sheet.notice(notice);
    sheet.y += 4.0;
    sheet.paragraph(MARGIN, &subject.book, Font::Body, Ink::Soft);
    if subject.sessions > 0 {
        let s = if subject.sessions == 1 { "" } else { "s" };
        let time = format!(
            "{} in {} session{s}",
            duration(subject.minutes),
            subject.sessions
        );
        sheet.paragraph(MARGIN, &time, Font::Body, Ink::Soft);
    }
    let index = today
        .subjects
        .iter()
        .position(|other| other.id == subject.id)
        .unwrap_or(0);
    let y = sheet.y + 12.0;
    let x = openers(sheet, today, index, None, MARGIN, y);
    if today.next.as_ref().is_none_or(|next| next.subject != index) {
        sheet.link(
            x,
            y,
            "Do this next",
            &format!("Do {} next", subject.name),
            words(&["first", &subject.id]),
        );
    }
    sheet.y = y + 18.0;
    sheet.rule();
    let chapters = subject.chapters();
    let now = subject.now().map(|index| subject.sections[index].id);
    let here = |(_, sections): &&(&str, Vec<&Section>)| {
        sections.iter().any(|section| Some(section.id) == now)
    };
    let shown = chapters
        .iter()
        .find(|(chapter, _)| Some(*chapter) == picked)
        .or_else(|| chapters.iter().find(here))
        .or(chapters.last());
    if let Some((chapter, sections)) = shown {
        map(sheet, today, index, &chapters, chapter);
        sheet.rule();
        if !chapter.is_empty() {
            let done = sections.iter().filter(|section| section.done).count();
            let y = sheet.y + 5.0;
            sheet.right(y, &format!("{done} of {}", sections.len()), Ink::Soft);
            sheet
                .text(MARGIN, y, INNER - 70.0, chapter, Font::Strong, Ink::Ink)
                .name = format!("{chapter}, {done} of {} sections done", sections.len());
            sheet.y += 28.0;
        }
        let labels = sections
            .iter()
            .map(|section| (sheet.measure)(&section.label, Font::Row, 80.0).0)
            .fold(0.0, f64::max)
            .ceil()
            + 10.0;
        for section in sections {
            section_row(sheet, subject, section, labels, Some(section.id) == now);
        }
        check_row(sheet, today, subject, chapter);
    }

    if !subject.skills.is_empty() {
        sheet.rule();
        sheet.paragraph(
            MARGIN,
            "Skills, as your tutor sees them",
            Font::Body,
            Ink::Soft,
        );
        sheet.y += 4.0;
        for (skill, level) in &subject.skills {
            let y = sheet.y;
            sheet
                .text(MARGIN, y + 4.0, INNER - 120.0, skill, Font::Body, Ink::Ink)
                .name = format!("{skill}, level {level} of 5");
            sheet.put(
                WIDTH - MARGIN - 104.0,
                y + 11.0,
                72.0,
                4.0,
                Shape::Level(*level),
            );
            sheet.right(y + 4.0, &format!("{level}/5"), Ink::Soft);
            sheet.y += 26.0;
        }
    }
}

/// The subject as a map: a row for each chapter, a square for each section, and a line from
/// each section to those that need it. A chapter's name shows its sections below.
fn map(
    sheet: &mut Sheet,
    today: &Today,
    subject: usize,
    chapters: &[(&str, Vec<&Section>)],
    shown: &str,
) {
    #![expect(clippy::cast_precision_loss, reason = "a book has few sections")]
    let sections = &today.subjects[subject].sections;
    let now = today.subjects[subject].now();
    let most = chapters.iter().map(|(_, sections)| sections.len()).max();
    let gaps = most.unwrap_or(1).saturating_sub(1).max(1) as f64;
    let step = (210.0 / gaps).min(26.0);
    let left = INNER - 7.0 - gaps * step;
    let top = sheet.y;
    let mut cells = vec![(0.0, 0.0); sections.len()];
    for (row, (chapter, own)) in chapters.iter().enumerate() {
        let y = row as f64 * MAP_ROW;
        for (index, section) in own.iter().enumerate() {
            if let Some(at) = sections.iter().position(|other| other.id == section.id) {
                cells[at] = (left + index as f64 * step, y + 14.0);
            }
        }
        if chapter.is_empty() {
            continue;
        }
        let item = sheet.put(MARGIN - 8.0, top + y, left - 6.0, 28.0, Shape::Row);
        item.name = format!("Show {chapter}");
        item.act = Some(Act::Pick((*chapter).into()));
        let font = if *chapter == shown {
            Font::Strong
        } else {
            Font::Body
        };
        sheet.text(MARGIN, top + y + 5.0, left - 16.0, chapter, font, Ink::Ink);
    }
    let lines = (0..sections.len())
        .flat_map(|index| {
            let needs = plan::needs(&today.subjects, (subject, index));
            let own = needs.into_iter().filter(|(other, _)| *other == subject);
            own.map(move |(_, need)| (need, index))
        })
        .collect();
    let at = now.unwrap_or(sections.len() - 1);
    let named = sections.iter().zip(&cells).enumerate();
    let map = Map {
        cells: named
            .map(|(index, (section, &(x, y)))| {
                let mark = mark(section, Some(index) == now);
                (x, y, mark, section.label.clone(), section.title.clone())
            })
            .collect(),
        lines,
        at,
        step,
    };
    let h = chapters.len() as f64 * MAP_ROW;
    sheet.put(MARGIN, top, INNER, h + 28.0, Shape::Map(map));
    for (index, (section, (x, y))) in sections.iter().zip(cells).enumerate() {
        let (x, y) = (MARGIN + x - step / 2.0, top + y - 13.0);
        let item = sheet.put(x, y, step, 26.0, Shape::Cell(index));
        let state = if section.done { "done" } else { "not done" };
        item.name = format!("{} {}, {state}", section.label, section.title);
        let id = today.subjects[subject].id.clone();
        item.act = Some(Act::Go(Page::Section(id, section.label.clone())));
    }
    // The name of the square under the pointer goes below the rows.
    sheet.y = top + h + 28.0;
}

fn section_row(sheet: &mut Sheet, subject: &Subject, section: &Section, labels: f64, now: bool) {
    let y = sheet.y;
    let (what, state) = if section.done {
        ("todo", "done")
    } else {
        ("done", "not done")
    };
    // The square is ticked; the name goes to the section's page.
    let name = format!("Mark {} {}, {state}", section.label, section.title);
    let tick = sheet.put(MARGIN - 8.0, y, 28.0, 28.0, Shape::Row);
    tick.name = name;
    tick.act = words(&["unit", what, &subject.id, &section.label]);
    sheet.put(MARGIN, y + 9.5, 9.0, 9.0, Shape::Square(mark(section, now)));
    let open = sheet.put(MARGIN + 20.0, y, INNER - 12.0, 28.0, Shape::Row);
    open.name = format!("Go to {} {}", section.label, section.title);
    open.act = Some(Act::Go(Page::Section(
        subject.id.clone(),
        section.label.clone(),
    )));
    let x = MARGIN + 24.0;
    sheet.text(x, y + 3.0, labels, &section.label, Font::Row, Ink::Soft);
    let note = section.exercises();
    let taken = if note.is_empty() {
        0.0
    } else {
        sheet.right(
            y + 4.0,
            &note,
            if section.secure() {
                Ink::Ink
            } else {
                Ink::Soft
            },
        ) + 10.0
    };
    sheet.text(
        x + labels,
        y + 3.0,
        WIDTH - MARGIN - x - labels - taken,
        &section.title,
        Font::Row,
        Ink::Ink,
    );
    sheet.y += 28.0;
}

fn check_row(sheet: &mut Sheet, today: &Today, subject: &Subject, chapter: &str) {
    let last = subject
        .exams
        .iter()
        .rfind(|exam| exam.kind == "chapter" && exam.chapter.as_deref() == Some(chapter));
    let passed = last.is_some_and(|exam| exam.status == "passed");
    let state = match (subject.check_opens(chapter), last) {
        (_, Some(exam)) if passed => exam.score.clone().unwrap_or_else(|| "passed".into()),
        (Some(opens), _) if opens <= today.date => "ready".into(),
        (Some(opens), _) => format!("from {}", opens.long()),
        // Before the chapter is finished there is nothing to say about it.
        (None, _) => return,
    };
    let y = sheet.y;
    sheet.put(
        MARGIN,
        y + 9.5,
        9.0,
        9.0,
        Shape::Square(if passed { Mark::Done } else { Mark::Open }),
    );
    sheet
        .text(
            MARGIN + 24.0,
            y + 5.0,
            200.0,
            "Chapter check",
            Font::Body,
            Ink::Ink,
        )
        .name = format!("Chapter check, {state}");
    sheet.right(y + 5.0, &state, Ink::Soft);
    sheet.y += 28.0;
}

// ---- One section -------------------------------------------------------------

fn section_page(
    sheet: &mut Sheet,
    today: &Today,
    place: Place,
    exercises: &[Exercise],
    notice: Option<&str>,
) {
    let subject = &today.subjects[place.0];
    let section = &subject.sections[place.1];
    let (id, label) = (subject.id.as_str(), section.label.as_str());
    sheet.back(&subject.name, Page::Subject(id.into()));
    sheet.heading(label, &section.title);
    sheet.notice(notice);
    sheet.y += 6.0;
    sheet.paragraph(MARGIN, &subject.pages(place.1), Font::Body, Ink::Soft);
    ties(sheet, today, place, usize::MAX - 1);
    sheet.y += 20.0;
    let (text, what) = if section.done {
        ("Not done after all", "todo")
    } else {
        ("Mark as done", "done")
    };
    let x = sheet.button(MARGIN, text, false, words(&["unit", what, id, label]));
    let y = sheet.y + 9.0;
    openers(sheet, today, place.0, Some(label), x + 8.0, y);
    sheet.y += 36.0;
    sheet.rule();
    let own: Vec<_> = exercises
        .iter()
        .filter(|exercise| exercise.section == section.id)
        .collect();
    if own.is_empty() {
        let text = if section.done {
            "No exercises were set."
        } else {
            "Your tutor sets the exercises when you get here."
        };
        sheet.paragraph(MARGIN, text, Font::Body, Ink::Soft);
        return;
    }
    sheet.paragraph(MARGIN, "Exercises", Font::Body, Ink::Soft);
    sheet.y += 4.0;
    for exercise in own {
        // Each press moves the mark on to the next of the four.
        let (state, next, ink) = match exercise.result.as_str() {
            "unaided" => ("unaided", "hint", Ink::Ink),
            "hint" => ("with a hint", "unsolved", Ink::Soft),
            "unsolved" => ("unsolved", "assigned", Ink::Soft),
            _ => ("to do", "unaided", Ink::Soft),
        };
        let name = format!(
            "Exercise {}, {}, {state}. Change",
            exercise.label, exercise.difficulty
        );
        let act = words(&["exercise", "mark", id, label, &exercise.label, next]);
        let y = sheet.row(28.0, name, act);
        sheet.text(MARGIN, y + 5.0, 34.0, &exercise.label, Font::Body, Ink::Ink);
        sheet.text(
            MARGIN + 38.0,
            y + 5.0,
            100.0,
            &exercise.difficulty,
            Font::Body,
            Ink::Soft,
        );
        sheet.right(y + 5.0, state, ink);
    }
}

// ---- All courses -------------------------------------------------------------

const PHASES: [&str; 5] = [
    "First proofs",
    "Undergraduate core",
    "Upper undergraduate",
    "Graduate core",
    "Beyond the core",
];

fn courses_page(sheet: &mut Sheet, courses: &Value, open: Option<&Value>, notice: Option<&str>) {
    sheet.back("Today", Page::Today);
    sheet.paragraph(MARGIN, "All courses", Font::Title, Ink::Ink);
    sheet.notice(notice);
    let mut phase = 0;
    for course in courses.as_array().into_iter().flatten() {
        let word = |key: &str| course[key].as_str().unwrap_or_default();
        let at = course["phase"].as_i64().unwrap_or(0);
        if at != phase {
            phase = at;
            sheet.y += 20.0;
            let name = usize::try_from(phase - 1)
                .ok()
                .and_then(|index| PHASES.get(index))
                .copied()
                .unwrap_or_default();
            sheet.paragraph(MARGIN, &format!("{phase}. {name}"), Font::Strong, Ink::Ink);
            sheet.y += 4.0;
        }
        let y = sheet.row(
            28.0,
            format!("{}, books", word("title")),
            Some(Act::Pick(word("id").into())),
        );
        let state = match (course["subject"].as_str(), word("status")) {
            (_, "done") => "done",
            (Some(_), _) => "studying",
            (None, "next") => "next",
            _ => "",
        };
        let taken = (sheet.measure)(state, Font::Body, INNER).0.ceil();
        sheet.text(
            MARGIN,
            y + 3.0,
            INNER - taken - 10.0,
            word("title"),
            Font::Row,
            Ink::Ink,
        );
        match course["subject"].as_str() {
            Some(subject) => {
                let page = Some(Act::Go(Page::Subject(subject.into())));
                sheet.link(
                    WIDTH - MARGIN - taken,
                    y + 4.0,
                    state,
                    &format!("Go to {}", word("title")),
                    page,
                );
            }
            None => _ = sheet.right(y + 4.0, state, Ink::Soft),
        }
        if let Some(open) = open.filter(|open| open["id"] == course["id"]) {
            book_list(sheet, open);
        }
    }
}

fn book_list(sheet: &mut Sheet, course: &Value) {
    let top = sheet.y;
    let x = MARGIN + 16.0;
    if let Some(note) = course["note"].as_str().filter(|note| !note.is_empty()) {
        sheet.paragraph(x, note, Font::Body, Ink::Soft);
        sheet.y += 4.0;
    }
    for book in course["books"].as_array().into_iter().flatten() {
        let word = |key: &str| book[key].as_str().unwrap_or_default();
        // A family name is enough beside the title.
        let author = word("author")
            .split([',', '&'])
            .next()
            .unwrap_or_default()
            .trim();
        let title = if author.is_empty() {
            word("title").to_owned()
        } else {
            format!("{author}, {}", word("title"))
        };
        let cited = book["cited_by"].as_array().map_or(0, Vec::len);
        let state = match (book["plan"] == true, book["chosen"] == true, cited) {
            (true, ..) => "your plan".to_owned(),
            (_, true, _) => "chosen".to_owned(),
            (.., 0) => word("level").to_owned(),
            (.., cited) => format!(
                "{}{cited} of 10",
                if word("level").is_empty() {
                    String::new()
                } else {
                    format!("{}, ", word("level"))
                }
            ),
        };
        let link = book["url"].as_str().or(book["file"].as_str());
        let y = sheet.y;
        if let Some(link) = link {
            let item = sheet.put(x - 8.0, y, WIDTH - MARGIN - x + 16.0, 24.0, Shape::Row);
            item.name = format!("Open {title}");
            item.act = Some(Act::Web(link.into()));
        }
        let taken = sheet.right(y + 3.0, &state, Ink::Soft) + 10.0;
        let item = sheet.text(
            x,
            y + 3.0,
            WIDTH - MARGIN - x - taken,
            &title,
            Font::Body,
            if link.is_some() { Ink::Pen } else { Ink::Ink },
        );
        if link.is_none() {
            item.name = format!("{title}, {state}");
        }
        sheet.y += 24.0;
    }
    let h = sheet.y - top;
    sheet.put(MARGIN + 2.0, top, 1.0, h, Shape::Line);
    sheet.y += 10.0;
}

// ---- Without data ------------------------------------------------------------

fn missing_page(sheet: &mut Sheet, old: Option<&PathBuf>, notice: Option<&str>) {
    sheet.paragraph(MARGIN, "Maths", Font::Title, Ink::Ink);
    sheet.notice(notice);
    sheet.y += 6.0;
    match old {
        Some(old) => {
            sheet.paragraph(
                MARGIN,
                "Copy your plan and record from the old app. It is only read, so the old app goes on working.",
                Font::Body,
                Ink::Soft,
            );
            sheet.y += 20.0;
            sheet.button(
                MARGIN,
                "Copy my data",
                true,
                words(&["import", &old.to_string_lossy()]),
            );
            sheet.y += 36.0;
        }
        None => sheet.paragraph(
            MARGIN,
            "No study data yet. Bring it in with `maths import <old maths.db>`.",
            Font::Body,
            Ink::Soft,
        ),
    }
}

fn damaged_page(sheet: &mut Sheet, why: &str, copies: &[String], notice: Option<&str>) {
    sheet.paragraph(MARGIN, "Your data cannot be read", Font::Title, Ink::Ink);
    sheet.notice(notice);
    sheet.y += 6.0;
    // The command it names is for the terminal; here the copies are buttons.
    let why = why.split(" `maths restore`").next().unwrap_or(why);
    sheet.paragraph(MARGIN, why, Font::Body, Ink::Soft);
    sheet.y += 20.0;
    for (index, copy) in copies.iter().take(3).enumerate() {
        sheet.button(
            MARGIN,
            &format!("Put back the copy from {copy}"),
            index == 0,
            words(&["restore", copy]),
        );
        sheet.y += 46.0;
    }
}
