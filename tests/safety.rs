//! Bad files, saved copies, and being stopped in the middle of a save.

mod common;

use std::{
    fs,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use common::{Folder, contents};
use maths::store::{Error, refuse};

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
