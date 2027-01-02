//! What is shown while there is no data, or none that can be read.

use std::path::PathBuf;

use super::{Font, Ink, run, sheet::Sheet};

pub fn missing(sheet: &mut Sheet, old: Option<&PathBuf>, notice: Option<&str>) {
    sheet.y += 14.0;
    sheet.title("Maths", "Maths", 50, None);
    sheet.y += 8.0;
    sheet.notice(notice);
    match old {
        Some(old) => {
            sheet.paragraph(
                "Copy your plan and record from the old app. It is only read, so the old app goes on working.",
                Font::Body,
                Ink::Ink,
            );
            sheet.y += 20.0;
            let copy = run(&["import", &old.to_string_lossy()]);
            sheet.button(sheet.x, "Copy my data", true, copy);
            sheet.y += 38.0;
        }
        None => sheet.paragraph(
            "No study data yet. Bring it in with `maths import <old maths.db>`.",
            Font::Body,
            Ink::Ink,
        ),
    }
}

pub fn damaged(sheet: &mut Sheet, why: &str, copies: &[String], notice: Option<&str>) {
    let title = "Your data cannot be read";
    sheet.title(title, title, 36, None);
    sheet.y += 6.0;
    sheet.notice(notice);
    // The command it names is for the terminal; here the copies are buttons.
    let why = why.split(" `maths restore`").next().unwrap_or(why);
    sheet.paragraph(why, Font::Body, Ink::Soft);
    sheet.y += 20.0;
    for (index, copy) in copies.iter().take(3).enumerate() {
        let text = format!("Put back the copy from {copy}");
        sheet.button(sheet.x, &text, index == 0, run(&["restore", copy]));
        sheet.y += 46.0;
    }
}
