//! What the pages are made from: the record, today, and how each thing in them is called.

use std::cell::OnceCell;

/// A chapter's subject and name if the check is on one, and the rows that tell of it.
type Check<'a> = (Option<(usize, &'a str)>, Vec<&'a Exam>);

use super::{Act, Kind, Mark, Page, Picture, run, sheet::Piece};
use crate::{
    day::{Day, duration},
    pictures,
    plan::{Place, Step, Subject},
    record::{self, Exam, Record, Session, Video},
    shelf::{self, Book},
    today::{Lead, Today},
};

pub struct Plan<'a> {
    pub record: &'a Record,
    pub today: &'a Today,
    /// The reading list, unpacked for the pages that want it.
    books: OnceCell<Vec<Book>>,
}

/// A course, studied or not.
#[derive(Clone, Copy)]
pub struct Course<'a> {
    pub name: &'a str,
    /// Its place among the subjects that are studied.
    pub subject: Option<usize>,
    pub row: Option<&'a record::Course>,
}

/// How a check stands.
pub struct State {
    pub words: String,
    pub open: bool,
    pub passed: bool,
    /// So many sections are still to be done before it has a day.
    pub left: usize,
}

impl<'a> Plan<'a> {
    pub fn new(record: &'a Record, today: &'a Today) -> Self {
        Self {
            record,
            today,
            books: OnceCell::new(),
        }
    }

    pub fn subjects(&self) -> &'a [Subject] {
        &self.today.subjects
    }

    pub fn has(&self, page: &Page) -> bool {
        let section =
            |id: &str, label: &str| crate::plan::place(self.subjects(), id, label).is_some();
        match page {
            Page::Today | Page::Day(_) | Page::Courses | Page::Books | Page::Videos => true,
            Page::Course(id) => self.course(id).is_some(),
            Page::Chapter(id, name) => self.chapter(id, name).is_some(),
            Page::Section(id, label) => section(id, label),
            Page::Exercise(id, label, exercise) => {
                let place = crate::plan::place(self.subjects(), id, label);
                place.is_some_and(|(at, index)| {
                    let own = self.subjects()[at].sections[index].id;
                    let mut all = self.record.exercises.iter();
                    all.any(|row| row.section == own && row.label == *exercise)
                })
            }
            Page::Book(key) => self.book(key).is_some(),
            Page::Video(id) => self.record.videos.iter().any(|video| video.id == *id),
            Page::Check(key) => self.check(key).is_some(),
        }
    }

    // ---- Courses -------------------------------------------------------------

    /// A course by its page's name.
    pub fn course(&self, id: &str) -> Option<Course<'a>> {
        let subject = self.subjects().iter().position(|row| row.id == id);
        let rows = &self.record.courses;
        let row = match subject {
            Some(_) => rows.iter().find(|row| row.subject.as_deref() == Some(id)),
            None => rows.iter().find(|row| row.id == id),
        };
        let name = match (subject, row) {
            (Some(at), _) => &self.subjects()[at].name,
            (None, row) => &row?.title,
        };
        Some(Course { name, subject, row })
    }

    /// The page of a course of the whole path.
    pub fn page_of(&self, course: &str) -> Page {
        let row = self.record.courses.iter().find(|row| row.id == course);
        let studied = row
            .and_then(|row| row.subject.as_deref())
            .filter(|id| self.subjects().iter().any(|row| row.id == **id));
        Page::Course(studied.unwrap_or(course).into())
    }

    /// The name of a course as a link to it.
    pub fn name(&self, subject: usize) -> Piece {
        let subject = &self.subjects()[subject];
        Piece::Name {
            text: subject.name.clone(),
            name: subject.name.clone(),
            act: Act::Go(Page::Course(subject.id.clone())),
        }
    }

    /// The studied courses, the one that comes first at the front.
    pub fn in_turn(&self) -> Vec<usize> {
        let today = self.today;
        let leads: Vec<usize> = today
            .next
            .iter()
            .chain(&today.then)
            .map(|lead| lead.subject)
            .collect();
        let mut all: Vec<usize> = (0..self.subjects().len()).collect();
        all.sort_by_key(|at| {
            leads
                .iter()
                .position(|lead| lead == at)
                .unwrap_or(usize::MAX)
        });
        all
    }

    /// The session that is under way, in many words and in few.
    pub fn under_way(&self) -> Option<Vec<String>> {
        let (clock, lead) = (self.today.clock.as_ref()?, self.today.next.as_ref()?);
        let time = duration(clock.minutes(self.today.now));
        let course = &self.subjects()[lead.subject].name;
        let few = if lead.label.is_empty() {
            course
        } else {
            &lead.label
        };
        Some(
            [&lead.line(), few]
                .map(|name| format!("{name}, {time}"))
                .into(),
        )
    }

    // ---- Chapters and sections -----------------------------------------------

    /// A chapter's subject and its sections' places there.
    pub fn chapter(&self, id: &str, name: &str) -> Option<(usize, Vec<usize>)> {
        let at = self.subjects().iter().position(|row| row.id == id)?;
        let sections = self.subjects()[at].sections.iter().enumerate();
        let own = sections.filter(|(_, section)| !name.is_empty() && section.chapter == name);
        let own: Vec<usize> = own.map(|(index, _)| index).collect();
        (!own.is_empty()).then_some((at, own))
    }

    /// The chapters of a subject in the order of its book, each with its sections' places.
    pub fn chapters(&self, subject: usize) -> Vec<(&'a str, Vec<usize>)> {
        let mut chapters: Vec<(&str, Vec<usize>)> = Vec::new();
        for (index, section) in self.subjects()[subject].sections.iter().enumerate() {
            let own = chapters
                .iter_mut()
                .find(|(name, _)| *name == section.chapter);
            match own {
                Some((_, sections)) => sections.push(index),
                None => chapters.push((&section.chapter, vec![index])),
            }
        }
        chapters
    }

    pub fn chapter_name(&self, subject: usize, chapter: &str) -> Piece {
        let id = self.subjects()[subject].id.clone();
        Piece::Name {
            text: chapter.into(),
            name: format!("{chapter}, chapter"),
            act: Act::Go(Page::Chapter(id, chapter.into())),
        }
    }

    /// The first page of these sections, and the last if it is known.
    pub fn span(&self, subject: usize, sections: &[usize]) -> String {
        let subject = &self.subjects()[subject];
        let first = sections
            .iter()
            .find_map(|index| subject.sections[*index].page);
        let last = sections.last().and_then(|index| subject.last_page(*index));
        match (first, last) {
            (Some(first), Some(last)) => format!("{first} to {last}"),
            (Some(first), None) => first.to_string(),
            (None, _) => String::new(),
        }
    }

    pub fn section_page(&self, (subject, section): Place) -> Page {
        let subject = &self.subjects()[subject];
        Page::Section(subject.id.clone(), subject.sections[section].label.clone())
    }

    /// `1A Rⁿ and Cⁿ, Linear Algebra`: two books may each have a `1.1 Introduction`.
    pub fn called(&self, (subject, section): Place) -> String {
        let subject = &self.subjects()[subject];
        let section = &subject.sections[section];
        format!("{} {}, {}", section.label, section.title, subject.name)
    }

    pub fn section_name(&self, place: Place) -> Piece {
        let section = &self.subjects()[place.0].sections[place.1];
        Piece::Name {
            text: format!("{} {}", section.label, section.title),
            name: self.called(place),
            act: Act::Go(self.section_page(place)),
        }
    }

    /// The section a session was for.
    pub fn place_of(&self, id: i64) -> Option<Place> {
        let mut subjects = self.subjects().iter().enumerate();
        subjects.find_map(|(at, subject)| {
            let mut sections = subject.sections.iter();
            Some((at, sections.position(|section| section.id == id)?))
        })
    }

    /// Whether a check comes before a course's next section.
    fn at_check(&self, subject: usize) -> bool {
        let step = self.subjects()[subject].step(self.today.date, 0);
        matches!(step, Step::Check(_))
    }

    pub fn mark(&self, (subject, section): Place) -> Mark {
        let own = &self.subjects()[subject];
        let now = self.today.next.as_ref();
        let now = now.and_then(|lead| self.today.place_of(lead));
        if own.sections[section].done {
            Mark::Done
        } else if now == Some((subject, section)) {
            Mark::Now
        } else if own.now() == Some(section) && own.status == "active" && !self.at_check(subject) {
            Mark::Next
        } else {
            Mark::Open
        }
    }

    /// How far a subject is, chapter by chapter.
    pub fn strip(&self, subject: usize) -> Vec<Vec<Mark>> {
        let marks = |(_, sections): (&str, Vec<usize>)| {
            let sections = sections.into_iter();
            sections.map(|index| self.mark((subject, index))).collect()
        };
        self.chapters(subject).into_iter().map(marks).collect()
    }

    // ---- Books ---------------------------------------------------------------

    pub fn books(&self) -> &[Book] {
        // A list that cannot be read is told where it is asked for by itself.
        self.books
            .get_or_init(|| shelf::load(self.record).unwrap_or_default())
    }

    pub fn book(&self, key: &str) -> Option<&Book> {
        self.books().iter().find(|book| book.key == key)
    }

    /// The series of lectures on a course's list.
    pub fn lectures(&self, course: &str) -> Vec<&Book> {
        let books = self.books().iter();
        let own = books.filter(|book| book.course == course && book.lectures());
        own.collect()
    }

    /// The course whose list a book is on.
    pub fn course_of(&self, book: &Book) -> Option<Piece> {
        let mut courses = self.record.courses.iter();
        let row = courses.find(|row| row.id == book.course);
        let course = row.map(|row| (row.title.clone(), self.page_of(&row.id)));
        let studied = || {
            let mut subjects = self.subjects().iter();
            let own = subjects.find(|row| row.id == book.course)?;
            Some((own.name.clone(), Page::Course(own.id.clone())))
        };
        let (text, page) = course.or_else(studied)?;
        Some(Piece::Name {
            name: text.clone(),
            text,
            act: Act::Go(page),
        })
    }

    /// The book of a studied course, without unpacking the whole list.
    pub fn own_book(&self, subject: usize) -> Option<Book> {
        let subject = &self.subjects()[subject];
        (!subject.book.is_empty()).then(|| Book {
            key: subject.id.clone(),
            cover: subject.cover.clone(),
            ..shelf::named(&subject.book)
        })
    }

    pub fn book_name(&self, subject: usize) -> Option<Piece> {
        let name = &self.subjects()[subject].name;
        self.own_book(subject).map(|book| book_name(&book, name))
    }

    /// The name of the pages of a section, and the way to them in its book.
    pub fn reading(&self, place: Place) -> Option<(String, Act)> {
        let subject = &self.subjects()[place.0];
        let section = &subject.sections[place.1];
        subject.file.as_ref()?;
        let pages = match (section.page?, subject.last_page(place.1)) {
            (first, Some(last)) => format!("Pages {first} to {last}"),
            (first, None) => format!("From page {first}"),
        };
        let act = run(&["open", &subject.id, "book", &section.label]);
        Some((format!("{pages}: {}", self.called(place)), act))
    }

    /// `Pages 16 to 25 of` and the book, where it is known. The pages open it there.
    pub fn pages(&self, place: Place) -> Vec<Piece> {
        let subject = &self.subjects()[place.0];
        let Some(book) = self.book_name(place.0) else {
            return Vec::new();
        };
        let pages = match (subject.sections[place.1].page, subject.last_page(place.1)) {
            // The numbers stay in one line.
            (Some(first), Some(last)) => format!("Pages\u{a0}{first}\u{a0}to\u{a0}{last}"),
            (Some(first), None) => format!("From page\u{a0}{first}"),
            (None, _) => return vec![Piece::Words("In".into()), book],
        };
        match self.reading(place) {
            Some((name, act)) => vec![
                Piece::Name {
                    text: pages,
                    name,
                    act,
                },
                Piece::Words("of".into()),
                book,
            ],
            None => vec![Piece::Words(format!("{pages} of")), book],
        }
    }

    // ---- Videos --------------------------------------------------------------

    /// What to watch before a section: its own, or the next one of its course.
    pub fn video_for(&self, place: Place) -> Option<&'a Video> {
        let subject = &self.subjects()[place.0];
        crate::plan::video(self.record, &subject.id, subject.sections[place.1].id)
    }

    /// Whether a video was watched, or is the one for where its course stands.
    pub fn video_mark(&self, video: &Video) -> Mark {
        if video.status == "done" {
            return Mark::Done;
        }
        let own = self
            .subjects()
            .iter()
            .position(|row| row.id == video.subject);
        let now = own.and_then(|at| Some((at, self.subjects()[at].now()?)));
        now.filter(|place| {
            self.video_for(*place)
                .is_some_and(|next| next.id == video.id)
        })
        .map_or(Mark::Open, |place| self.mark(place))
    }

    pub fn videos_of(&self, subject: &str) -> Vec<&'a Video> {
        let videos = self.record.videos.iter();
        videos.filter(|video| video.subject == subject).collect()
    }

    // ---- Checks --------------------------------------------------------------

    /// A check by its page's key: the chapter it is on, and the rows that tell of it.
    pub fn check(&self, key: &str) -> Option<Check<'a>> {
        if let Some((id, chapter)) = key.split_once('/') {
            let (at, sections) = self.chapter(id, chapter)?;
            let subject = &self.subjects()[at];
            let chapter = subject.sections[sections[0]].chapter.as_str();
            let own = |exam: &&Exam| {
                exam.kind == "chapter"
                    && exam.subject.as_deref() == Some(id)
                    && exam.chapter.as_deref() == Some(chapter)
            };
            let rows = self.record.exams.iter().filter(own).collect();
            return Some((Some((at, chapter)), rows));
        }
        let mut exams = self.record.exams.iter();
        let row = exams.find(|exam| exam.id.to_string() == key)?;
        let rows = self.record.exams.iter();
        Some((None, rows.filter(|exam| exam.same(row)).collect()))
    }

    /// The page of a check that is in the record.
    pub fn check_page(&self, exam: &Exam) -> Page {
        let chapter = exam.subject.as_deref().zip(exam.chapter.as_deref());
        let chapter = chapter.filter(|(id, name)| {
            exam.kind == "chapter" && !name.contains('/') && self.chapter(id, name).is_some()
        });
        Page::Check(
            chapter.map_or_else(|| exam.id.to_string(), |(id, name)| format!("{id}/{name}")),
        )
    }

    /// The check a session was for.
    pub fn exam_of(&self, session: &Session) -> Option<&'a Exam> {
        let mut exams = self.record.exams.iter();
        exams.find(|exam| Some(exam.id) == session.exam)
    }

    /// The chapter a check is on, as a way to that check.
    pub fn check_name(&self, subject: usize, chapter: &str) -> Piece {
        let subject = &self.subjects()[subject];
        Piece::Name {
            text: chapter.into(),
            name: format!("Check: {chapter}, {}", subject.name),
            act: Act::Go(Page::Check(format!("{}/{chapter}", subject.id))),
        }
    }

    /// How the check on a chapter stands.
    pub fn state(&self, subject: usize, chapter: &str) -> State {
        let own = &self.subjects()[subject];
        let exams = own.exams.iter();
        let last = exams
            .filter(|exam| exam.kind == "chapter" && exam.chapter.as_deref() == Some(chapter))
            .rfind(|exam| exam.status != "upcoming");
        let passed = last.filter(|exam| exam.status == "passed");
        let today = self.today.date;
        // The sections before the chapter come first, so they count too.
        let mut sections = own.sections.iter();
        let until = sections.rposition(|row| row.chapter == chapter && !row.done);
        let ahead = own.sections.iter().take(until.map_or(0, |last| last + 1));
        let left = ahead.filter(|row| !row.done).count();
        let (words, open) = match (passed, own.check_opens(chapter)) {
            (Some(exam), _) => (
                exam.score
                    .as_ref()
                    .map_or_else(|| "Passed".into(), |score| format!("Passed, {score}")),
                false,
            ),
            (None, Some(day)) if day <= today => ("Open now".into(), true),
            (None, Some(day)) => (format!("Opens {}", small(&day.near(today))), false),
            (None, None) => {
                let s = if left == 1 { "" } else { "s" };
                (format!("After {left} more section{s}"), false)
            }
        };
        State {
            words,
            open,
            passed: passed.is_some(),
            left,
        }
    }

    /// The day a finished course was finished, and the assessment that did it.
    pub fn finished(&self, subject: usize) -> Option<(Day, &Exam)> {
        let own = &self.subjects()[subject];
        let mut exams = own.exams.iter().filter(|_| own.status == "done");
        let exam = exams.rfind(|exam| exam.kind == "final" && exam.status == "passed")?;
        Some((exam.taken_on?, exam))
    }

    /// How long the clock has run, when that is longer than anyone sits: it was forgotten.
    pub fn forgotten(&self) -> Option<i64> {
        let clock = self.today.clock.as_ref()?;
        Some(clock.minutes(self.today.now)).filter(|minutes| *minutes > crate::plan::LONGEST)
    }

    /// The minutes of the sittings a section has had.
    pub fn spent(&self, place: Place) -> i64 {
        let id = self.subjects()[place.0].sections[place.1].id;
        let own = self.record.sessions.iter();
        let own = own.filter(|session| session.section == Some(id));
        own.map(|session| session.minutes).sum()
    }

    // ---- Days ----------------------------------------------------------------

    pub fn sessions(&self, day: Day) -> impl Iterator<Item = &'a Session> + use<'a> {
        let sessions = self.record.sessions.iter();
        sessions.filter(move |session| session.day == day)
    }

    /// The name of a turn: its section's, or its check's.
    pub fn lead_name(&self, lead: &Lead) -> Piece {
        if let Some(place) = self.today.place_of(lead) {
            return self.section_name(place);
        }
        let subject = &self.subjects()[lead.subject];
        let act = match &lead.step {
            Step::Check(chapter) => Act::Go(Page::Check(format!("{}/{chapter}", subject.id))),
            _ => Act::Go(Page::Course(subject.id.clone())),
        };
        Piece::Name {
            text: lead.line(),
            name: format!("{}, {}", lead.line(), subject.name),
            act,
        }
    }

    /// A control that opens a studied course's tutor.
    pub fn tutor(&self, subject: usize) -> Option<(String, Act)> {
        self.today.thread(subject)?;
        let subject = &self.subjects()[subject];
        let name = format!("Open the {} tutor", subject.name);
        Some((name, run(&["open", &subject.id, "tutor"])))
    }
}

/// The name of a book beside that of its course. Where both are the same, the author tells them
/// apart: `Spivak's Calculus`.
pub fn book_name(book: &Book, course: &str) -> Piece {
    let title = book.short();
    Piece::Name {
        text: if title == course && !book.author.is_empty() {
            format!("{}'s {title}", book.family())
        } else {
            title.into()
        },
        name: called(book),
        act: Act::Go(Page::Book(book.key.clone())),
    }
}

/// `Linear Algebra Done Right by Axler`.
pub fn called(book: &Book) -> String {
    if book.author.is_empty() {
        format!("{}, book", book.title)
    } else {
        format!("{} by {}", book.title, book.author)
    }
}

pub fn cover(book: &Book) -> Picture {
    Picture {
        link: book.cover.clone(),
        title: book.short().into(),
        author: book.family().into(),
        kind: if book.lectures() {
            Kind::Video
        } else {
            Kind::Cover
        },
    }
}

pub fn still(video: &Video) -> Picture {
    Picture {
        link: pictures::of_video(video),
        title: title(video).into(),
        author: String::new(),
        kind: Kind::Video,
    }
}

/// A video's title without its maker's name, which stands in front of it.
pub fn title(video: &Video) -> &str {
    let title = &video.title;
    title.split_once(": ").map_or(title, |(_, title)| title)
}

pub fn maker(video: &Video) -> Option<&str> {
    video.title.split_once(": ").map(|(maker, _)| maker)
}

/// `1 h 15 min`, or that it was watched.
pub fn length(video: &Video) -> String {
    match (video.status.as_str(), video.minutes) {
        ("done", _) => "Watched".into(),
        (_, Some(minutes)) => duration(minutes),
        _ => String::new(),
    }
}

/// A day's name inside a sentence.
pub fn small(day: &str) -> String {
    match day {
        "Today" | "Tomorrow" | "Yesterday" => day.to_lowercase(),
        _ => day.into(),
    }
}

/// `1 section`, `3 sections`.
pub fn plural(count: usize, word: &str) -> String {
    let s = if count == 1 { "" } else { "s" };
    format!("{count} {word}{s}")
}
