//! What the window shows, as a list of shapes with places. Nothing here knows about macOS:
//! the app draws the list, finds clicks in it and reads it out, and a test can check it.
//!
//! What each page says, and in which order, is in `docs/PAGES.md`.

mod books;
mod calendar;
mod charts;
mod courses;
mod home;
mod plan;
mod section;
mod sheet;
mod videos;
mod without;

use std::{collections::HashMap, fmt, path::PathBuf};

use crate::{day::Day, record::Record, shelf::Book, today::Today};

use sheet::Sheet;

/// The height of the bar with the names of the pages, which stays while the rest scrolls.
pub const BAR: f64 = 54.0;
/// A page narrower than this has one column.
pub const NARROW: f64 = 700.0;
/// The narrowest and the lowest a window gets.
pub const LEAST: (f64, f64) = (440.0, 480.0);
/// How large it is until somebody makes it larger or smaller.
pub const USUAL: (f64, f64) = (1120.0, 720.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    Small,
    Body,
    Strong,
    /// Names of sections, courses and books, in the letters mathematics is set in.
    Serif(u8),
    /// Numbers that count.
    Big(u8),
}

/// The sizes of names and of numbers.
pub const NAMES: [u8; 7] = [18, 22, 26, 30, 36, 42, 50];
pub const NUMBERS: [u8; 5] = [22, 28, 34, 44, 56];

impl Font {
    pub fn line(self) -> f64 {
        match self {
            Self::Small => 16.0,
            Self::Body | Self::Strong => 20.0,
            Self::Serif(size) => (f64::from(size) * 1.1).round(),
            Self::Big(size) => (f64::from(size) * 1.05).round(),
        }
    }

    /// How tall its capitals and digits are, which is what the eye compares.
    pub fn tall(self) -> f64 {
        match self {
            Self::Small => 9.0,
            Self::Body | Self::Strong => 10.5,
            Self::Serif(size) => f64::from(size) * 0.68,
            Self::Big(size) => f64::from(size) * 0.72,
        }
    }
}

/// What something lies on, which decides its colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    Paper,
    Panel,
    /// Courses, and what is finished.
    Blue,
    /// Books.
    Brown,
    /// What matters now.
    Yellow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Ink,
    Soft,
    /// Words that lead somewhere.
    Pen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Open,
    /// Where another course stands.
    Next,
    /// What to do now.
    Now,
    Done,
}

/// How an exercise went, told by how full its square is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    Unaided,
    Hint,
    Unsolved,
    ToDo,
}

/// A cover or a video's picture. What it shows is drawn while there is no copy of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub link: Option<String>,
    pub title: String,
    pub author: String,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A book that lies on the page, its top at the top of its place.
    Cover,
    /// One that stands on the shelf, with a ribbon in the one being read.
    Standing {
        ribbon: bool,
    },
    Video,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// The colour of its ground, behind what is put on it.
    Tile,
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
    Picture(Picture),
    Square(Mark),
    Grade(Grade),
    /// One small square per section, with the place of each.
    Strip(Vec<(f64, f64, Mark)>),
    /// Time, drawn as parts to point at.
    Chart(Chart),
    /// One part of the chart before it, which draws it.
    Cell(usize),
    /// A bar that is filled from the left as time passes.
    Bar(f64),
    /// A block of a small chart, which is there or only planned.
    Block(bool),
    /// The outline of a block that is planned.
    Planned,
    Line,
    /// What the books stand on.
    Shelf,
    /// Around the day that is shown.
    Ring,
    /// An arrow head, which points on or back.
    Chevron(bool),
    /// Nothing but the highlight under the pointer.
    Row,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    pub kind: Time,
    pub parts: Vec<Part>,
    /// The part with the most, which is lit while nothing is pointed at.
    pub at: usize,
    /// Goes before that part's words then.
    pub lead: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Time {
    /// A column for each week, on one floor.
    Weeks,
    /// A square for each day, darker for more, a column of seven for each week.
    Days,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Where it is drawn, from the chart's corner.
    pub at: Rect,
    /// From 0 for nothing to 4 for the most.
    pub step: u8,
    /// Its exact value: `2 h 10 min, 21 to 27 Dec`.
    pub words: String,
}

/// Room under a chart for the words of the part that is pointed at.
pub const CAPTION: f64 = 26.0;

/// What pressing something does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Runs a command, the same one an agent would.
    Run(Vec<String>),
    Go(Page),
    Back,
    Web(String),
    Menu,
}

/// A page. Every course, chapter, section, exercise, book, video, check and day has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Today,
    /// A day, beside its month.
    Day(Day),
    Courses,
    /// A course that is studied by its subject's name, another by its own.
    Course(String),
    /// A subject and the name of one of its chapters.
    Chapter(String, String),
    /// A subject and one of its sections' labels.
    Section(String, String),
    /// The same and the exercise's label.
    Exercise(String, String, String),
    Books,
    /// By the key it has on the shelf.
    Book(String),
    Videos,
    Video(i64),
    /// A check by its number, or a chapter's as `subject/chapter`.
    Check(String),
}

impl fmt::Display for Page {
    /// As `maths show` takes it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Today => f.write_str("today"),
            Self::Day(day) => day.fmt(f),
            Self::Courses => f.write_str("courses"),
            Self::Course(id) => f.write_str(id),
            Self::Chapter(id, chapter) => write!(f, "chapter:{id}/{chapter}"),
            Self::Section(id, label) => write!(f, "{id}/{label}"),
            Self::Exercise(id, label, exercise) => write!(f, "{id}/{label}/{exercise}"),
            Self::Books => f.write_str("books"),
            Self::Book(key) => write!(f, "book:{key}"),
            Self::Videos => f.write_str("videos"),
            Self::Video(id) => write!(f, "video:{id}"),
            Self::Check(key) => write!(f, "check:{key}"),
        }
    }
}

impl Page {
    /// Reads what `Display` writes, and `calendar` for the day it is. Whether there is such a
    /// thing is for `has` to say.
    pub fn read(text: &str, today: Day) -> Option<Self> {
        let two = |text: &str| {
            let (id, rest) = text.split_once('/')?;
            Some((id.to_owned(), rest.to_owned()))
        };
        Some(match text {
            "today" => Self::Today,
            "calendar" => Self::Day(today),
            "courses" => Self::Courses,
            "books" => Self::Books,
            "videos" => Self::Videos,
            _ => match text.split_once(':') {
                Some(("chapter", rest)) => two(rest).map(|(id, name)| Self::Chapter(id, name))?,
                Some(("book", key)) => Self::Book(key.into()),
                Some(("video", id)) => Self::Video(id.parse().ok()?),
                Some(("check", key)) => Self::Check(key.into()),
                Some(_) => return None,
                None => match (Day::parse(text), two(text)) {
                    (Some(day), _) => Self::Day(day),
                    (_, None) => Self::Course(text.into()),
                    (_, Some((id, rest))) => match two(&rest) {
                        None => Self::Section(id, rest),
                        Some((label, exercise)) => Self::Exercise(id, label, exercise),
                    },
                },
            },
        })
    }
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
    pub on: Ground,
    pub act: Option<Act>,
    /// What a screen reader and `maths press` call it. Empty when another item says the same.
    pub name: String,
}

impl Item {
    /// Whether the pointer and the keyboard can be on it.
    pub fn stops(&self) -> bool {
        self.act.is_some() || matches!(self.shape, Shape::Cell(_)) && !self.name.is_empty()
    }
}

/// The chart that a part belongs to.
pub fn whole(items: &[Item], part: usize) -> Option<usize> {
    matches!(items.get(part)?.shape, Shape::Cell(_)).then_some(())?;
    let whole = |item: &Item| matches!(item.shape, Shape::Chart(_));
    items[..part].iter().rposition(whole)
}

/// What became of the session that ran while the page was open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Outcome {
    /// None did, or the next one runs.
    #[default]
    Open,
    Recorded,
    /// Its course, and how many minutes its clock had run.
    Discarded(String, i64),
}

/// What is to be shown, and what it is made from.
pub enum Content<'a> {
    Plan {
        record: &'a Record,
        today: &'a Today,
        page: &'a Page,
        outcome: &'a Outcome,
        /// There is a page to go back to.
        back: bool,
    },
    /// No data yet, and where the old app's is if it is on this Mac.
    Missing(Option<PathBuf>),
    /// The data cannot be used, why, and the days of the saved copies.
    Damaged(String, Vec<String>),
}

/// Text size for a font, no wider than the last number.
pub type Measure<'a> = &'a dyn Fn(&str, Font, f64) -> (f64, f64);

/// A page that is laid out.
#[derive(Debug, Clone, PartialEq)]
pub struct Laid {
    pub items: Vec<Item>,
    /// So many of the first items are in the bar.
    pub bar: usize,
    pub width: f64,
    pub height: f64,
}

/// Lays a page out. One whose thing is gone shows today instead.
pub fn lay_out(content: &Content, notice: Option<&str>, width: f64, measure: Measure) -> Laid {
    let mut sheet = Sheet::new(width, measure);
    let mut bar = 0;
    match content {
        Content::Plan {
            record,
            today,
            page,
            outcome,
            back,
        } => {
            let plan = plan::Plan::new(record, today);
            let page = if plan.has(page) { page } else { &Page::Today };
            let running = plan.under_way();
            let running = running.as_deref().filter(|_| *page != Page::Today);
            // A series of lectures is on the shelf, but it is a video.
            let at = match page {
                Page::Book(key) if plan.book(key).is_some_and(Book::lectures) => &Page::Videos,
                _ => page,
            };
            sheet.bar(today.date, at, *back, running.unwrap_or_default());
            bar = sheet.items.len();
            sheet.under_way(running.unwrap_or_default());
            sheet.notice(notice);
            match page {
                Page::Today => home::today(&mut sheet, &plan, outcome),
                Page::Day(day) => calendar::day(&mut sheet, &plan, *day),
                Page::Courses => courses::all(&mut sheet, &plan),
                Page::Course(id) => courses::course(&mut sheet, &plan, id),
                Page::Chapter(id, name) => courses::chapter(&mut sheet, &plan, id, name),
                Page::Section(id, label) => section::section(&mut sheet, &plan, id, label),
                Page::Exercise(id, label, exercise) => {
                    section::exercise(&mut sheet, &plan, id, label, exercise);
                }
                Page::Books => books::all(&mut sheet, &plan),
                Page::Book(key) => books::book(&mut sheet, &plan, key),
                Page::Videos => videos::all(&mut sheet, &plan),
                Page::Video(id) => videos::video(&mut sheet, &plan, *id),
                Page::Check(key) => section::check(&mut sheet, &plan, key),
            }
        }
        Content::Missing(old) => without::missing(&mut sheet, old.as_ref(), notice),
        Content::Damaged(why, copies) => without::damaged(&mut sheet, why, copies, notice),
    }
    tell_apart(&mut sheet.items);
    Laid {
        height: (sheet.y + 32.0).ceil(),
        items: sheet.items,
        bar,
        width,
    }
}

/// Numbers the controls that are called the same and do different things, such as two videos with
/// one title.
fn tell_apart(items: &mut [Item]) {
    let mut seen: HashMap<String, Vec<Act>> = HashMap::new();
    for item in items {
        let Some(act) = &item.act else { continue };
        let acts = seen.entry(item.name.clone()).or_default();
        let at = acts.iter().position(|other| other == act);
        let at = at.unwrap_or_else(|| {
            acts.push(act.clone());
            acts.len() - 1
        });
        if at > 0 {
            item.name += &format!(", {}", at + 1);
        }
    }
}

/// Whether a page can be shown.
pub fn has(record: &Record, today: &Today, page: &Page) -> bool {
    plan::Plan::new(record, today).has(page)
}

/// A command as what a press does.
fn run(command: &[&str]) -> Act {
    Act::Run(command.iter().map(ToString::to_string).collect())
}
