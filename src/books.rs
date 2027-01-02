//! The reading list: every course's books, and the departments that assign them. It is most of
//! the data and is rarely looked at, so it is kept squeezed, in one piece, and with it whatever
//! the old app kept that means nothing here.

use std::ffi::{c_int, c_void};

use serde_json::{Map, Value, json};

use crate::{
    args,
    record::Record,
    store::{Error, Result, refuse},
};

/// Course by course, each a list of books in their order.
pub type List = Map<String, Value>;

/// The words these fields may hold.
const WORDS: [(&str, &[&str]); 3] = [
    ("kind", &["book", "video", "notes", "other"]),
    ("level", &["gentle", "standard", "demanding"]),
    ("role", &["main", "alternative", "problems", "reference"]),
];

/// The slowest to squeeze and the smallest: `COMPRESSION_LZMA`.
const LZMA: c_int = 0x306;

/// Far more than any reading list; a larger size on disk can only be damage.
const MOST: usize = 1 << 26;

#[link(name = "compression")]
unsafe extern "C" {
    fn compression_encode_buffer(
        to: *mut u8,
        room: usize,
        from: *const u8,
        size: usize,
        scratch: *mut c_void,
        algorithm: c_int,
    ) -> usize;
    fn compression_decode_buffer(
        to: *mut u8,
        room: usize,
        from: *const u8,
        size: usize,
        scratch: *mut c_void,
        algorithm: c_int,
    ) -> usize;
}

/// Everything in the squeezed part, by name.
pub fn rest(record: &Record) -> Result<Map<String, Value>> {
    let Some((size, squeezed)) = record.rest.split_first_chunk() else {
        return Ok(Map::new());
    };
    let size = usize::try_from(u64::from_le_bytes(*size)).unwrap_or(usize::MAX);
    if size > MOST {
        return Err(Error::Damaged("the reading list has no true size".into()));
    }
    let mut text = vec![0; size];
    // SAFETY: both buffers are as long as the call is told, and it writes only to the first.
    let written = unsafe {
        compression_decode_buffer(
            text.as_mut_ptr(),
            size,
            squeezed.as_ptr(),
            squeezed.len(),
            std::ptr::null_mut(),
            LZMA,
        )
    };
    text.truncate(written);
    serde_json::from_slice(&text)
        .map_err(|error| Error::Damaged(format!("the reading list: {error}")))
}

pub fn keep(record: &mut Record, rest: &Map<String, Value>) -> Result<()> {
    let text = serde_json::to_vec(rest).expect("plain values can be written");
    // Short texts can come out a little longer than they went in.
    let mut squeezed = vec![0; text.len() + 1024];
    // SAFETY: both buffers are as long as the call is told, and it writes only to the first.
    let written = unsafe {
        compression_encode_buffer(
            squeezed.as_mut_ptr(),
            squeezed.len(),
            text.as_ptr(),
            text.len(),
            std::ptr::null_mut(),
            LZMA,
        )
    };
    if written == 0 {
        return refuse("macOS could not store the reading list.");
    }
    let size = text.len() as u64;
    record.rest = [&size.to_le_bytes(), &squeezed[..written]].concat();
    Ok(())
}

pub fn load(record: &Record) -> Result<List> {
    Ok(match rest(record)?.remove("books") {
        Some(Value::Object(list)) => list,
        _ => List::new(),
    })
}

fn save(record: &mut Record, list: List) -> Result<()> {
    let mut rest = rest(record)?;
    rest.insert("books".into(), list.into());
    keep(record, &rest)
}

fn books(list: &mut List, course: &str) -> Vec<Value> {
    match list.remove(course) {
        Some(Value::Array(books)) => books,
        _ => Vec::new(),
    }
}

/// One course's books: the plan's own first, then the chosen ones.
pub fn of(record: &Record, course: &str) -> Result<Vec<Value>> {
    let mut books = books(&mut load(record)?, course);
    books.sort_by_key(|book| (book["plan"] != true, book["chosen"] != true));
    Ok(books)
}

/// Where a book is: its course and its place there.
fn find(list: &List, id: &str) -> Result<(String, usize)> {
    let number = args::number(id)?;
    for (course, books) in list {
        let mut books = books.as_array().into_iter().flatten();
        if let Some(at) = books.position(|book| book["id"] == number) {
            return Ok((course.clone(), at));
        }
    }
    refuse(format!("There is no book {id}."))
}

pub fn set(record: &mut Record, id: &str, fields: Vec<(&str, String)>) -> Result<()> {
    let mut list = load(record)?;
    let (course, at) = find(&list, id)?;
    let mut from = books(&mut list, &course);
    let book = from.remove(at);
    list.insert(course.clone(), from.into());
    put(record, list, course, at, book, fields)
}

/// Adds a book and gives its number.
pub fn add(record: &mut Record, fields: Vec<(&str, String)>) -> Result<i64> {
    let list = load(record)?;
    let ids = list
        .values()
        .flat_map(|books| books.as_array().into_iter().flatten())
        .filter_map(|book| book["id"].as_i64());
    let id = ids.max().unwrap_or(0) + 1;
    let book = json!({
        "id": id, "kind": "book", "author": "", "title": "", "edition": "", "level": null, "role": "alternative",
        "why": "", "url": null, "file": null, "cover": null, "chosen": false, "plan": false, "cited_by": [],
    });
    put(record, list, String::new(), usize::MAX, book, fields)?;
    Ok(id)
}

/// Changes a book's fields and puts it in its course, at `at` unless a field says otherwise.
fn put(
    record: &mut Record,
    mut list: List,
    mut course: String,
    mut at: usize,
    mut book: Value,
    fields: Vec<(&str, String)>,
) -> Result<()> {
    for (field, value) in fields {
        let value = match (field, value.as_str()) {
            ("course", id) => {
                course = id.into();
                at = usize::MAX;
                continue;
            }
            ("position", place) => {
                at = usize::try_from(args::number(place)? - 1).unwrap_or(0);
                continue;
            }
            ("chosen" | "plan", on @ ("0" | "1")) => (on == "1").into(),
            ("level" | "url" | "file" | "cover", "") => Value::Null,
            ("chosen" | "plan", _) | ("kind" | "title" | "role", "") => {
                return refuse(format!("That is not a book's {field}."));
            }
            (_, text) => {
                let known = WORDS.iter().find(|(name, _)| *name == field);
                if let Some((_, words)) = known.filter(|(_, words)| !words.contains(&text)) {
                    return refuse(format!(
                        "A book's {field} is one of {}, not {text}.",
                        words.join(", ")
                    ));
                }
                text.into()
            }
        };
        book[field] = value;
    }
    if !record.courses.iter().any(|known| known.id == course) {
        return refuse(format!(
            "Say which course with course=<id>; there is no \"{course}\"."
        ));
    }
    if book["title"] == "" {
        return refuse("A book needs a title.");
    }
    let mut to = books(&mut list, &course);
    // A course's plan follows one book.
    if book["plan"] == true {
        to.iter_mut().for_each(|other| other["plan"] = false.into());
    }
    to.insert(at.min(to.len()), book);
    list.insert(course, to.into());
    save(record, list)
}

pub fn remove(record: &mut Record, id: &str) -> Result<()> {
    let mut list = load(record)?;
    let (course, at) = find(&list, id)?;
    let mut from = books(&mut list, &course);
    from.remove(at);
    list.insert(course, from.into());
    save(record, list)
}

/// Keeps the list in step with a course that got another id, or was removed.
pub fn moved(record: &mut Record, course: &str, to: Option<&str>) -> Result<()> {
    let mut list = load(record)?;
    if let Some(books) = list.remove(course) {
        if let Some(to) = to {
            list.insert(to.into(), books);
        }
        save(record, list)?;
    }
    Ok(())
}
