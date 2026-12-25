//! Bad files, saved copies, and being stopped in the middle of a save.

mod common;

use std::{
    fs,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use common::{Folder, contents};
use maths::store::{Error, Store};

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
    let failed = folder.store().change(|store| {
        store.run("DELETE FROM session", [])?;
        store.run(
            "INSERT INTO session (day, minutes, kind) VALUES ('2026-12-25', 5, 'party')",
            [],
        )
    });
    assert!(matches!(failed, Err(Error::Refused(_))));
    assert_eq!(contents(&folder.file()), before);
}

#[test]
fn damaged_files_are_named_and_left_alone() {
    let folder = Folder::new();
    folder.ok(&["log", "geo", "50"]);
    let whole = fs::read(folder.file()).unwrap();
    let mut scrambled = whole.clone();
    scrambled[2048..].fill(0xA5);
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
    let copy = folder.0.join(format!("backups/{day}.db"));
    let mut bytes = fs::read(&copy).unwrap();
    bytes[2048..].fill(0xA5);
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
            .change(|store| store.set("remind", Some("on")))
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
        folder
            .store()
            .one("SELECT COUNT(*) FROM session", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap()
            .unwrap()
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
        let store = Store::open(&folder.0).unwrap();
        store.check().unwrap();
        drop(store);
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
    let mode = |path: std::path::PathBuf| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(folder.0.clone()), 0o700);
    assert_eq!(mode(folder.file()), 0o600);
    assert_eq!(mode(folder.0.join("backups")), 0o700);
}
