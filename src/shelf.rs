//! The books of the reading list, as the pages show them.

use serde_json::Value;

use crate::{books, record::Record, store::Result};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Book {
    /// What its page is called: the course it is the book of, if that is being studied, or else
    /// its number in the list.
    pub key: String,
    /// The course whose list it is on.
    pub course: String,
    pub author: String,
    pub title: String,
    pub edition: String,
    /// `book`, `video` for a lecture series, `notes` or `other`.
    pub kind: String,
    pub level: String,
    pub role: String,
    /// Whom it suits, and what it does well.
    pub why: String,
    /// A free copy, or where a lecture series lives.
    pub link: Option<String>,
    /// Where its cover is to be had.
    pub cover: Option<String>,
    /// The book that the course follows, and one that is to be used beside it.
    pub plan: bool,
    pub chosen: bool,
    pub uses: Vec<Use>,
}

/// A department that assigns a book, and for what.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Use {
    pub university: String,
    pub course: String,
    pub link: Option<String>,
}

impl Book {
    /// Whether it is a series of lectures to watch.
    pub fn lectures(&self) -> bool {
        self.kind == "video"
    }

    /// Its name without what comes after a colon.
    pub fn short(&self) -> &str {
        short(&self.title)
    }

    /// The first author's family name.
    pub fn family(&self) -> &str {
        let first = self.author.split([',', '&']).next().unwrap_or_default();
        first.split(" and ").next().unwrap_or_default().trim()
    }

    /// Whether a course means this book, or chapters of it, by `Axler, Linear Algebra Done Right`.
    pub fn goes_by(&self, text: &str) -> bool {
        text.starts_with(self.family())
            && whole(text).ends_with(&format!(", {}", whole(&self.title)))
    }

    /// `3rd edition, 2019`.
    pub fn edition(&self) -> String {
        let ends = ["st", "nd", "rd", "th"];
        let (number, rest) = self.edition.split_once(',').unwrap_or((&self.edition, ""));
        if !number.contains(' ') && ends.iter().any(|end| number.ends_with(end)) {
            let gap = if rest.is_empty() { "" } else { "," };
            return format!("{number} edition{gap}{rest}");
        }
        self.edition.clone()
    }
}

/// A title without its second half: `How to Prove It: A Structured Approach`.
pub fn short(title: &str) -> &str {
    title.split_once(": ").map_or(title, |(title, _)| title)
}

/// The name of a book without its second half, its edition and the chapters that are read.
fn whole(title: &str) -> &str {
    let cut = [": ", " (", ", chapters "].map(|end| title.find(end));
    &title[..cut.into_iter().flatten().min().unwrap_or(title.len())]
}

/// A studied course's book as its course names it: `Axler, Linear Algebra Done Right (4th ed.)`.
pub fn named(text: &str) -> Book {
    let (text, edition) = match text.rsplit_once(" (") {
        Some((text, edition)) if edition.ends_with(')') => {
            let edition = edition.trim_end_matches(')').trim_end_matches(" ed.");
            (text, edition)
        }
        _ => (text, ""),
    };
    let (mut author, mut title) = text.split_once(", ").unwrap_or(("", text));
    // Three authors have a comma of their own: `Niven, Zuckerman and Montgomery, An Introduction`.
    if let Some((others, rest)) = title.split_once(", ")
        && let [_, "and" | "&", _] = others.split(' ').collect::<Vec<_>>()[..]
    {
        (author, title) = (&text[..text.len() - rest.len() - 2], rest);
    }
    Book {
        author: author.into(),
        title: title.into(),
        edition: edition.into(),
        kind: "book".into(),
        role: "main".into(),
        plan: true,
        ..Book::default()
    }
}

/// Every book there is: the whole reading list, and the books of studied courses that it lacks.
pub fn load(record: &Record) -> Result<Vec<Book>> {
    let mut shelf = Vec::new();
    for (course, books) in books::load(record)? {
        let own = record.courses.iter().find(|row| row.id == course);
        let studied = own.and_then(|row| row.subject.as_deref());
        let first = shelf.len();
        for book in books.as_array().into_iter().flatten() {
            let mut book = read(&course, book);
            if let Some(studied) = studied.filter(|_| book.plan) {
                book.key = studied.into();
                let subject = record.subjects.iter().find(|row| row.id == studied);
                let cover = || subject.and_then(|row| row.cover.clone());
                book.cover = cover().or(book.cover);
            }
            shelf.push(book);
        }
        shelf[first..].sort_by_key(|book| (!book.plan, !book.chosen));
    }
    for subject in &record.subjects {
        if !subject.book.is_empty() && !shelf.iter().any(|book: &Book| book.key == subject.id) {
            let course = record.courses.iter();
            let mut course = course.filter(|row| row.subject.as_ref() == Some(&subject.id));
            shelf.push(Book {
                key: subject.id.clone(),
                course: course
                    .next()
                    .map_or_else(|| subject.id.clone(), |row| row.id.clone()),
                cover: subject.cover.clone(),
                ..named(&subject.book)
            });
        }
    }
    // Some chapters of a book have the cover of the whole.
    let whole = |book: &Book| {
        let (title, _) = book.title.split_once(", chapters ")?;
        let mut own = shelf.iter().filter(|other| other.author == book.author);
        own.find(|other| other.title == title)?.cover.clone()
    };
    let covers: Vec<_> = shelf
        .iter()
        .map(|book| book.cover.clone().or_else(|| whole(book)))
        .collect();
    for (book, cover) in shelf.iter_mut().zip(covers) {
        book.cover = cover;
    }
    Ok(shelf)
}

/// The cover the reading list knows for a book that is named as a course names it.
pub fn cover(record: &Record, text: &str) -> Result<Option<String>> {
    let list = books::load(record)?;
    let mut books = list.values().filter_map(Value::as_array).flatten();
    Ok(books.find_map(|book| {
        let book = read("", book);
        book.cover.clone().filter(|_| book.goes_by(text))
    }))
}

fn read(course: &str, book: &Value) -> Book {
    let word = |key: &str| book[key].as_str().unwrap_or_default().to_owned();
    let some = |key: &str| Some(word(key)).filter(|text| !text.is_empty());
    let uses = book["cited_by"].as_array().into_iter().flatten().map(|by| {
        let word = |key: &str| by[key].as_str().unwrap_or_default().to_owned();
        Use {
            university: word("university"),
            course: assigned(&word("course")),
            link: Some(word("url")).filter(|link| !link.is_empty()),
        }
    });
    Book {
        key: book["id"].to_string(),
        course: course.into(),
        author: word("author"),
        title: word("title"),
        edition: word("edition"),
        kind: word("kind"),
        level: word("level"),
        role: word("role"),
        why: word("why"),
        link: some("url").or_else(|| some("file")),
        cover: some("cover"),
        plan: book["plan"] == true,
        chosen: book["chosen"] == true,
        uses: uses.collect(),
    }
}

/// The course a department assigns a book for, and when. The reading list also says where that
/// was found and in which words, which is behind the link.
fn assigned(text: &str) -> String {
    const SHORT: usize = 80;
    if text.chars().count() <= SHORT {
        return text.into();
    }
    let mut said: Vec<String> = Vec::new();
    for part in split(text, ';') {
        let (pieces, mut own) = (split(part, ','), Vec::new());
        for piece in pieces {
            // What is particular to the source begins small, or quotes it.
            let (name, told) = piece.split_once(": ").unwrap_or((piece, ""));
            if !own.is_empty() && source(name) {
                break;
            }
            own.push(aside(if source(told) { name } else { piece }));
            if source(told) {
                break;
            }
        }
        let part = own.join(", ");
        let mut numbers = part.split(|c: char| !c.is_ascii_digit());
        let dated = numbers.any(|digits| digits.len() == 4 && digits.starts_with("20"));
        if said.is_empty() || dated && !said.contains(&part) {
            said.push(part);
        }
    }
    said.truncate(2);
    said.join("; ")
}

/// Whether these are words about a source, not the name of a course.
fn source(words: &str) -> bool {
    let small = |first: char| first.is_lowercase() || first == '"' || first == '\'';
    words.starts_with(small) && !words.starts_with("and ")
}

/// A text without the long asides in brackets. Of a list in brackets its beginning stays.
fn aside(text: &str) -> String {
    const SHORT: usize = 40;
    let mut kept = String::new();
    let mut rest = text;
    while let Some((before, inner)) = rest.split_once(" (") {
        let (inner, after) = inner.split_once(')').unwrap_or((inner, ""));
        let mut first = inner.split(';').next().unwrap_or_default();
        while first.chars().count() > SHORT {
            first = first.rsplit_once(", ").map_or("", |(first, _)| first);
        }
        kept += before;
        if !first.is_empty() && !first.contains("not stated") {
            kept += &format!(" ({first})");
        }
        rest = after;
    }
    (kept + rest).trim().into()
}

/// The pieces between a mark, where it does not stand in brackets.
fn split(text: &str, mark: char) -> Vec<&str> {
    let mut depth = 0_i32;
    let pieces = text.split(move |c| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        c == mark && depth == 0
    });
    pieces.map(str::trim).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_department_is_told_by_its_course_and_its_term() {
        let short = "Math 101 Sets, Groups, and Real Analysis, Spring 2024 (course textbook)";
        assert_eq!(assigned(short), short);
        let cases = [
            (
                "MATH 301, Introduction to Analysis, Fall 2007 (T. Lee), required text (\"most of \
                 chapters 1, 2; and 9\"); MATH 300, Topics, Spring 2010 (T. Lee), on reserve; the \
                 page is kept by the library",
                "MATH 301, Introduction to Analysis, Fall 2007 (T. Lee); MATH 300, Topics, Spring 2010 (T. Lee)",
            ),
            (
                "Math 202B Topology and Analysis II (first-year graduate; about half functional \
                 analysis), Spring 2025, course page: one of several texts",
                "Math 202B Topology and Analysis II (first-year graduate), Spring 2025",
            ),
            (
                "Math 101 Sets, Groups, and Real Analysis, PhD exam (term not stated): 'one can \
                 also consult' it, as the page says",
                "Math 101 Sets, Groups, and Real Analysis, PhD exam",
            ),
            (
                "18.116 Riemann Surfaces (main text, Spring 2008, the archived page of its own \
                 instructor, which is not complete)",
                "18.116 Riemann Surfaces (main text, Spring 2008)",
            ),
        ];
        for (long, told) in cases {
            assert_eq!(assigned(long), told);
        }
    }

    #[test]
    fn a_book_is_read_from_its_course() {
        let book = named("Axler, Linear Algebra Done Right (4th ed.)");
        assert_eq!(
            (&*book.author, &*book.title, &*book.edition()),
            ("Axler", "Linear Algebra Done Right", "4th edition")
        );
        let book = named("Niven, Zuckerman and Montgomery, Theory of Numbers (5th ed.)");
        assert_eq!(
            (&*book.author, &*book.title, book.family()),
            (
                "Niven, Zuckerman and Montgomery",
                "Theory of Numbers",
                "Niven"
            )
        );
        let book = named("Axler, Measure, Integration & Real Analysis");
        assert_eq!(book.title, "Measure, Integration & Real Analysis");
        let book = named("Author Two, Shapes");
        assert_eq!((&*book.title, book.edition()), ("Shapes", String::new()));
    }

    #[test]
    fn an_edition_reads_as_a_person_says_it() {
        let edition = |text: &str| {
            let edition = text.into();
            Book {
                edition,
                ..Book::default()
            }
            .edition()
        };
        assert_eq!(edition("3rd, 2019"), "3rd edition, 2019");
        assert_eq!(edition("Dover reprint, 1985"), "Dover reprint, 1985");
        assert_eq!(edition(""), "");
    }
}
