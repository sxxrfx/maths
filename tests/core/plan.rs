//! What the commands do to the plan. Each scenario in `scenarios.txt` starts from the invented
//! plan on Friday 25 December 2026.

use serde_json::Value;

use super::{Trial, words};
use crate::{
    colours::{colours, heat},
    day::Day,
    page::Ground,
    store::Store,
};

/// Runs a scenario and says what went wrong in it. Its lines:
///
/// ```text
/// log num 50                          works
/// log num 50 :: took a turn           works, and says so
/// ! log num 50 :: --again             is refused, says so, and changes nothing
/// today /next/title = Halves, ½       the answer has this there
/// next geo num num geo                the courses that come next
/// days 3                              three days later
/// keep before                         remembers the whole record
/// same before                         and it is as it was then
/// ```
fn play(lines: &[&str]) -> Result<(), String> {
    let trial = Trial::new();
    let mut kept = Vec::new();
    for line in lines {
        let wrong = |why: String| Err(format!("{line}\n    {why}"));
        let (line, part) = line.split_once(" :: ").unwrap_or((line, ""));
        let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
        match verb {
            "days" => trial.later(rest.parse().unwrap()),
            "keep" => kept.push((rest, trial.record())),
            "same" => {
                let then = kept.iter().find(|(name, _)| *name == rest);
                let (then, now) = (&then.expect("something kept").1, trial.record());
                if *then != now {
                    return wrong(format!("was {then:?}\n    is  {now:?}"));
                }
            }
            "next" => {
                let today = trial.ok("today");
                let then = today["then"].as_array().unwrap().iter();
                let next: Vec<_> = [&today["next"]].into_iter().chain(then).collect();
                let next: Vec<_> = next
                    .iter()
                    .filter_map(|lead| lead["subject"].as_str())
                    .collect();
                if next.join(" ") != rest {
                    return wrong(format!("next is {}", next.join(" ")));
                }
            }
            "!" => {
                let said = trial.no(rest);
                if !said.contains(part) {
                    return wrong(format!("said {said}"));
                }
            }
            _ => {
                let asked = line.split_once(" = ").and_then(|(asked, right)| {
                    let (command, place) = asked.rsplit_once(" /")?;
                    Some((command, format!("/{place}"), right))
                });
                let command = asked.as_ref().map_or(line, |(command, ..)| command);
                let answer = match trial.run(&words(command)) {
                    Ok(answer) => answer,
                    Err(error) => return wrong(format!("was refused: {error}")),
                };
                if !answer["message"]
                    .as_str()
                    .unwrap_or_default()
                    .contains(part)
                {
                    return wrong(format!("said {answer}"));
                }
                if let Some((_, place, right)) = asked {
                    let is = answer.pointer(&place).unwrap_or(&Value::Null);
                    let text = is.to_string();
                    if is.as_str() != Some(right) && text != right {
                        return wrong(format!("is {text}"));
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn every_scenario_goes_as_it_says() {
    let mut scenarios: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in include_str!("../scenarios.txt").lines() {
        let line = line.trim();
        match line.strip_prefix("== ") {
            Some(title) => scenarios.push((title, Vec::new())),
            None if line.is_empty() || line.starts_with('#') => {}
            None => scenarios.last_mut().expect("a title first").1.push(line),
        }
    }
    assert!(scenarios.len() > 30);
    let mut wrong = String::new();
    for (title, lines) in &scenarios {
        // A refusal that changed something, or a command that broke down, ends only its own.
        let end = std::panic::catch_unwind(|| play(lines));
        match end {
            Ok(Ok(())) => {}
            Ok(Err(why)) => wrong += &format!("\n{title}\n  {why}\n"),
            Err(_) => wrong += &format!("\n{title}\n  panicked, see above\n"),
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// The learner stops the clock just after midnight, and the tutor writes the same sitting down.
#[test]
fn a_sitting_over_midnight_is_recorded_once() {
    let trial = Trial::new();
    let hour = (0..24).find(|hour| {
        trial.hour.set(*hour);
        let store = Store::open(&trial).unwrap();
        store.day(store.now - 60 * 60) != store.today
    });
    let hour = hour.expect("a day begins somewhere");
    trial.ok("start geo --minutes 120 --quiet\nstop geo");
    let recorded = || trial.record().sessions.last().unwrap().day;
    let eve = Day(trial.today().date.0 - 1);
    assert_eq!(recorded(), eve);
    let why = trial.run(&["log", "geo", "50"]).unwrap_err().to_string();
    assert!(why.contains(&format!("2 h on {eve}")), "{why}");
    trial.ok("start num --minutes 120 --quiet\nlog num 50");
    assert_eq!(recorded(), eve);
    trial.hour.set(hour + 8);
    trial.ok("log geo 50");
    assert_eq!(recorded(), trial.today().date);
}

#[test]
fn a_video_belongs_to_the_section_it_names() {
    let trial = Trial::new();
    trial.ok("add video subject=num section=2.1 title=Halving url=https://example.org/h");
    let of = || {
        let mut record = trial.record();
        let section = record.videos.last().unwrap().section;
        section.map(|section| record.section(section).unwrap().label.clone())
    };
    assert_eq!(of().as_deref(), Some("2.1"));
    for (change, label) in [
        ("section=1.2", Some("1.2")),
        ("subject=geo section=geo/A", Some("A")),
        ("section=", None),
    ] {
        trial.ok(&format!("set video 4 {change}"));
        assert_eq!(of().as_deref(), label);
    }
    // It is one of geo's now.
    trial.no("set video 4 section=1.2");
}

/// How much light a colour gives, as the web's rules for contrast count it.
fn light(hex: u32) -> f64 {
    let part = |shift: u32| {
        let part = f64::from(hex >> shift & 0xff) / 255.0;
        if part <= 0.04045 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0)
}

#[test]
fn letters_can_be_read_on_every_ground() {
    let contrast = |one: u32, other: u32| {
        let (one, other) = (light(one), light(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    };
    for on in [
        Ground::Paper,
        Ground::Panel,
        Ground::Blue,
        Ground::Brown,
        Ground::Yellow,
    ] {
        for of in [false, true].map(|dark| colours(on, dark)) {
            let letters = [of.ink, of.soft, of.link];
            let grounds = [of.back, of.hover];
            let pairs = letters
                .iter()
                .flat_map(|ink| grounds.map(|back| (*ink, back)));
            for (ink, back) in pairs.chain([(of.on_main, of.main)]) {
                let is = contrast(ink, back);
                assert!(is >= 4.5, "{ink:06x} on {back:06x}, {on:?}: {is:.2}");
            }
            // Shapes need less.
            assert!(contrast(of.accent, of.back) >= 3.0, "{on:?}");
        }
    }
    // More time stands out more from the page.
    assert!(heat(false).is_sorted_by(|less, more| light(*less) > light(*more)));
    assert!(heat(true).is_sorted_by(|less, more| light(*less) < light(*more)));
}
