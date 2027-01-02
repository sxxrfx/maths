//! The record: every course, section, session and check. In memory it is plain lists. In the file
//! it is one line of text for each row, so opening it is one read and one pass, and the reading
//! list, squeezed, after them.

use std::{borrow::Cow, collections::HashSet};

use crate::{
    day::Day,
    store::{Error, Result, refuse},
};

/// The first word of the file and its version.
const NAME: &str = "maths";
const VERSION: u32 = 2;

/// What a field may hold, beyond being text, a number or a day.
#[derive(Debug, Clone, Copy)]
pub enum Rule {
    Any,
    /// Not empty.
    Filled,
    /// One word that can stand in a command and in front of `/` and `:`.
    Name,
    /// One of these words. A new row starts with the first.
    Words(&'static str),
    /// One of these words, and it has to be said which.
    Choice(&'static str),
    /// From the first number to the second. A field that can be empty may be.
    Between(i64, i64),
}

impl Rule {
    fn allows(self, text: &str) -> bool {
        match self {
            Self::Any => true,
            Self::Filled => !text.is_empty(),
            Self::Name => {
                let divides = |letter: char| letter.is_whitespace() || "/:".contains(letter);
                !text.is_empty() && !text.contains(divides)
            }
            Self::Words(words) | Self::Choice(words) => words.split(' ').any(|word| word == text),
            Self::Between(low, high) => {
                text.is_empty() || text.parse().is_ok_and(|n| (low..=high).contains(&n))
            }
        }
    }

    /// Why a value is refused.
    fn refuse<T>(self, field: &str, text: &str) -> Result<T> {
        let known = match self {
            Self::Words(words) | Self::Choice(words) => {
                format!(" It is one of {}.", words.replace(' ', ", "))
            }
            Self::Between(low, i64::MAX) => format!(" It is a number from {low}."),
            Self::Between(low, high) => format!(" It is a number from {low} to {high}."),
            Self::Name => " It is one word without / or :.".into(),
            Self::Any | Self::Filled => String::new(),
        };
        let text = if text.is_empty() { "empty" } else { text };
        refuse(format!(
            "That value is not allowed: {field} cannot be {text}.{known}"
        ))
    }
}

/// A value as the text of one cell. Nothing is an empty cell.
pub trait Cell: Sized {
    fn read(text: Cow<str>) -> Option<Self>;
    fn show(&self) -> Cow<'_, str>;
}

impl Cell for String {
    fn read(text: Cow<str>) -> Option<Self> {
        Some(text.into_owned())
    }
    fn show(&self) -> Cow<'_, str> {
        self.into()
    }
}

impl Cell for i64 {
    fn read(text: Cow<str>) -> Option<Self> {
        text.parse().ok()
    }
    fn show(&self) -> Cow<'_, str> {
        self.to_string().into()
    }
}

impl Cell for bool {
    fn read(text: Cow<str>) -> Option<Self> {
        i64::read(text).map(|number| number != 0)
    }
    fn show(&self) -> Cow<'_, str> {
        if *self { "1" } else { "0" }.into()
    }
}

impl Cell for Day {
    fn read(text: Cow<str>) -> Option<Self> {
        Self::parse(&text)
    }
    fn show(&self) -> Cow<'_, str> {
        self.to_string().into()
    }
}

impl<T: Cell> Cell for Option<T> {
    fn read(text: Cow<str>) -> Option<Self> {
        if text.is_empty() {
            Some(None)
        } else {
            T::read(text).map(Some)
        }
    }
    fn show(&self) -> Cow<'_, str> {
        self.as_ref().map_or(Cow::Borrowed(""), T::show)
    }
}

/// A row whose fields can be reached by their names.
pub trait Row {
    /// Each field and what it may hold, in the order of the file.
    fn fields(&self) -> &'static [(&'static str, Rule)];
    fn cells(&self) -> Vec<Cow<'_, str>>;
    /// Stores a value; `None` when the field cannot hold it.
    fn store(&mut self, field: &str, text: &str) -> Option<()>;

    /// The text of one field.
    fn get(&self, field: &str) -> String {
        let at = self.fields().iter().position(|(name, _)| *name == field);
        at.map_or_else(String::new, |at| self.cells().swap_remove(at).into_owned())
    }

    /// Stores a value, or says why the field does not take it.
    fn put(&mut self, field: &str, text: &str) -> Result<()> {
        let rule = self.fields().iter().find(|(name, _)| *name == field);
        let rule = rule.map_or(Rule::Any, |(_, rule)| *rule);
        if rule.allows(text) && self.store(field, text).is_some() {
            Ok(())
        } else {
            rule.refuse(field, text)
        }
    }

    /// Refuses a row with a value its field may not hold.
    fn check(&self) -> Result<()> {
        for ((field, rule), cell) in self.fields().iter().zip(self.cells()) {
            if !rule.allows(&cell) {
                return rule.refuse(field, &cell);
            }
        }
        Ok(())
    }
}

/// A row as it starts out, before anything is said about it.
pub fn fresh<T: Row + Default>() -> T {
    let mut row = T::default();
    for (field, rule) in row.fields() {
        if let Rule::Words(words) = rule {
            row.store(field, words.split(' ').next().unwrap_or_default());
        }
    }
    row
}

macro_rules! rows {
    ($($(#[$doc:meta])* $row:ident { $($(#[$note:meta])* $field:ident: $type:ty = $rule:expr,)* })*) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Default, PartialEq, Eq)]
        pub struct $row { $($(#[$note])* pub $field: $type,)* }

        impl $row {
            fn read<'a>(mut cells: impl Iterator<Item = Cow<'a, str>>) -> Option<Self> {
                // A file from before a field was there has a shorter line.
                Some(Self { $($field: Cell::read(cells.next().unwrap_or_default())?,)* })
            }
        }

        impl Row for $row {
            fn fields(&self) -> &'static [(&'static str, Rule)] {
                &[$((stringify!($field), $rule),)*]
            }
            fn cells(&self) -> Vec<Cow<'_, str>> {
                vec![$(self.$field.show(),)*]
            }
            fn store(&mut self, field: &str, text: &str) -> Option<()> {
                match field {
                    $(stringify!($field) => self.$field = Cell::read(text.into())?,)*
                    _ => return None,
                }
                Some(())
            }
        }
    )*};
}

use Rule::{Any, Between, Choice, Filled, Name, Words};

rows! {
    Subject {
        id: String = Name,
        name: String = Filled,
        book: String = Any,
        file: Option<String> = Any,
        thread: Option<String> = Any,
        status: String = Words("active queued done"),
        role: String = Words("main light"),
        cover: Option<String> = Any,
        position: i64 = Any,
        /// How many pages its file has before the one with a 1 printed on it, once the app has
        /// looked.
        front: Option<i64> = Any,
    }

    Section {
        id: i64 = Any,
        subject: String = Filled,
        label: String = Filled,
        title: String = Filled,
        chapter: String = Any,
        /// Where the file of the book has it, counted from the cover.
        page: Option<i64> = Between(1, i64::MAX),
        status: String = Words("todo doing done"),
        read_on: Option<Day> = Any,
        done_on: Option<Day> = Any,
        position: i64 = Any,
        /// Labels of the sections it builds on, `proofs/5.1` for another subject's.
        needs: String = Any,
    }

    Exercise {
        section: i64 = Any,
        label: String = Filled,
        difficulty: String = Choice("routine medium hard"),
        result: String = Words("assigned unaided hint unsolved"),
        changed_on: Day = Any,
        due_on: Option<Day> = Any,
    }

    Video {
        id: i64 = Any,
        subject: String = Filled,
        section: Option<i64> = Any,
        title: String = Filled,
        url: String = Filled,
        minutes: Option<i64> = Any,
        image: Option<String> = Any,
        status: String = Words("todo done"),
        done_on: Option<Day> = Any,
        position: i64 = Any,
    }

    /// One sitting. From `finished` on it says what it changed, so that undo can put it back:
    /// whether it closed the section, the kind and place of the turn it used up, and the check it
    /// recorded with the lines of the check, its subject and its course from before.
    Session {
        id: i64 = Any,
        subject: Option<String> = Any,
        section: Option<i64> = Any,
        day: Day = Any,
        minutes: i64 = Between(0, i64::MAX),
        kind: String = Choice("study tutor review"),
        note: String = Any,
        finished: bool = Any,
        took: Option<String> = Any,
        took_at: Option<i64> = Any,
        exam: Option<i64> = Any,
        before: String = Any,
    }

    Skill {
        subject: String = Filled,
        name: String = Filled,
        level: i64 = Between(0, 5),
        changed_on: Day = Any,
    }

    /// A check on a chapter or a whole subject; the placement check has no subject.
    Exam {
        id: i64 = Any,
        subject: Option<String> = Any,
        chapter: Option<String> = Any,
        title: String = Filled,
        kind: String = Choice("diagnostic chapter review tutor final"),
        due_on: Option<Day> = Any,
        status: String = Words("upcoming passed failed"),
        score: Option<String> = Any,
        taken_on: Option<Day> = Any,
        auto: bool = Any,
    }

    Course {
        id: String = Filled,
        title: String = Filled,
        phase: i64 = Between(1, 5),
        strand: String = Any,
        harvard: String = Any,
        book: String = Any,
        note: String = Any,
        subject: Option<String> = Any,
        status: String = Words("later next done"),
        position: i64 = Any,
    }

    /// One place in the order of courses.
    Turn {
        subject: String = Filled,
        kind: String = Words("study tutor"),
    }

    Setting {
        key: String = Filled,
        value: String = Any,
    }
}

impl Exam {
    /// Whether both are attempts at one check.
    pub fn same(&self, other: &Self) -> bool {
        let by_title = !["chapter", "final"].contains(&&*self.kind);
        (&self.subject, &self.kind, &self.chapter) == (&other.subject, &other.kind, &other.chapter)
            && (!by_title || self.title == other.title)
    }

    /// The chapter it is on, or its title.
    pub fn name(&self) -> &str {
        let chapter = self.chapter.as_ref().filter(|_| self.kind == "chapter");
        chapter.unwrap_or(&self.title)
    }

    /// `Passed, 4/5`.
    pub fn result(&self) -> String {
        let word = match self.status.as_str() {
            "passed" => "Passed",
            "failed" => "Not passed",
            _ => return "Not taken".into(),
        };
        let score = self.score.as_ref().filter(|score| !score.is_empty());
        score.map_or_else(|| word.into(), |score| format!("{word}, {score}"))
    }
}

macro_rules! tables {
    ($($word:literal $table:ident: $row:ident,)*) => {
        #[derive(Debug, Clone, Default, PartialEq, Eq)]
        pub struct Record {
            $(pub $table: Vec<$row>,)*
            /// The reading list and what the old app left, squeezed; `books` reads it.
            pub rest: Vec<u8>,
        }

        impl Record {
            fn line(&mut self, line: &str) -> Option<()> {
                let (word, cells) = line.split_once('\t')?;
                let cells = cells.split('\t').map(plain);
                match word {
                    $($word => self.$table.push($row::read(cells)?),)*
                    _ => return None,
                }
                Some(())
            }

            /// Reads lines that `text` wrote.
            pub fn lines(text: &str) -> Result<Self> {
                let mut record = Self::default();
                for line in text.lines() {
                    record.line(line).ok_or_else(|| {
                        Error::Damaged(format!("this line cannot be read: {line}"))
                    })?;
                }
                Ok(record)
            }

            /// One line for each row.
            pub fn text(&self) -> String {
                let mut text = String::with_capacity(64 * 1024);
                $(for row in &self.$table {
                    text.push_str($word);
                    for cell in row.cells() {
                        text.push('\t');
                        text.push_str(&escaped(&cell));
                    }
                    text.push('\n');
                })*
                text
            }

            fn check_cells(&self) -> Result<()> {
                $(self.$table.iter().try_for_each(Row::check)?;)*
                Ok(())
            }

            /// The rows of the list with this name.
            pub fn rows(&mut self, list: &str) -> Vec<&mut dyn Row> {
                match list {
                    $($word => self.$table.iter_mut().map(|row| row as &mut dyn Row).collect(),)*
                    _ => Vec::new(),
                }
            }

            /// Adds a row with these fields to the list with this name.
            pub fn insert(&mut self, list: &str, cells: &[(&str, String)]) -> Result<()> {
                match list {
                    $($word => {
                        let mut row = fresh::<$row>();
                        for (field, text) in cells {
                            row.put(field, text)?;
                        }
                        self.$table.push(row);
                    })*
                    _ => return refuse(format!("There is no list of {list}.")),
                }
                Ok(())
            }

            /// Removes these rows from the list with this name, and what belonged to them.
            pub fn remove(&mut self, list: &str, gone: impl Fn(&dyn Row) -> bool) {
                match list {
                    $($word => self.$table.retain(|row| !gone(row)),)*
                    _ => {}
                }
                self.tidy();
            }
        }
    };
}

tables! {
    "subject" subjects: Subject,
    "section" sections: Section,
    "exercise" exercises: Exercise,
    "video" videos: Video,
    "session" sessions: Session,
    "skill" skills: Skill,
    "exam" exams: Exam,
    "course" courses: Course,
    "order" order: Turn,
    "queue" queue: Turn,
    "setting" settings: Setting,
}

/// Tabs and line ends divide the file, so inside a cell they are written as `\t` and `\n`.
fn escaped(cell: &str) -> Cow<'_, str> {
    if !cell.contains(['\\', '\t', '\n']) {
        return cell.into();
    }
    let cell = cell.replace('\\', "\\\\");
    cell.replace('\t', "\\t").replace('\n', "\\n").into()
}

fn plain(cell: &str) -> Cow<'_, str> {
    if !cell.contains('\\') {
        return cell.into();
    }
    let mut text = String::with_capacity(cell.len());
    let mut letters = cell.chars();
    while let Some(letter) = letters.next() {
        text.push(match letter {
            '\\' => match letters.next() {
                Some('t') => '\t',
                Some('n') => '\n',
                other => other.unwrap_or('\\'),
            },
            letter => letter,
        });
    }
    text.into()
}

/// A number that changes with any byte, to tell a damaged file from a whole one. It is no
/// protection from someone who means to deceive.
pub fn sum(bytes: &[u8]) -> u64 {
    const ODD: u64 = 0x9e37_79b9_7f4a_7c15;
    let step = |sum: u64, word: u64| (sum ^ word).wrapping_mul(ODD).rotate_left(29);
    let (words, left) = bytes.as_chunks();
    let words = words.iter().map(|word| u64::from_le_bytes(*word));
    let left = left.iter().map(|byte| u64::from(*byte));
    let sum = words.chain(left).fold(bytes.len() as u64, step);
    sum ^ (sum >> 32)
}

impl Record {
    /// Reads a file: a line with the version, the sum of everything after it and the length of the
    /// text, then the text, then the squeezed part.
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let damaged = |why: &str| Error::Damaged(why.into());
        let end = bytes.iter().take(80).position(|&byte| byte == b'\n');
        let head = end.and_then(|end| str::from_utf8(&bytes[..end]).ok());
        let head = head.unwrap_or_default();
        let last = head.rfind(' ').map_or(0, |space| space + 1);
        let mut head = head.split(' ');
        if head.next() != Some(NAME) {
            return Err(damaged("the file is not a Maths file"));
        }
        if head.next().and_then(|version| version.parse().ok()) > Some(VERSION) {
            return refuse(
                "The study data was saved by a newer version of Maths. Update this one.",
            );
        }
        let kept = head
            .next()
            .and_then(|sum| u64::from_str_radix(sum, 16).ok());
        if kept != Some(sum(&bytes[last..])) {
            return Err(damaged("part of the file is missing or changed"));
        }
        let whole = &bytes[end.unwrap_or(0) + 1..];
        let long = head.next().and_then(|long| long.parse().ok());
        let (text, rest) = long
            .and_then(|long| whole.split_at_checked(long))
            .ok_or_else(|| damaged("the file has no true length"))?;
        let text = str::from_utf8(text).map_err(|_| damaged("the file is not text"))?;
        Ok(Self {
            rest: rest.to_vec(),
            ..Self::lines(text)?
        })
    }

    pub fn write(&self) -> Vec<u8> {
        let text = self.text();
        let long = format!("{}\n", text.len());
        let whole = [long.as_bytes(), text.as_bytes(), &self.rest].concat();
        let head = format!("{NAME} {VERSION} {:016x} ", sum(&whole));
        [head.as_bytes(), &whole].concat()
    }

    /// Puts every list in the order it is read in.
    pub fn sort(&mut self) {
        let by = |a: (i64, &str), b: (i64, &str)| a.cmp(&b);
        self.subjects
            .sort_by(|a, b| by((a.position, &a.id), (b.position, &b.id)));
        self.sections.sort_by_key(|row| (row.position, row.id));
        self.videos.sort_by_key(|row| (row.position, row.id));
        self.sessions.sort_by_key(|row| row.id);
        self.exams.sort_by_key(|row| row.id);
        self.courses
            .sort_by(|a, b| (a.phase, a.position, &a.id).cmp(&(b.phase, b.position, &b.id)));
        self.skills
            .sort_by(|a, b| by((a.level, &a.name), (b.level, &b.name)));
        // `2` comes before `10`, and `10a` right after it.
        let number = |label: &str| -> i64 {
            let digits = label.bytes().take_while(u8::is_ascii_digit).count();
            label[..digits].parse().unwrap_or(0)
        };
        self.exercises.sort_by(|a, b| {
            (a.section, number(&a.label), &a.label).cmp(&(b.section, number(&b.label), &b.label))
        });
    }

    /// Lets go of whatever belonged to a subject or a section that is no longer there.
    fn tidy(&mut self) {
        let subjects: Vec<String> = self.subjects.iter().map(|row| row.id.clone()).collect();
        self.sections.retain(|row| subjects.contains(&row.subject));
        self.videos.retain(|row| subjects.contains(&row.subject));
        self.skills.retain(|row| subjects.contains(&row.subject));
        self.order.retain(|row| subjects.contains(&row.subject));
        self.queue.retain(|row| subjects.contains(&row.subject));
        let there =
            |subject: &Option<String>| subject.as_ref().is_none_or(|id| subjects.contains(id));
        self.sessions.retain(|row| there(&row.subject));
        self.exams.retain(|row| there(&row.subject));
        for course in &mut self.courses {
            course.subject.take_if(|id| !subjects.contains(id));
        }
        let sections: HashSet<i64> = self.sections.iter().map(|row| row.id).collect();
        self.exercises.retain(|row| sections.contains(&row.section));
        for video in &mut self.videos {
            video.section.take_if(|id| !sections.contains(id));
        }
        let exams: HashSet<i64> = self.exams.iter().map(|row| row.id).collect();
        for session in &mut self.sessions {
            session.section.take_if(|id| !sections.contains(id));
            if session.exam.take_if(|id| !exams.contains(id)).is_some() {
                session.before.clear();
            }
        }
    }

    /// Refuses a record that contradicts itself. Every change passes here before it is saved.
    pub fn check(&self) -> Result<()> {
        self.check_cells()?;
        let subject = |id: &str| self.subjects.iter().any(|subject| subject.id == id);
        let named = [
            self.sections.iter().map(|row| &row.subject).collect(),
            self.videos.iter().map(|row| &row.subject).collect(),
            self.skills.iter().map(|row| &row.subject).collect(),
            self.sessions.iter().flat_map(|row| &row.subject).collect(),
            self.exams.iter().flat_map(|row| &row.subject).collect(),
            self.courses.iter().flat_map(|row| &row.subject).collect(),
            self.order.iter().map(|row| &row.subject).collect(),
            self.queue
                .iter()
                .map(|row| &row.subject)
                .collect::<Vec<_>>(),
        ];
        if let Some(id) = named.into_iter().flatten().find(|id| !subject(id)) {
            return refuse(format!(
                "Something here belongs to a subject {id}, and there is none."
            ));
        }
        let sections = once("section", self.sections.iter().map(|row| row.id))?;
        let mut placed = (self.exercises.iter().map(|row| row.section))
            .chain(self.videos.iter().filter_map(|row| row.section))
            .chain(self.sessions.iter().filter_map(|row| row.section));
        if let Some(id) = placed.find(|id| sections.binary_search(id).is_err()) {
            return refuse(format!(
                "Something here belongs to a section numbered {id}, and there is none."
            ));
        }
        once("subject", self.subjects.iter().map(|row| &row.id))?;
        once(
            "section",
            self.sections.iter().map(|row| (&row.subject, &row.label)),
        )?;
        once(
            "exercise",
            self.exercises.iter().map(|row| (row.section, &row.label)),
        )?;
        once("video", self.videos.iter().map(|row| row.id))?;
        once("session", self.sessions.iter().map(|row| row.id))?;
        once(
            "skill",
            self.skills.iter().map(|row| (&row.subject, &row.name)),
        )?;
        once("check", self.exams.iter().map(|row| row.id))?;
        once("course", self.courses.iter().map(|row| &row.id))?;
        Ok(())
    }

    pub fn section(&mut self, id: i64) -> Option<&mut Section> {
        self.sections.iter_mut().find(|section| section.id == id)
    }

    pub fn setting(&self, key: &str) -> Option<&str> {
        let kept = self.settings.iter().find(|setting| setting.key == key)?;
        Some(&kept.value)
    }

    pub fn set(&mut self, key: &str, value: Option<&str>) {
        self.settings.retain(|setting| setting.key != key);
        self.settings.extend(value.map(|value| Setting {
            key: key.into(),
            value: value.into(),
        }));
    }
}

/// The keys in order, if none is there twice.
fn once<T: Ord>(what: &str, keys: impl Iterator<Item = T>) -> Result<Vec<T>> {
    let mut keys: Vec<T> = keys.collect();
    keys.sort_unstable();
    if keys.windows(2).any(|pair| pair[0] == pair[1]) {
        return refuse(format!("There is already such a {what}."));
    }
    Ok(keys)
}

impl Session {
    /// Its note in one line, if it has one.
    pub fn said(&self) -> Option<String> {
        let words: Vec<_> = self.note.split_whitespace().collect();
        (!words.is_empty()).then(|| words.join(" "))
    }
}

/// The number after the highest one in use.
pub fn next(ids: impl Iterator<Item = i64>) -> i64 {
    ids.max().unwrap_or(0) + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_reads_back_as_written() {
        let mut record = Record::default();
        record.sessions.push(Session {
            id: 1,
            day: Day(20_000),
            minutes: 5,
            kind: "review".into(),
            note: "a\tb\\n\nc \\ ½".into(),
            ..fresh()
        });
        record.set("clock", Some("1000 geo s21"));
        record.rest = vec![0, 10, 255, 9];
        let bytes = record.write();
        assert_eq!(Record::read(&bytes).unwrap(), record);
        for at in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[at] ^= 1;
            assert!(Record::read(&changed).is_err(), "byte {at}");
            assert!(Record::read(&bytes[..at]).is_err(), "cut at {at}");
        }
    }

    #[test]
    fn a_record_that_contradicts_itself_is_refused() {
        let subject = Subject {
            id: "geo".into(),
            name: "Geometry".into(),
            ..fresh()
        };
        let mut record = Record {
            subjects: vec![subject.clone()],
            ..Record::default()
        };
        record.check().unwrap();
        record.queue.push(Turn {
            subject: "num".into(),
            ..fresh()
        });
        assert!(record.check().is_err());
        record.queue.clear();
        record.subjects.push(subject);
        assert!(record.check().is_err());
        record.subjects.pop();
        record.subjects[0].status = "paused".into();
        assert!(record.check().is_err());
    }
}
