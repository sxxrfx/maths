//! What can happen to the file between two moments: a kill, a power cut, another writer, damage.

use std::path::Path;

use super::{Chance, Did, Files, Trial, take, words};
use crate::{
    record::{Record, Turn},
    store::{self, Disk, Error, Store, refuse},
};

/// Every state that the disk can be in after a kill, and after a power cut, at each step.
fn cut_short(before: &Files, did: &[Did]) -> Vec<Files> {
    let mut states = Vec::new();
    let mut files = before.clone();
    for step in did {
        // A kill in the middle of a write leaves the start of it.
        if let Did::Write(path, bytes) = step {
            for part in [0, bytes.len() / 2] {
                let mut files = files.clone();
                take(&mut files, &Did::Write(path.clone(), bytes[..part].into()));
                states.push(files);
            }
        }
        take(&mut files, step);
        states.push(files.clone());
    }
    // When the power goes, the disk has all from before some point where order was asked for, and
    // any of the steps after it.
    let mut files = before.clone();
    for steps in did.split_inclusive(|step| matches!(step, Did::InOrder)) {
        for chosen in 0..1 << steps.len() {
            let mut files = files.clone();
            let some = steps.iter().enumerate();
            for (_, step) in some.filter(|(at, _)| chosen >> at & 1 == 1) {
                take(&mut files, step);
            }
            states.push(files);
        }
        steps.iter().for_each(|step| take(&mut files, step));
    }
    states
}

#[test]
fn a_kill_or_a_power_cut_at_any_step_leaves_the_old_or_the_new_file_whole() {
    let trial = Trial::new();
    // Old copies, so that saving also throws one away.
    for day in 10..20 {
        let copy = format!("backups/2026-11-{day}.record");
        let file = store::file(&trial);
        let bytes = trial.read(&file).unwrap();
        trial
            .files
            .borrow_mut()
            .insert(trial.home().join(copy), bytes);
    }
    for line in [
        "log geo 50 --finish",
        "start num --quiet",
        "stop num --minutes 40",
        "undo",
        "restore 2026-12-25",
    ] {
        let file = store::file(&trial);
        let files = trial.files.borrow().clone();
        trial.did.take();
        trial.ok(line);
        let after = trial.files.borrow().clone();
        let states = cut_short(&files, &trial.did.take());
        assert!(states.len() > 10);
        for state in states {
            let now = &state[&file];
            assert!(
                *now == files[&file] || *now == after[&file],
                "{line}: neither old nor new"
            );
            // Whoever comes next is not disturbed by what was left behind, and every copy is whole.
            trial.files.replace(state);
            trial.ok("log review 5 --again");
            for copy in store::list_backups(&trial).unwrap() {
                assert!(Record::read(&trial.read(&copy).unwrap()).is_ok(), "{line}");
            }
        }
        trial.files.replace(after);
    }
}

#[test]
fn a_change_saved_by_another_in_the_meantime_is_kept() {
    let trial = Trial::new();
    for own in [
        "log geo 50",
        "start geo --quiet",
        "set subject num name=Other",
    ] {
        let sessions = trial.record().sessions.len();
        trial
            .others
            .replace(vec![vec!["log", "review", "7", "--again"]]);
        trial.ok(own);
        let new = &trial.record().sessions[sessions..];
        assert!(new.iter().any(|row| row.minutes == 7), "{own}");
        assert_eq!(new.len(), if own.starts_with("log") { 2 } else { 1 });
    }
    // Whoever never gets a turn says so and changes nothing.
    trial.held.set(true);
    assert!(trial.no("log num 50").contains("Another command"));
}

#[test]
fn a_change_that_fails_or_contradicts_the_rest_leaves_nothing_behind() {
    let trial = Trial::new();
    let before = trial.files.borrow().clone();
    let refused = Store::change(&trial, |store| {
        store.record.sessions.clear();
        refuse::<()>("No.")
    });
    assert!(matches!(refused, Err(Error::Refused(_))));
    let nonsense = Store::change(&trial, |store| {
        store.record.subjects[0].status = "party".into();
        Ok(())
    });
    assert!(matches!(nonsense, Err(Error::Refused(_))));
    assert!(*trial.files.borrow() == before);
}

#[test]
fn one_wrong_bit_anywhere_is_noticed() {
    let trial = Trial::new();
    let mut bytes = trial.read(&store::file(&trial)).unwrap();
    let right = trial.record();
    for at in 0..bytes.len() * 8 {
        bytes[at / 8] ^= 1 << (at % 8);
        if let Ok(record) = Record::read(&bytes) {
            assert_eq!(record, right, "bit {} of byte {}", at % 8, at / 8);
        }
        bytes[at / 8] ^= 1 << (at % 8);
    }
}

#[test]
fn damage_is_named_and_left_alone_until_a_copy_is_put_back() {
    let trial = Trial::new();
    let file = store::file(&trial);
    let before = trial.record();
    trial.ok("log geo 50 --finish");
    let changed = trial.record();
    let whole = trial.read(&file).unwrap();
    let mut scrambled = whole.clone();
    scrambled[whole.len() / 2..].fill(0xA5);
    let broken = [
        b"hello".repeat(1000),
        scrambled.clone(),
        whole[..whole.len() / 2].to_vec(),
        Vec::new(),
    ];
    let put =
        |path: &Path, bytes: &[u8]| _ = trial.files.borrow_mut().insert(path.into(), bytes.into());
    for bytes in broken {
        put(&file, &bytes);
        assert!(trial.no("log num 50").contains("maths restore"));
        assert_eq!(trial.ok("restore")["copies"][0], "2026-12-25");
        trial.ok("restore 2026-12-25");
        assert_eq!(trial.record(), before);
    }
    // Also when the file is gone; and what a restore replaces is kept, also twice in a second.
    trial.files.borrow_mut().remove(&file);
    assert!(trial.no("today").contains("No study data"));
    trial.ok("restore 2026-12-25");
    put(&file, &whole);
    trial.ok("restore 2026-12-25\nrestore 2026-12-25");
    let files = trial.files.borrow().clone();
    let kept = files
        .iter()
        .filter(|(path, _)| path.extension().unwrap() == "old");
    let kept: Vec<_> = kept.map(|(_, bytes)| Record::read(bytes)).collect();
    assert_eq!(kept.len(), 6);
    assert!(kept.iter().flatten().any(|record| *record == changed));
    trial.no("restore 2020-01-01");
    // A copy that is damaged itself is never put back.
    put(&trial.home().join("backups/2026-12-25.record"), &scrambled);
    trial.no("restore 2026-12-25");
}

#[test]
fn the_first_change_of_a_day_keeps_a_copy_and_ten_are_kept() {
    let trial = Trial::new();
    for day in 0..15 {
        let before = trial.record();
        trial.ok("log review 5\nlog review 5 --again");
        let copies = store::list_backups(&trial).unwrap();
        assert_eq!(copies.len(), 10.min(day + 1));
        assert_eq!(
            Record::read(&trial.read(&copies[0]).unwrap()).unwrap(),
            before
        );
        trial.later(1);
    }
    // What changes nothing writes nothing.
    trial.did.take();
    trial.ok("today\nsetting menu-bar off");
    assert!(trial.did.take().is_empty());
}

/// The course that does not have this turn.
fn other(turn: &Turn) -> &'static str {
    if turn.subject == "num" { "geo" } else { "num" }
}

/// Whatever is asked, in any order: a refusal changes nothing, undo takes back exactly the last
/// session, no turn is lost or made up, and the file reads back as it was written.
#[test]
fn any_commands_in_any_order_keep_the_promises() {
    const ASKED: [&str; 36] = [
        "start --quiet",
        "start num --quiet",
        "start geo --quiet",
        "stop",
        "stop num --finish",
        "stop geo --minutes 40",
        "stop --passed --score 4/5",
        "stop --failed",
        "discard",
        "discard num",
        "log num 50",
        "log num 25 --again",
        "log geo 30 --finish",
        "log geo 30 --kind tutor --again",
        "log review 20 --again",
        "log num 45 --day 2026-12-20",
        "undo",
        "undo num",
        "undo geo",
        "undo review",
        "first num",
        "first geo",
        "first num --undo",
        "first geo --undo",
        "unit done num 1.2",
        "unit todo num 1.2",
        "unit done geo B",
        "check num passed",
        "check num failed --score 1/5",
        "check 1 passed",
        "exercise add num 1.2 1 2 3 --difficulty medium",
        "exercise mark num 1.2 1 2 3 unaided",
        "skill set geo Seeing 4",
        "order geo num num:tutor",
        "setting remind 7:30",
        "set section num/1.2 needs=geo/A",
    ];
    for seed in 1..=60 {
        let mut chance = Chance(seed * 0x9e37_79b9);
        let trial = Trial::new();
        let mut said = Vec::new();
        for _ in 0..25 {
            let line = *chance.of(&ASKED);
            said.push(line);
            let story = || format!("seed {seed}: {}", said.join("; "));
            let before = (trial.record(), trial.files.borrow().clone());
            let done = trial.run(&words(line)).is_ok();
            let now = trial.record();
            if !done {
                assert!(*trial.files.borrow() == before.1, "{}", story());
            }
            assert_eq!(Record::read(&now.write()).unwrap(), now, "{}", story());
            let (was, is) = (before.0.sessions.len(), now.sessions.len());
            // Put first and taken back again is as if nothing had been asked.
            let turn = before.0.queue.first();
            let moved = turn.filter(|turn| line == format!("first {}", other(turn)));
            if moved.is_some() {
                let kept = trial.files.borrow().clone();
                trial.ok(&format!("{line} --undo"));
                let (mut back, mut then) = (trial.record(), before.0.clone());
                then.set("moved", None);
                back.rest.clone_from(&then.rest);
                assert_eq!(back, then, "{} and back", story());
                trial.files.replace(kept);
            }
            let recorded = done && (line.starts_with("log") || line.starts_with("stop"));
            let expected = was + usize::from(recorded);
            let undone = usize::from(done && line.starts_with("undo"));
            assert_eq!(is, expected - undone, "{}", story());
            if recorded {
                // Every turn that waited still does, but the one that was used.
                let mut used = before.0.queue.clone();
                let kept = |turn: &Turn| {
                    let at = used.iter().position(|one| one == turn);
                    at.map(|at| used.remove(at)).is_some()
                };
                let all_kept = now.queue.iter().all(kept);
                let new_round = before.0.queue.is_empty();
                assert!(new_round || all_kept && used.len() <= 1, "{}", story());
                // And undo brings all of it back, but for a clock that ran and is gone.
                let kept = trial.files.borrow().clone();
                let newest = now.sessions.iter().map(|row| row.id).max();
                if now.sessions.last().map(|row| row.id) == newest {
                    trial.ok("undo");
                    let undone = trial.record();
                    let then = &before.0;
                    // A clock that ran for it stays stopped, and a course that was put first
                    // before it stays there.
                    let settings = |record: &Record| {
                        let mut settings = record.settings.clone();
                        settings.retain(|setting| !["clock", "moved"].contains(&&*setting.key));
                        settings
                    };
                    assert_eq!(undone.sessions, then.sessions, "{} and undo", story());
                    assert_eq!(undone.exams, then.exams, "{} and undo", story());
                    assert_eq!(undone.subjects, then.subjects, "{} and undo", story());
                    assert_eq!(settings(&undone), settings(then), "{} and undo", story());
                    if !new_round {
                        assert_eq!(undone.queue, then.queue, "{} and undo", story());
                    }
                    let done = |record: &Record| -> Vec<_> {
                        let sections = record.sections.iter();
                        sections.map(|row| (row.id, row.status == "done")).collect()
                    };
                    assert_eq!(done(&undone), done(then), "{} and undo", story());
                }
                trial.files.replace(kept);
            }
        }
    }
}
