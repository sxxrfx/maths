//! Bad files, saved copies, being stopped in the middle of a save, and an app that comes and goes.

mod common;

use std::{
    fs,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use common::{Folder, contents};
use maths::{
    record::Record,
    socket,
    store::{Error, Store, refuse},
};
use serde_json::{Value, json};

fn maths(folder: &Folder) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_maths"));
    command
        .env("MATHS_HOME", &folder.0)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

#[test]
fn a_change_that_fails_leaves_nothing_behind() {
    let folder = Folder::new();
    let before = contents(&folder.file());
    let refused = folder.store().change(|store| {
        store.record.sessions.clear();
        refuse::<()>("No.")
    });
    assert!(matches!(refused, Err(Error::Refused(_))));
    let nonsense = folder.store().change(|store| {
        store.record.sessions.clear();
        store.record.subjects[0].status = "party".into();
        Ok(())
    });
    assert!(matches!(nonsense, Err(Error::Refused(_))));
    assert_eq!(contents(&folder.file()), before);
}

#[test]
fn one_wrong_bit_anywhere_is_noticed() {
    let folder = Folder::new();
    let whole = fs::read(folder.file()).unwrap();
    let right = contents(&folder.file());
    for at in 0..whole.len() * 8 {
        let mut bytes = whole.clone();
        bytes[at / 8] ^= 1 << (at % 8);
        if let Ok(record) = Record::read(&bytes) {
            assert_eq!(record, right, "bit {} of byte {}", at % 8, at / 8);
        }
    }
}

#[test]
fn a_link_that_came_with_the_data_is_opened_only_if_it_is_one() {
    let folder = Folder::new();
    let app = "/System/Applications/Calculator.app";
    let change = |store: &mut Store| {
        store.record.videos[0].url = app.into();
        store.record.subjects[0].file = Some(format!("file://{app}"));
        store.record.subjects[0].thread = Some(app.into());
        Ok(())
    };
    folder.store().change(change).unwrap();
    for what in ["video", "book", "tutor"] {
        let mut open = maths(&folder);
        let open = open.env("MATHS_OPEN", "off").args(["open", "num", what]);
        assert!(!open.status().unwrap().success(), "{what}");
    }
    assert!(!folder.0.join("opened").exists());
}

#[test]
fn a_session_starts_and_the_tutor_opens_when_the_book_is_gone() {
    let folder = Folder::new();
    let change = |store: &mut Store| {
        let geo = store.record.subjects.iter_mut();
        let geo = geo.into_iter().find(|row| row.id == "geo").unwrap();
        geo.file = Some("/no/such/book.pdf".into());
        geo.thread = Some("t3code://threads/env/geo".into());
        Ok(())
    };
    folder.store().change(change).unwrap();
    let mut start = maths(&folder);
    let start = start.env("MATHS_OPEN", "off").args(["start", "geo"]);
    let start = start.stdout(Stdio::piped()).output().unwrap();
    let said = String::from_utf8(start.stdout).unwrap();
    assert!(start.status.success());
    assert!(
        said.contains("Started Géométrie. The book is not at"),
        "{said}"
    );
    let opened = fs::read_to_string(folder.0.join("opened")).unwrap();
    assert_eq!(opened, "t3code://threads/env/geo\n");
}

#[test]
fn a_note_can_be_any_word() {
    let folder = Folder::new();
    for (minutes, note) in [("30", "-h"), ("31", "--help"), ("32", "--json")] {
        let mut log = maths(&folder);
        let log = log.args(["log", "num", minutes, "--again", "--note", note]);
        assert!(log.status().unwrap().success());
        assert_eq!(folder.store().record.sessions.last().unwrap().note, note);
    }
    let mut version = maths(&folder);
    let version = version.args(["--version", "--json"]).stdout(Stdio::piped());
    let said = String::from_utf8(version.output().unwrap().stdout).unwrap();
    assert!(said.contains("There is no command"), "{said}");
}

#[test]
fn damaged_files_are_named_and_left_alone() {
    let folder = Folder::new();
    folder.ok(&["log", "geo", "50"]);
    let whole = fs::read(folder.file()).unwrap();
    let mut scrambled = whole.clone();
    scrambled[whole.len() / 2..].fill(0xA5);
    let cases = [
        b"hello".repeat(1000),
        scrambled,
        whole[..whole.len() / 2].to_vec(),
        Vec::new(),
    ];
    for bytes in cases {
        fs::write(folder.file(), &bytes).unwrap();
        let message = folder.no(&["log", "num", "50"]);
        assert!(message.contains("restore"), "{message}");
        assert_eq!(fs::read(folder.file()).unwrap(), bytes);
    }
}

#[test]
fn a_saved_copy_comes_back_whole() {
    let folder = Folder::new();
    let before = contents(&folder.file());
    folder.ok(&["log", "geo", "50", "--finish"]);
    folder.ok(&["set", "subject", "num", "name=Other"]);
    let changed = contents(&folder.file());
    let copies = folder.ok(&["restore"])["copies"].clone();
    let day = copies[0].as_str().unwrap();
    // It works on a damaged file too, and keeps what it replaces.
    folder.ok(&["restore", day]);
    assert_eq!(contents(&folder.file()), before);
    let kept = fs::read_dir(folder.0.join("backups"))
        .unwrap()
        .flatten()
        .find(|entry| entry.path().extension().unwrap() == "old")
        .unwrap();
    assert_eq!(contents(&kept.path()), changed);

    fs::write(folder.file(), "broken").unwrap();
    folder.ok(&["restore", day]);
    assert_eq!(contents(&folder.file()), before);
    fs::remove_file(folder.file()).unwrap();
    folder.ok(&["restore", day]);
    assert_eq!(contents(&folder.file()), before);
    folder.no(&["restore", "2020-01-01"]);
}

#[test]
fn what_a_restore_replaces_is_kept_also_twice_in_one_second() {
    let folder = Folder::new();
    folder.ok(&["log", "geo", "50"]);
    let changed = contents(&folder.file());
    let day = folder.ok(&["restore"])["copies"][0].clone();
    for _ in 0..3 {
        folder.ok(&["restore", day.as_str().unwrap()]);
    }
    let kept = fs::read_dir(folder.0.join("backups")).unwrap().flatten();
    let kept: Vec<_> = kept
        .filter(|entry| entry.path().extension().unwrap() == "old")
        .map(|entry| contents(&entry.path()))
        .collect();
    assert_eq!(kept.len(), 3);
    assert!(kept.contains(&changed));
}

#[test]
fn a_damaged_copy_is_never_put_back() {
    let folder = Folder::new();
    folder.ok(&["log", "geo", "50"]);
    let day = folder.ok(&["restore"])["copies"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let copy = folder.0.join(format!("backups/{day}.record"));
    let mut bytes = fs::read(&copy).unwrap();
    let half = bytes.len() / 2;
    bytes[half..].fill(0xA5);
    fs::write(&copy, bytes).unwrap();
    let before = contents(&folder.file());
    folder.no(&["restore", &day]);
    assert_eq!(contents(&folder.file()), before);
}

#[test]
fn ten_days_of_copies_are_kept() {
    let folder = Folder::new();
    for day in 0..15 {
        folder
            .later(day)
            .change(|store| {
                store.record.set("remind", Some(&day.to_string()));
                Ok(())
            })
            .unwrap();
    }
    assert_eq!(
        folder.ok(&["restore"])["copies"].as_array().unwrap().len(),
        10
    );
}

#[test]
fn being_killed_while_saving_loses_nothing_already_saved() {
    let folder = Folder::new();
    let sessions = || {
        let record = folder.store().record;
        record.check().unwrap();
        record.sessions.len()
    };
    let mut saved = sessions();
    let mut killed = 0;
    for round in 0..60 {
        let mut child = maths(&folder)
            .args(["log", "geo", "10", "--again"])
            .spawn()
            .unwrap();
        thread::sleep(Duration::from_micros(round * 250));
        let _ = child.kill();
        let status = child.wait().unwrap();
        let now = sessions();
        if status.success() {
            assert_eq!(
                now,
                saved + 1,
                "a session that was reported saved is missing"
            );
        } else {
            killed += 1;
            assert!(now == saved || now == saved + 1);
        }
        saved = now;
    }
    assert!(killed > 0, "no run was killed");
}

#[test]
fn many_writers_at_once_all_get_through() {
    let folder = Folder::new();
    let children: Vec<_> = (0..12)
        .map(|_| {
            maths(&folder)
                .args(["log", "geo", "10", "--again"])
                .spawn()
                .unwrap()
        })
        .collect();
    for mut child in children {
        assert!(child.wait().unwrap().success());
    }
    assert_eq!(folder.ok(&["today"])["blocks"]["minutes"], 120);
}

#[test]
fn only_this_user_can_read_the_data() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new();
    folder.ok(&["log", "geo", "10"]);
    // What a killed command left behind must not be in the way, nor open to others.
    fs::write(folder.0.join("maths.new"), "half").unwrap();
    folder.ok(&["log", "geo", "10", "--again"]);
    let mode = |path: std::path::PathBuf| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(folder.0.clone()), 0o700);
    assert_eq!(mode(folder.file()), 0o600);
    assert_eq!(mode(folder.0.join("backups")), 0o700);
    for copy in fs::read_dir(folder.0.join("backups")).unwrap() {
        assert_eq!(mode(copy.unwrap().path()), 0o600);
    }
}

#[test]
fn the_file_of_the_first_builds_is_brought_over_once_and_kept() {
    let folder = Folder::empty();
    let first = folder.0.join("maths.db");
    let make = || {
        let db = rusqlite::Connection::open(&first).unwrap();
        db.execute_batch(include_str!("common/first.sql")).unwrap();
    };
    make();
    // Two commands at once must not get in each other's way.
    let children = [(); 4].map(|()| maths(&folder).spawn().unwrap());
    for mut child in children {
        assert!(child.wait().unwrap().success());
    }
    assert!(!first.exists());
    let today = folder.ok(&["today"]);
    assert_eq!(today["next"]["subject"], "geo");
    assert_eq!(today["next"]["exercises"]["unaided"], 1);
    assert_eq!(folder.turns(), ["geo", "num", "geo", "num"]);
    assert_eq!(
        folder.ok(&["course", "num"])["books"][0]["title"],
        "Numbers"
    );
    assert_eq!(folder.ok(&["subject", "num"])["log"][0]["note"], "a\tb");
    folder.ok(&["undo"]);
    assert_eq!(folder.ok(&["subject", "num"])["sections"][0]["done"], false);
    // A daily copy from then can still be put back.
    make();
    fs::rename(&first, folder.0.join("backups/2026-12-01.db")).unwrap();
    folder.ok(&["restore", "2026-12-01"]);
    assert_eq!(folder.ok(&["subject", "num"])["sections"][0]["done"], true);
}

/// Runs the app's part of the socket with answers of its own.
fn stand_in(folder: &Folder, answer: impl Fn(Vec<String>) -> Value + Send + 'static) {
    let listener = socket::listen(&folder.0).unwrap();
    thread::spawn(move || socket::serve(&listener, answer));
}

#[test]
fn an_app_that_ends_while_it_is_asked_counts_as_closed() {
    let folder = Folder::empty();
    let listener = socket::listen(&folder.0).unwrap();
    let times = 500;
    let app = thread::spawn(move || listener.incoming().take(times).for_each(drop));
    // It hangs up at another moment each time.
    for _ in 0..times {
        assert_eq!(socket::ask(&folder.0, &["state".into()]).unwrap(), None);
    }
    app.join().unwrap();
    assert_eq!(socket::ask(&folder.0, &["state".into()]).unwrap(), None);
}

#[test]
fn quit_waits_until_the_app_has_ended() {
    let folder = Folder::empty();
    stand_in(&folder, |_| json!({ "ok": true, socket::CLOSING: true }));
    let home = folder.0.clone();
    let quit = thread::spawn(move || socket::ask(&home, &["quit".into()]).unwrap());
    thread::sleep(Duration::from_millis(300));
    // The stand-in never ends, so the one who asked must still be waiting for that.
    assert!(!quit.is_finished());
}

#[test]
fn macos_is_told_of_every_change_to_the_reminder_with_the_app_closed() {
    let folder = Folder::new();
    let told = || fs::read_to_string(folder.0.join("reminder")).unwrap_or_default();
    let run = |words: &[&str]| {
        let done = maths(&folder).env("MATHS_OPEN", "off").args(words).status();
        assert!(done.unwrap().success(), "{words:?}");
    };
    let becomes = |right: &dyn Fn(&str) -> bool| {
        for _ in 0..200 {
            if right(&told()) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("macOS was last told {:?}", told());
    };
    run(&["setting", "remind", "08:30"]);
    becomes(&|words| words.starts_with("8:30 ["));
    let first = told();
    let next = folder.ok(&["today"])["next"]["subject"].clone();
    run(&["log", next.as_str().unwrap(), "45"]);
    becomes(&|words| words.starts_with("8:30 [") && words != first);
    run(&["pace", "0", "0", "2", "0", "0", "0", "0"]);
    becomes(&|words| words.starts_with("8:30 [4] "));
    run(&["setting", "remind", "off"]);
    becomes(&str::is_empty);
}

#[test]
fn a_reader_that_went_away_is_no_crash() {
    let folder = Folder::new();
    for (words, code) in [(&["courses"][..], 0), (&["no-such-thing"], 1)] {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let ended = maths(&folder)
            .args(words)
            .stdout(writer.try_clone().unwrap())
            .stderr(writer)
            .status()
            .unwrap();
        assert_eq!(ended.code(), Some(code), "{words:?}: {ended}");
    }
}

#[test]
fn staying_in_the_menu_bar_is_a_choice_that_is_kept() {
    let folder = Folder::new();
    assert_eq!(folder.store().record.setting("menu-bar"), None);
    folder.ok(&["setting", "menu-bar", "on"]);
    assert_eq!(folder.store().record.setting("menu-bar"), Some("on"));
    folder.ok(&["setting", "menu-bar", "off"]);
    assert_eq!(folder.store().record.setting("menu-bar"), None);
}
