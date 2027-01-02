//! The page numbers that are printed in a book. Its PDF counts from the cover, and most say
//! themselves which of their pages has the first number.

use std::{
    ffi::{CStr, CString, c_void},
    path::{Path, PathBuf},
    ptr::null_mut,
};

use maths::{
    launch::has_pages,
    store::{Result, Store},
};

use crate::apple;

/// Something in a PDF, which lives as long as its document.
type Part = *mut c_void;

/// Looks into every book that nobody has looked into yet, and records how many pages it has
/// before its page 1. Says whether there was one.
pub fn look(home: &PathBuf) -> Result<bool> {
    let store = Store::open(home)?;
    let new = store.record.subjects.iter().filter_map(|row| {
        let file = row.file.as_ref().filter(|file| has_pages(file))?;
        let wanted = row.front.is_none() && Path::new(file).is_file();
        wanted.then(|| (file.clone(), front(file)))
    });
    let new: Vec<(String, i64)> = new.collect();
    if new.is_empty() {
        return Ok(false);
    }
    Store::change(home, |store| {
        for row in store.record.subjects.iter_mut() {
            let found = new.iter().find(|(file, _)| Some(file) == row.file.as_ref());
            row.front = row.front.or(found.map(|(_, front)| *front));
        }
        Ok(())
    })?;
    Ok(true)
}

/// How many pages come before the one with a 1 on it, and 0 when the file does not say.
fn front(file: &str) -> i64 {
    let Ok(path) = CString::new(file) else {
        return 0;
    };
    apple::load(apple::GRAPHICS);
    // SAFETY: each function is given what Apple documents, and what was made is let go once,
    // after the last look at its parts.
    unsafe {
        let source = apple::CGDataProviderCreateWithFilename(path.as_ptr());
        if source.is_null() {
            return 0;
        }
        let book = apple::CGPDFDocumentCreateWithProvider(source);
        apple::CGDataProviderRelease(source);
        if book.is_null() {
            return 0;
        }
        let mut runs = Vec::new();
        let catalog = apple::CGPDFDocumentGetCatalog(book);
        if let Some(labels) = dictionary(catalog, c"PageLabels") {
            read(labels, 8, &mut runs);
        }
        let pages = apple::CGPDFDocumentGetNumberOfPages(book);
        apple::CGPDFDocumentRelease(book);
        longest(runs, i64::try_from(pages).unwrap_or(0))
    }
}

/// From one page of the file on, counted from 0, its pages have these numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Run {
    from: i64,
    /// The number on its first page, if they are plain ones and not such as `iv` or `A-4`.
    first: Option<i64>,
}

/// The book itself is the longest run with plain numbers.
fn longest(mut runs: Vec<Run>, pages: i64) -> i64 {
    runs.sort_unstable();
    let ends = runs.iter().skip(1).map(|run| run.from).chain([pages]);
    let plain = runs.iter().zip(ends).filter_map(|(run, end)| {
        let front = run.from + 1 - run.first?;
        Some((end - run.from, front))
    });
    plain.max_by_key(|(long, _)| *long).map_or(0, |run| run.1)
}

/// Reads the runs in a tree of them, which a broken file could make endless.
///
/// # Safety
/// `tree` must be a dictionary of a document that is still there.
unsafe fn read(tree: Part, deep: usize, runs: &mut Vec<Run>) {
    // SAFETY: the parts are of the same document, and a place in a list is smaller than its count.
    unsafe {
        if let Some(list) = array(tree, c"Nums") {
            for at in (1..apple::CGPDFArrayGetCount(list)).step_by(2) {
                let (mut from, mut label) = (0, null_mut());
                if apple::CGPDFArrayGetInteger(list, at - 1, &mut from)
                    && apple::CGPDFArrayGetDictionary(list, at, &mut label)
                {
                    let from = from as i64;
                    let first = first(label);
                    runs.push(Run { from, first });
                }
            }
        }
        if let Some(list) = array(tree, c"Kids").filter(|_| deep > 0) {
            for at in 0..apple::CGPDFArrayGetCount(list) {
                let mut kid = null_mut();
                if apple::CGPDFArrayGetDictionary(list, at, &mut kid) {
                    read(kid, deep - 1, runs);
                }
            }
        }
    }
}

/// The number a run begins with.
///
/// # Safety
/// As for `read`.
unsafe fn first(label: Part) -> Option<i64> {
    // SAFETY: a name in a PDF is text with an end, and lives as long as its document.
    unsafe {
        let (mut style, mut before, mut first) = (null_mut(), null_mut(), 1);
        let plain = apple::CGPDFDictionaryGetName(label, c"S".as_ptr(), &mut style)
            && CStr::from_ptr(style) == c"D"
            // Some say that nothing stands before it.
            && !(apple::CGPDFDictionaryGetString(label, c"P".as_ptr(), &mut before)
                && apple::CGPDFStringGetLength(before) > 0);
        apple::CGPDFDictionaryGetInteger(label, c"St".as_ptr(), &mut first);
        plain.then_some(first as i64)
    }
}

/// # Safety
/// As for `read`.
unsafe fn dictionary(of: Part, key: &CStr) -> Option<Part> {
    let mut found = null_mut();
    // SAFETY: as the caller promises.
    unsafe { apple::CGPDFDictionaryGetDictionary(of, key.as_ptr(), &mut found) }.then_some(found)
}

/// # Safety
/// As for `read`.
unsafe fn array(of: Part, key: &CStr) -> Option<Part> {
    let mut found = null_mut();
    // SAFETY: as the caller promises.
    unsafe { apple::CGPDFDictionaryGetArray(of, key.as_ptr(), &mut found) }.then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_run_with_plain_numbers_is_the_book() {
        let run = |from, first| Run { from, first };
        // Cover and contents in Roman numbers, then the book, then an index with its own.
        let book = vec![run(0, None), run(14, Some(1)), run(390, Some(1))];
        assert_eq!(longest(book, 404), 14);
        // A few chapters of a book begin in its middle.
        assert_eq!(longest(vec![run(0, Some(57))], 40), -56);
        assert_eq!(longest(vec![run(0, None)], 40), 0);
        assert_eq!(longest(Vec::new(), 40), 0);
    }
}
