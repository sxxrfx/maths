//! The order of courses, sessions, checks and undo.

mod common;

use common::{Folder, contents};
use maths::today::Today;

#[test]
fn the_next_course_waits_for_as_long_as_it_takes() {
    let folder = Folder::new();
    for days in [0, 1, 30] {
        let today = Today::load(&folder.later(days)).unwrap();
        assert_eq!(today.subjects[today.next.unwrap().subject].id, "geo");
    }
}

#[test]
fn a_course_done_out_of_turn_uses_its_nearest_turn() {
    let folder = Folder::new();
    assert_eq!(folder.turns(), ["geo", "num", "num", "geo"]);
    folder.ok(&["log", "num", "50"]);
    // The tutor turn is used; geo still leads.
    assert_eq!(folder.turns(), ["geo", "num", "geo", "num"]);
}

#[test]
fn doing_one_first_keeps_the_rest_in_order() {
    let folder = Folder::new();
    folder.ok(&["first", "num"]);
    assert_eq!(folder.turns(), ["num", "geo", "num", "geo"]);
    folder.no(&["first", "nothing"]);
}

#[test]
fn a_session_runs_and_is_recorded() {
    let folder = Folder::new();
    folder.ok(&["start", "--quiet"]);
    assert_eq!(folder.ok(&["today"])["running"]["subject"], "geo");
    folder.no(&["start"]);
    folder.ok(&["stop", "--finish", "--minutes", "40", "--note", "points"]);
    let page = folder.ok(&["subject", "geo"]);
    assert_eq!(page["log"][0]["minutes"], 40);
    assert_eq!(page["log"][0]["section"], "A");
    assert_eq!(page["sections"][0]["done"], true);
    assert_eq!(folder.turns()[0], "num");
    folder.no(&["stop"]);
}

#[test]
fn a_session_left_running_overnight_is_not_a_night_of_study() {
    let folder = Folder::new();
    folder.ok(&["start", "--quiet"]);
    let mut store = folder.store();
    store
        .change(|store| store.set("clock", Some("1000 geo s21")))
        .unwrap();
    folder.ok(&["stop"]);
    assert_eq!(
        folder.ok(&["subject", "geo"])["log"][0]["minutes"],
        maths::plan::LONGEST
    );
}

#[test]
fn undo_puts_everything_back() {
    let folder = Folder::new();
    let before = contents(&folder.file());
    folder.ok(&["log", "geo", "50", "--finish"]);
    assert_ne!(contents(&folder.file()), before);
    folder.ok(&["undo"]);
    let after = folder.ok(&["today"]);
    assert_eq!(after["next"]["subject"], "geo");
    assert_eq!(after["next"]["label"], "A");
    assert_eq!(folder.turns(), ["geo", "num", "num", "geo"]);
}

#[test]
fn undo_returns_a_turn_taken_out_of_order_to_its_own_place() {
    let folder = Folder::new();
    folder.ok(&["log", "num", "50"]);
    folder.ok(&["undo"]);
    assert_eq!(folder.turns(), ["geo", "num", "num", "geo"]);
}

#[test]
fn a_section_can_only_need_sections_that_exist() {
    let folder = Folder::new();
    let add = |needs| {
        [
            "add",
            "section",
            "subject=geo",
            "label=Z",
            "title=Last",
            needs,
        ]
    };
    folder.no(&add("needs=num:1.1"));
    folder.ok(&add("needs=A num/1.1"));
    let page = folder.ok(&["subject", "geo", "Z"]);
    assert_eq!(page["needs"].as_array().unwrap().len(), 2);
    folder.no(&["set", "section", "geo/Z", "needs=Z"]);
}

#[test]
fn undo_leaves_a_section_that_was_done_before() {
    let folder = Folder::new();
    folder.ok(&["unit", "done", "geo", "A"]);
    folder.ok(&["log", "geo", "50"]);
    folder.ok(&["undo"]);
    assert_eq!(folder.ok(&["subject", "geo"])["sections"][0]["done"], true);
}

#[test]
fn the_same_sitting_is_not_recorded_twice() {
    let folder = Folder::new();
    folder.ok(&["log", "geo", "50"]);
    assert!(folder.no(&["log", "geo", "50"]).contains("--again"));
    folder.ok(&["log", "geo", "20", "--again"]);
    assert_eq!(folder.ok(&["today"])["blocks"]["minutes"], 70);
}

#[test]
fn a_chapter_check_opens_three_days_after_its_last_section() {
    let folder = Folder::new();
    folder.ok(&["unit", "done", "num", "1.2"]);
    let next = |days: i64| {
        let today = Today::load(&folder.later(days)).unwrap();
        today
            .then
            .iter()
            .chain(&today.next)
            .find(|lead| today.subjects[lead.subject].id == "num")
            .unwrap()
            .title
            .clone()
    };
    assert_eq!(next(2), "Halves, ½");
    assert_eq!(next(3), "Check: 1 Whole numbers");
    // A failed check comes back; a passed one does not.
    folder.ok(&["check", "num", "failed", "--score", "2/5"]);
    assert_eq!(next(2), "Halves, ½");
    assert_eq!(next(3), "Check: 1 Whole numbers");
    folder.ok(&["check", "num", "passed", "--score", "5/5"]);
    assert_eq!(next(30), "Halves, ½");
    folder.no(&["check", "num", "passed"]);
}

#[test]
fn a_subject_ends_with_its_final_assessment() {
    let folder = Folder::new();
    folder.ok(&["unit", "done", "geo", "A"]);
    folder.ok(&["unit", "done", "geo", "B"]);
    assert_eq!(folder.ok(&["today"])["next"]["step"], "final");
    folder.ok(&["check", "geo", "passed"]);
    assert!(!folder.turns().contains(&"geo".to_owned()));
}

#[test]
fn easing_in_adds_a_block_a_week() {
    let folder = Folder::new();
    folder.ok(&["pace", "3", "3", "3", "3", "3", "3", "3"]);
    folder.ok(&["ease", "2026-12-23"]);
    let target = |day: &str| {
        maths::plan::target(&folder.store(), maths::day::Day::parse(day).unwrap()).unwrap()
    };
    assert_eq!(
        [
            target("2026-12-21"),
            target("2026-12-28"),
            target("2027-01-04"),
            target("2027-02-01")
        ],
        [1, 2, 3, 3]
    );
}

#[test]
fn exercises_decide_when_a_section_is_secure() {
    let folder = Folder::new();
    folder.ok(&[
        "exercise",
        "add",
        "geo",
        "A",
        "1",
        "2",
        "3",
        "--difficulty",
        "routine",
    ]);
    folder.ok(&["exercise", "mark", "geo", "A", "1", "2", "unaided"]);
    assert_eq!(
        folder.ok(&["subject", "geo"])["sections"][0]["secure"],
        false
    );
    assert_eq!(
        folder.ok(&["exercise", "mark", "geo", "A", "3", "unaided"])["secure"],
        true
    );
    // Setting them again keeps the marks.
    folder.ok(&["exercise", "add", "geo", "A", "1", "--difficulty", "hard"]);
    assert_eq!(
        folder.ok(&["subject", "geo"])["sections"][0]["exercises"][0]["result"],
        "unaided"
    );
    folder.no(&["exercise", "mark", "geo", "A", "9", "unaided"]);
    folder.no(&["exercise", "mark", "geo", "A", "1", "great"]);
}

#[test]
fn anything_can_be_added_changed_and_removed() {
    let folder = Folder::new();
    folder.ok(&[
        "add",
        "section",
        "subject=geo",
        "label=C",
        "title=Planes",
        "page=7",
    ]);
    folder.ok(&["set", "section", "geo/C", "title=Planes and lines", "page="]);
    let page = folder.ok(&["subject", "geo"]);
    assert_eq!(page["sections"][2]["title"], "Planes and lines");
    assert!(page["sections"][2]["page"].is_null());
    folder.ok(&["remove", "section", "geo/C"]);
    folder.ok(&["set", "subject", "geo", "thread=t3-thread://v2/env/a:b"]);
    assert_eq!(
        folder.ok(&["subject", "geo"])["thread"],
        "t3code://threads/env/a%3Ab"
    );
    assert!(folder.no(&["remove", "subject", "num"]).contains("--again"));
    for wrong in [
        &["set", "section", "geo/A", "colour=red"][..],
        &["set", "section", "geo/A", "page=two"],
        &["set", "section", "geo/A", "title="],
        &["set", "session", "1", "day=yesterday"],
        &["set", "subject", "geo", "file=/no/such/book.pdf"],
        &["set", "subject", "geo", "status=paused"],
        &["set", "video", "99", "title=x"],
        &["remove", "schedule", "1"],
        &["log", "geo", "0"],
        &["log", "geo", "50", "--block", "1"],
        &["log", "geo", "50", "--day", "2099-01-01"],
        &["log", "geo", "50", "--finsh"],
        &["frobnicate"],
    ] {
        let before = contents(&folder.file());
        folder.no(wrong);
        assert_eq!(contents(&folder.file()), before, "{wrong:?}");
    }
}

#[test]
fn what_a_section_needs_follows_a_new_label_and_must_exist() {
    let folder = Folder::new();
    folder.ok(&["set", "section", "num/1.2", "needs=1.1 geo/A"]);
    let needs = || folder.ok(&["subject", "num", "1.2"])["needs"].clone();
    assert_eq!(needs(), serde_json::json!(["num/1.1", "geo/A"]));
    folder.ok(&["set", "section", "geo/A", "label=Z"]);
    folder.ok(&["set", "section", "num/1.1", "label=1.0"]);
    assert_eq!(needs(), serde_json::json!(["num/1.0", "geo/Z"]));
    folder.no(&["set", "section", "num/1.2", "needs=9.9"]);
    folder.no(&["set", "section", "num/1.2", "needs=1.2"]);
    assert_eq!(needs(), serde_json::json!(["num/1.0", "geo/Z"]));
    folder.ok(&["set", "section", "num/1.2", "needs="]);
    assert_eq!(needs(), serde_json::json!([]));
}

#[test]
fn the_reading_list_takes_changes_and_refuses_nonsense() {
    let folder = Folder::new();
    let books = |course: &str| folder.ok(&["course", course])["books"].clone();
    let first = books("num")[0].clone();
    folder.ok(&["add", "book", "course=num", "title=Second", "plan=1"]);
    let now = books("num");
    assert_eq!(
        (&now[0]["title"], &now[0]["plan"]),
        (&"Second".into(), &true.into())
    );
    assert_eq!(
        (&now[1]["id"], &now[1]["plan"]),
        (&first["id"], &false.into())
    );
    assert_eq!(now[1]["cited_by"], first["cited_by"]);
    let id = now[0]["id"].to_string();
    folder.ok(&["set", "book", &id, "course=later", "why=For later"]);
    assert_eq!(books("num").as_array().unwrap().len(), 1);
    assert_eq!(books("later").as_array().unwrap().len(), 2);
    for wrong in ["course=none", "level=easy", "title=", "position=first"] {
        folder.no(&["set", "book", &id, wrong]);
    }
    folder.no(&["add", "book", "title=Lost"]);
    folder.no(&["remove", "book", "999"]);
    folder.ok(&["set", "course", "later", "id=soon"]);
    assert_eq!(books("soon").as_array().unwrap().len(), 2);
    folder.ok(&["remove", "book", &id]);
    assert_eq!(books("soon").as_array().unwrap().len(), 1);
    folder.ok(&["remove", "course", "soon"]);
    assert_eq!(maths::books::load(&folder.store()).unwrap().len(), 1);
}
