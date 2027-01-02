//! Puts things on a page, from the top down, in one column or several.

use super::{
    Act, BAR, Font, Ground, Ink, Item, Kind, Mark, Measure, NAMES, NARROW, NUMBERS, Page, Picture,
    Rect, Shape,
};
use crate::day::Day;

/// The corners' distance of what lies on a tile from its edge.
const PAD: f64 = 22.0;
/// Between a heading's block and the next.
pub const GAP: f64 = 30.0;

/// A number, what it counts, and the name and the way of where it leads.
pub type Number<'a> = (&'a str, &'a str, Option<(String, Act)>);

pub struct Sheet<'a> {
    pub items: Vec<Item>,
    /// The column that is being filled, and how far.
    pub x: f64,
    pub w: f64,
    pub y: f64,
    /// What is put down next lies on this.
    pub on: Ground,
    pub width: f64,
    measure: Measure<'a>,
}

/// A piece of a line: plain words, or the name of something and where it leads.
#[derive(Clone)]
pub enum Piece {
    Words(String),
    Name {
        text: String,
        /// What it is called where it has to be told from others.
        name: String,
        act: Act,
    },
}

/// A line of a list. Each part is left out when it is empty.
#[derive(Clone, Default)]
pub struct Entry {
    pub picture: Option<Picture>,
    pub mark: Option<Mark>,
    pub label: String,
    pub title: String,
    pub strong: bool,
    /// A line of its own under the title, which may lead somewhere else.
    pub under: Vec<Piece>,
    pub strip: Vec<Vec<Mark>>,
    pub right: String,
    pub name: String,
    pub act: Option<Act>,
}

impl<'a> Sheet<'a> {
    pub fn new(width: f64, measure: Measure<'a>) -> Self {
        let edge = if width < NARROW { 18.0 } else { 32.0 };
        Self {
            items: Vec::new(),
            x: edge,
            w: width - 2.0 * edge,
            y: 24.0,
            on: Ground::Paper,
            width,
            measure,
        }
    }

    pub fn narrow(&self) -> bool {
        self.width < NARROW
    }

    /// How wide a text is on one line.
    pub fn wide(&self, text: &str, font: Font) -> f64 {
        (self.measure)(text, font, 1e4).0.ceil()
    }

    pub fn tall(&self, text: &str, font: Font, w: f64) -> f64 {
        (self.measure)(text, font, w).1
    }

    pub fn put(&mut self, x: f64, y: f64, w: f64, h: f64, shape: Shape) -> &mut Item {
        self.items.push(Item {
            at: Rect { x, y, w, h },
            shape,
            on: self.on,
            act: None,
            name: String::new(),
        });
        self.items.last_mut().expect("an item was just added")
    }

    /// One line of text at a place, cut off at `w`.
    pub fn text(&mut self, x: f64, y: f64, w: f64, text: &str, font: Font, ink: Ink) -> &mut Item {
        let shape = Shape::Text {
            text: text.into(),
            font,
            ink,
            right: false,
            wrap: false,
        };
        self.put(x, y, w, font.line(), shape)
    }

    /// One line that ends at `x`, and how wide it is.
    pub fn right(&mut self, x: f64, y: f64, text: &str, font: Font, ink: Ink) -> f64 {
        let w = self.wide(text, font);
        let shape = Shape::Text {
            text: text.into(),
            font,
            ink,
            right: true,
            wrap: false,
        };
        self.put(x - w, y, w, font.line(), shape);
        w
    }

    /// Text on as many lines as it needs; gives their height.
    pub fn wrapped(&mut self, x: f64, y: f64, w: f64, text: &str, font: Font, ink: Ink) -> f64 {
        let h = self.tall(text, font, w);
        let shape = Shape::Text {
            text: text.into(),
            font,
            ink,
            right: false,
            wrap: true,
        };
        self.put(x, y, w, h, shape);
        h
    }

    /// A paragraph across the column, read out as written.
    pub fn paragraph(&mut self, text: &str, font: Font, ink: Ink) {
        let h = self.wrapped(self.x, self.y, self.w, text, font, ink);
        self.last().name = text.into();
        self.y += h;
    }

    fn last(&mut self) -> &mut Item {
        self.items.last_mut().expect("something was just put down")
    }

    pub fn notice(&mut self, notice: Option<&str>) {
        if let Some(notice) = notice {
            self.paragraph(notice, Font::Strong, Ink::Ink);
            self.y += 16.0;
        }
    }

    /// What the things below it are, if it has a page of its own.
    pub fn heading_of(&mut self, piece: Piece) {
        if let Piece::Name { text, name, act } = piece {
            let w = self.wide(&text, Font::Strong).min(self.w);
            let h = self.wrapped(self.x, self.y, w, &text, Font::Strong, Ink::Pen);
            let item = self.last();
            (item.name, item.act) = (name, Some(act));
            self.y += h + 8.0;
        }
    }

    /// What the things below it are.
    pub fn heading(&mut self, text: &str) {
        self.paragraph(text, Font::Strong, Ink::Ink);
        self.y += 6.0;
    }

    /// Words and names one after another, on as many lines as they need. A line never ends at a
    /// space that does not break, and that is written as any other.
    pub fn flow(&mut self, pieces: Vec<Piece>, font: Font) {
        let (left, right) = (self.x, self.x + self.w);
        let space = self.wide("a a", font) - self.wide("aa", font);
        let (mut x, line) = (left, font.line());
        let mut alone = false;
        let mut pieces = pieces.into_iter().peekable();
        while let Some(piece) = pieces.next() {
            let (mut words, name, act) = match piece {
                Piece::Words(words) => (words, String::new(), None),
                Piece::Name { text, name, act } => (text, name, Some(act)),
            };
            if alone {
                // The line starts anew, so nothing is left for a comma to part.
                words = words.trim_start_matches([',', '.', ':', ' ']).into();
                if words.is_empty() {
                    continue;
                }
                (x, self.y, alone) = (left, self.y + line + 2.0, false);
            }
            // A comma stands right behind what it follows.
            if words.starts_with([',', '.', ':']) && x > left {
                x -= space;
            }
            // The `of` or `in` before a name goes to the next line with it.
            let last = words.rsplit(' ').next().unwrap_or_default();
            let small = last.len() < 4 && last.chars().all(char::is_alphabetic);
            let with = match pieces.peek() {
                Some(Piece::Name { text, .. }) if act.is_none() && small => {
                    space + self.wide(text, font)
                }
                _ => 0.0,
            };
            // Too long for any line, the name has its own anyway.
            let with = if self.wide(last, font) + with > self.w {
                0.0
            } else {
                with
            };
            let whole = self.wide(&words, font);
            let fits = x + whole + with <= right;
            if act.is_some() && whole > self.w {
                // Too long for any line, so it has several to itself.
                if x > left {
                    self.y += line + 2.0;
                }
                let h = self.wrapped(left, self.y, self.w, &words, font, Ink::Pen);
                let item = self.last();
                (item.name, item.act) = (name, act);
                (alone, self.y) = (true, self.y + h - line);
                continue;
            }
            if act.is_some() || fits {
                // A name stays in one piece.
                if !fits && x > left {
                    (x, self.y) = (left, self.y + line + 2.0);
                }
                let w = whole.min(right - x);
                let ink = if act.is_some() { Ink::Pen } else { Ink::Soft };
                let words = words.replace('\u{a0}', " ");
                let item = self.text(x, self.y, w, &words, font, ink);
                item.name = if act.is_some() { name } else { words };
                item.act = act;
                x += w + space;
                continue;
            }
            let mut part = String::new();
            let mut start = x;
            let count = words.split(' ').count();
            for (index, word) in words.split(' ').enumerate() {
                let w = self.wide(word, font);
                let after = if index + 1 == count { with } else { 0.0 };
                if x + w + after > right && x > left {
                    if !part.is_empty() {
                        self.text(start, self.y, x - space - start, &part, font, Ink::Soft)
                            .name
                            .clone_from(&part);
                        part.clear();
                    }
                    (x, self.y) = (left, self.y + line + 2.0);
                    start = x;
                }
                if !part.is_empty() {
                    part.push(' ');
                }
                part.push_str(&word.replace('\u{a0}', " "));
                // As wide as it is drawn, not as its words are one by one.
                x = start + self.wide(&part, font) + space;
            }
            if !part.is_empty() {
                let w = (x - space - start).min(right - start);
                self.text(start, self.y, w, &part, font, Ink::Soft).name = part.clone();
            }
        }
        self.y += line;
    }

    /// Words that do something, as wide as they are; gives where the next may start.
    pub fn link(&mut self, x: f64, y: f64, text: &str, name: &str, act: Act) -> f64 {
        let w = self.wide(text, Font::Body).min(self.x + self.w - x);
        let item = self.text(x, y, w, text, Font::Body, Ink::Pen);
        item.name = name.into();
        item.act = Some(act);
        x + w + 18.0
    }

    /// The largest letters in which a text fills its place in so many lines. A long name gets
    /// smaller first and more lines then, and is never cut off.
    pub fn fit(&self, text: &str, w: f64, most: u8, lines: usize) -> Font {
        let fits = |size: u8, lines: usize| {
            let font = Font::Serif(size);
            #[expect(clippy::cast_precision_loss, reason = "a few lines")]
            let room = font.line() * lines as f64 + 1.0;
            let mut words = text.split(' ');
            words.all(|word| self.wide(word, font) <= w) && self.tall(text, font, w) <= room
        };
        let sizes = || NAMES.into_iter().rev().filter(|size| *size <= most);
        let few = sizes().find(|&size| size >= 30 && fits(size, lines));
        let more = || sizes().find(|&size| fits(size, lines + 1));
        Font::Serif(few.or_else(more).unwrap_or(NAMES[0]))
    }

    /// The name of what a page is about. It leads somewhere when the page is not its own. Gives the
    /// largest that a number below it may be, so that the name is what is seen first.
    pub fn title(&mut self, text: &str, name: &str, most: u8, act: Option<Act>) -> u8 {
        let font = self.fit(text, self.w, most, 2);
        let h = self.wrapped(self.x, self.y, self.w, text, font, Ink::Ink);
        let item = self.last();
        item.name = name.into();
        item.act = act;
        self.y += h;
        let smaller = NUMBERS.into_iter().rev();
        let mut smaller = smaller.filter(|size| Font::Big(*size).tall() < font.tall());
        smaller.next().unwrap_or(NUMBERS[0])
    }

    /// A number with what it counts under it, which is a link if the number leads somewhere. Gives
    /// its width.
    pub fn number(&mut self, x: f64, one: Number, most: u8, room: f64) -> f64 {
        let (text, caption, way) = one;
        let sizes = NUMBERS.into_iter().rev().filter(|size| *size <= most);
        let mut sizes = sizes.map(Font::Big);
        let font = sizes.find(|font| self.wide(text, *font) <= room);
        let font = font.unwrap_or(Font::Big(NUMBERS[0]));
        let (w, under) = (self.wide(text, font), self.wide(caption, Font::Body));
        let y = self.y;
        let (name, act) = match way {
            Some((name, act)) => (name, Some(act)),
            None => (format!("{text} {caption}"), None),
        };
        let soft = under.min(room);
        let ink = if act.is_some() { Ink::Pen } else { Ink::Soft };
        let item = self.text(x, y, w.min(room), text, font, Ink::Ink);
        (item.name, item.act) = (name.clone(), act.clone());
        let item = self.text(x, y + font.line(), soft, caption, Font::Body, ink);
        if act.is_some() {
            (item.name, item.act) = (name, act);
        }
        self.y = y + font.line() + Font::Body.line();
        w.max(under).min(room)
    }

    /// Numbers beside each other, all in the one size that has room for them. What does not fit
    /// beside the others even so goes under them.
    pub fn numbers(&mut self, all: Vec<Number>, most: u8) {
        #![expect(clippy::cast_precision_loss, reason = "a few numbers")]
        let gap = if self.narrow() { 24.0 } else { 40.0 };
        let wide = |sheet: &Self, font: Font, (text, caption, _): &Number| {
            sheet.wide(text, font).max(sheet.wide(caption, Font::Body))
        };
        let sizes = || NUMBERS.into_iter().rev().filter(|size| *size <= most);
        let beside = |size: &u8| {
            let each = all.iter().map(|one| wide(self, Font::Big(*size), one));
            each.sum::<f64>() + gap * (all.len() as f64 - 1.0) <= self.w
        };
        let alone = |size: &u8| {
            let mut all = all.iter();
            all.all(|(text, ..)| self.wide(text, Font::Big(*size)) <= self.w)
        };
        let size = sizes().find(beside).or_else(|| sizes().find(alone));
        let size = size.unwrap_or(NUMBERS[0]);
        let (left, mut x, mut y) = (self.x, self.x, self.y);
        let right = left + self.w;
        for one in all {
            let w = wide(self, Font::Big(size), &one);
            if x > left && x + w > right {
                (x, y) = (left, self.y + 10.0);
            }
            self.y = y;
            self.number(x, one, size, right - x);
            x += w + gap;
        }
    }

    /// A button as wide as its words, and where the next may start. It goes to the next line
    /// when there is no room for it.
    pub fn button(&mut self, x: f64, text: &str, main: bool, act: Act) -> f64 {
        self.button_of(x, text, main, 38.0, act)
    }

    pub fn button_of(&mut self, mut x: f64, text: &str, main: bool, h: f64, act: Act) -> f64 {
        let room = if h > 40.0 { 64.0 } else { 36.0 };
        let w = (self.wide(text, Font::Strong) + room).min(self.w);
        if x + w > self.x + self.w && x > self.x {
            (x, self.y) = (self.x, self.y + h + 8.0);
        }
        let shape = Shape::Button {
            text: text.into(),
            main,
        };
        let item = self.put(x, self.y, w, h, shape);
        item.name = text.into();
        item.act = Some(act);
        x + w + 10.0
    }

    pub fn picture(&mut self, at: Rect, picture: Picture, name: String, act: Option<Act>) {
        let item = self.put(at.x, at.y, at.w, at.h, Shape::Picture(picture));
        (item.name, item.act) = (name, act);
    }

    /// What a page is about: its picture at the left on a tile of its colour, and beside it what
    /// `fill` lays out.
    pub fn header(
        &mut self,
        on: Ground,
        picture: Option<(Picture, String, Option<Act>)>,
        fill: impl FnOnce(&mut Self),
    ) {
        let (w, h, gap) = if self.narrow() {
            (84.0, 126.0, 16.0)
        } else {
            (140.0, 210.0, 28.0)
        };
        self.tile(on, |sheet| {
            let (x, wide, top) = (sheet.x, sheet.w, sheet.y);
            if picture.is_some() {
                (sheet.x, sheet.w) = (x + w + gap, wide - w - gap);
            }
            fill(sheet);
            (sheet.x, sheet.w) = (x, wide);
            if let Some((picture, name, act)) = picture {
                sheet.picture(Rect { x, y: top, w, h }, picture, name, act);
                sheet.y = sheet.y.max(top + h);
            }
        });
        self.y += 24.0;
    }

    /// Something that can be pressed as a whole, as large as what `fill` lays out on it.
    pub fn card(&mut self, name: String, act: Act, fill: impl FnOnce(&mut Self)) {
        let (index, top) = (self.items.len(), self.y);
        // A little larger than what is on it, so that the highlight goes around it.
        let item = self.put(self.x - 8.0, top - 8.0, self.w + 16.0, 0.0, Shape::Row);
        (item.name, item.act) = (name, Some(act));
        fill(self);
        self.items[index].at.h = self.y - top + 8.0;
    }

    /// Puts what `fill` lays out on a tile across the column, which grows with it.
    pub fn tile(&mut self, on: Ground, fill: impl FnOnce(&mut Self)) -> usize {
        let pad = if self.narrow() { 16.0 } else { PAD };
        let (below, x, w) = (std::mem::replace(&mut self.on, on), self.x, self.w);
        let (index, top) = (self.items.len(), self.y);
        self.put(x, top, w, 0.0, Shape::Tile);
        (self.x, self.w, self.y) = (x + pad, w - 2.0 * pad, top + pad);
        fill(self);
        self.y += pad;
        self.items[index].at.h = self.y - top;
        (self.on, self.x, self.w) = (below, x, w);
        index
    }

    /// Whether these columns have no room beside each other.
    pub fn stacks(&self, parts: &[f64], gap: f64, least: f64) -> bool {
        #![expect(clippy::cast_precision_loss, reason = "a few columns")]
        let free = self.w - gap * (parts.len() as f64 - 1.0);
        let all: f64 = parts.iter().sum();
        parts.iter().any(|part| free * part / all < least)
    }

    /// Columns side by side, each so many parts of the width, or one under another when one of
    /// them would be narrower than `least`.
    pub fn columns(
        &mut self,
        parts: &[f64],
        gap: f64,
        least: f64,
        mut fill: impl FnMut(&mut Self, usize),
    ) {
        #![expect(clippy::cast_precision_loss, reason = "a few columns")]
        let (x, w, top) = (self.x, self.w, self.y);
        let free = w - gap * (parts.len() as f64 - 1.0);
        let all: f64 = parts.iter().sum();
        if self.stacks(parts, gap, least) {
            for index in 0..parts.len() {
                let before = self.y;
                fill(self, index);
                if self.y > before && index + 1 < parts.len() {
                    self.y += GAP;
                }
            }
            return;
        }
        let mut bottom = top;
        for (index, part) in parts.iter().enumerate() {
            (self.y, self.w) = (top, (free * part / all).floor());
            fill(self, index);
            bottom = bottom.max(self.y);
            self.x += self.w + gap;
        }
        (self.x, self.w, self.y) = (x, w, bottom);
    }

    /// Things of one width in as many columns as fit, row by row.
    pub fn grid<T>(
        &mut self,
        things: &[T],
        least: f64,
        (gap, down): (f64, f64),
        mut put: impl FnMut(&mut Self, &T),
    ) {
        #![expect(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a few columns"
        )]
        let count = ((self.w + gap) / (least + gap)).floor().max(1.0);
        let (x, whole) = (self.x, self.w);
        let w = ((whole - gap * (count - 1.0)) / count).floor();
        for row in things.chunks(count as usize) {
            let (top, mut bottom) = (self.y, self.y);
            for (index, thing) in row.iter().enumerate() {
                (self.x, self.w, self.y) = (x + index as f64 * (w + gap), w, top);
                put(self, thing);
                bottom = bottom.max(self.y);
            }
            (self.x, self.w, self.y) = (x, whole, bottom + down);
        }
        if !things.is_empty() {
            self.y -= down;
        }
    }

    /// The lines of a list, each of which can be pressed from end to end.
    pub fn list(&mut self, entries: Vec<Entry>) {
        let labels = entries.iter().map(|entry| match &*entry.label {
            "" => 0.0,
            label => self.wide(label, Font::Body) + 10.0,
        });
        let labels = labels.fold(0.0, f64::max);
        for (index, entry) in entries.into_iter().enumerate() {
            if index > 0 {
                self.put(self.x, self.y, self.w, 1.0, Shape::Line);
                self.y += 1.0;
            }
            self.entry(entry, labels);
        }
    }

    fn entry(&mut self, entry: Entry, labels: f64) {
        const CHEVRON: f64 = 20.0;
        let (x, w, top) = (self.x, self.w, self.y);
        let back = self.items.len();
        let row = self.put(x - 8.0, top, w + 16.0, 0.0, Shape::Row);
        row.name = entry.name;
        let leads = entry.act.is_some();
        row.act = entry.act;
        let picture = entry.picture.as_ref().map(|picture| match picture.kind {
            Kind::Video => (96.0, 54.0),
            _ => (32.0, 48.0),
        });
        let (mut left, mut right) = (x, x + w);
        if leads {
            right -= CHEVRON;
        }
        if let Some((w, _)) = picture {
            left += w + 12.0;
        }
        if entry.mark.is_some() {
            left += 22.0;
        }
        let words = left;
        left += labels;
        let side = self.wide(&entry.right, Font::Small);
        let room = right - left - if side > 0.0 { side + 12.0 } else { 0.0 };
        let font = if entry.strong {
            Font::Strong
        } else {
            Font::Body
        };
        // What is under the title may need its own lines, so its height is found by putting it.
        let title = self.tall(&entry.title, font, room);
        let strip = if entry.strip.is_empty() { 0.0 } else { 14.0 };
        let first = self.items.len();
        let mut words_tall = title + strip;
        if !entry.under.is_empty() {
            (self.x, self.w, self.y) = (left, room, top + title);
            self.flow(entry.under, Font::Small);
            words_tall = self.y - top + strip;
            (self.x, self.w) = (x, w);
        }
        let tall = words_tall.max(picture.map_or(0.0, |(_, h)| h)).max(20.0) + 16.0;
        let start = top + ((tall - words_tall) / 2.0).floor();
        // A cover beside many lines starts where they do.
        let high = (tall - words_tall).min(tall - picture.map_or(0.0, |(_, h)| h)) / 2.0;
        for item in &mut self.items[first..] {
            item.at.y += start - top;
        }
        if let (Some(picture), Some((w, h))) = (entry.picture, picture) {
            self.put(x, top + high.floor(), w, h, Shape::Picture(picture));
        }
        if let Some(mark) = entry.mark {
            self.put(words - 22.0, start + 4.5, 11.0, 11.0, Shape::Square(mark));
        }
        if !entry.label.is_empty() {
            self.text(words, start, labels - 10.0, &entry.label, font, Ink::Soft);
        }
        self.wrapped(left, start, room, &entry.title, font, Ink::Ink);
        if !entry.strip.is_empty() {
            let h = start + words_tall - 8.0;
            self.strip(left, h, room, &entry.strip);
        }
        if side > 0.0 {
            let y = top + ((tall - 16.0) / 2.0).floor();
            self.right(right - 4.0, y, &entry.right, Font::Small, Ink::Soft);
        }
        if leads {
            let y = top + ((tall - 12.0) / 2.0).floor();
            self.put(x + w - 8.0, y, 7.0, 12.0, Shape::Chevron(true));
        }
        self.items[back].at.h = tall;
        self.y = top + tall;
    }

    /// A small square for each section, in a group for each chapter; gives its height.
    pub fn strip(&mut self, x: f64, y: f64, w: f64, groups: &[Vec<Mark>]) -> f64 {
        const SIDE: f64 = 7.0;
        let (mut at, mut down) = (0.0, 0.0);
        let mut cells = Vec::new();
        for group in groups {
            for mark in group {
                if at + SIDE > w {
                    (at, down) = (0.0, down + SIDE + 3.0);
                }
                cells.push((at, down, *mark));
                at += SIDE + 2.0;
            }
            at += 5.0;
        }
        self.put(x, y, w, down + SIDE, Shape::Strip(cells));
        down + SIDE
    }

    /// The names of the pages, which stay at the top, and at the right end the session that is
    /// under way, in the longest of these words that has room.
    pub fn bar(&mut self, today: Day, page: &Page, back: bool, running: &[String]) {
        self.put(0.0, 0.0, self.width, BAR, Shape::Tile);
        let narrow = self.narrow();
        let font = if narrow { Font::Small } else { Font::Body };
        let (top, h) = (11.0, 32.0);
        let words = top + (h - font.line()) / 2.0;
        let room = if narrow { 7.0 } else { 11.0 };
        let mut x = self.x - 8.0;
        // It is always there, so nothing beside it moves.
        if back {
            let item = self.put(x, top, 28.0, h, Shape::Row);
            (item.name, item.act) = ("Back".into(), Some(Act::Back));
            self.put(x + 10.0, top + 10.0, 7.0, 12.0, Shape::Chevron(false));
        }
        x += if narrow { 30.0 } else { 36.0 };
        let current = match page {
            Page::Today => 0,
            Page::Day(_) => 1,
            Page::Books | Page::Book(_) => 3,
            Page::Videos | Page::Video(_) => 4,
            _ => 2,
        };
        let tabs = [
            ("Today", Page::Today),
            ("Calendar", Page::Day(today)),
            ("Courses", Page::Courses),
            ("Books", Page::Books),
            ("Videos", Page::Videos),
        ];
        for (index, (text, page)) in tabs.into_iter().enumerate() {
            let here = index == current;
            let w = self.wide(text, font);
            if here {
                self.on = Ground::Panel;
                self.put(x, top, w + 2.0 * room, h, Shape::Tile);
            }
            let item = self.put(x, top, w + 2.0 * room, h, Shape::Row);
            (item.name, item.act) = (text.into(), Some(Act::Go(page)));
            let ink = if here { Ink::Ink } else { Ink::Soft };
            self.text(x + room, words, w, text, font, ink);
            self.on = Ground::Paper;
            x += w + 2.0 * room + if narrow { 0.0 } else { 4.0 };
        }
        let free = x + 16.0;
        let x = self.x + self.w - 24.0;
        let fits = |words: &&String| free + self.wide(words, Font::Small) + 24.0 <= x - 8.0;
        if let Some(said) = running.iter().find(fits).filter(|_| !narrow) {
            let w = self.wide(said, Font::Small);
            self.on = Ground::Yellow;
            let item = self.put(x - 8.0 - w - 24.0, top + 2.0, w + 24.0, 28.0, Shape::Tile);
            (item.name, item.act) = (now(running), Some(Act::Go(Page::Today)));
            self.text(x - 20.0 - w, top + 8.0, w, said, Font::Small, Ink::Ink);
            self.on = Ground::Paper;
        }
        let item = self.put(x, top, 32.0, h, Shape::Row);
        (item.name, item.act) = ("Settings".into(), Some(Act::Menu));
        self.text(x + 6.0, top + 6.0, 20.0, "•••", Font::Body, Ink::Soft);
        self.y = BAR + 14.0;
    }

    /// The session under way across a narrow window, whose bar has no room for it.
    pub fn under_way(&mut self, running: &[String]) {
        const TALL: f64 = 32.0;
        let Some(said) = running.first().filter(|_| self.narrow()) else {
            return;
        };
        self.on = Ground::Yellow;
        let item = self.put(0.0, BAR, self.width, TALL, Shape::Tile);
        (item.name, item.act) = (now(running), Some(Act::Go(Page::Today)));
        self.text(self.x, BAR + 8.0, self.w, said, Font::Small, Ink::Ink);
        self.on = Ground::Paper;
        self.y += TALL;
    }
}

/// What the way to the running session is called.
fn now(running: &[String]) -> String {
    let said = running.first().map_or("", String::as_str);
    format!("Under way: {said}")
}

pub fn words(text: impl Into<String>) -> Piece {
    Piece::Words(text.into())
}
