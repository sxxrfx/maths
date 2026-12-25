//! The order of courses, sessions, checks and undo.

mod common;

use common::{Folder, contents};
use maths::today::Today;

#[test]
fn the_next_course_waits_for_as_long_as_it_takes() {
    let folder = Folder::new();
    for days in [0, 1, 30] {
        let today = Today::load(&folder.later(days));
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
    folder.set("clock", "1000 geo s21");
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

/// The steps the model in `.claude/skills/verify-maths-record` found.
#[test]
fn undo_returns_a_turn_to_its_place_among_the_others_after_one_was_put_first() {
    let folder = Folder::new();
    folder.ok(&["order", "geo", "num", "geo:tutor", "num:tutor"]);
    let left = |turns: usize| {
        let queue = folder.store().record.queue;
        assert_eq!(queue.len(), turns);
        let turns = queue.iter().map(|turn| [&*turn.subject, &*turn.kind]);
        turns.collect::<Vec<_>>().concat().join(" ")
    };
    folder.ok(&["log", "num", "50"]);
    folder.ok(&["log", "geo", "50"]);
    assert_eq!(left(2), "geo tutor num tutor");
    folder.ok(&["first", "num"]);
    folder.ok(&["undo"]);
    folder.ok(&["undo"]);
    assert_eq!(left(4), "num tutor geo study num study geo tutor");
}

#[test]
fn stop_discard_and_undo_reach_only_the_course_they_name() {
    let folder = Folder::new();
    folder.ok(&["log", "num", "50"]);
    folder.ok(&["start", "geo", "--quiet"]);
    let before = contents(&folder.file());
    for wrong in [
        ["stop", "num"],
        ["discard", "num"],
        ["undo", "geo"],
        ["undo", "review"],
    ] {
        let message = folder.no(&wrong);
        assert!(message.contains("Numbers"), "{message}");
        assert_eq!(contents(&folder.file()), before, "{wrong:?}");
    }
    folder.no(&["stop", "nothing"]);
    folder.ok(&["undo", "num"]);
    folder.ok(&["stop", "geo", "--finish"]);
    folder.ok(&["log", "review", "20"]);
    folder.ok(&["undo", "review"]);
    folder.ok(&["start", "geo", "--quiet"]);
    folder.ok(&["discard", "geo"]);
}

#[test]
fn whoever_asks_again_after_a_kill_hears_what_was_recorded() {
    let folder = Folder::new();
    folder.ok(&["start", "geo", "--quiet"]);
    folder.ok(&["stop", "--minutes", "40"]);
    let message = folder.no(&["stop", "--minutes", "40"]);
    assert!(message.contains("40 min of Géométrie"), "{message}");
    folder.ok(&["start", "num", "--quiet"]);
    let message = folder.ok(&["log", "num", "50"])["message"].to_string();
    assert!(message.contains("was running"), "{message}");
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
        let today = Today::load(&folder.later(days));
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
        maths::plan::target(&folder.store().record, maths::day::Day::parse(day).unwrap())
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
fn a_video_belongs_to_the_section_it_names() {
    let folder = Folder::new();
    let video = ["subject=num", "title=Halving", "url=https://example.org/h"];
    let add = |section| [&["add", "video"], &video[..], &[section]].concat();
    let video = folder.ok(&add("section=2.1"));
    let id = video["message"].as_str().unwrap();
    let id = id.trim_end_matches('.').rsplit(' ').next().unwrap();
    let number: i64 = id.parse().unwrap();
    let of = || {
        let mut record = folder.store().record;
        let video = record.videos.iter().find(|video| video.id == number);
        let section = video.unwrap().section;
        section.map(|section| record.section(section).unwrap().label.clone())
    };
    assert_eq!(of().as_deref(), Some("2.1"));
    folder.ok(&["set", "video", id, "section=1.2"]);
    assert_eq!(of().as_deref(), Some("1.2"));
    folder.ok(&["set", "video", id, "subject=geo", "section=geo/A"]);
    assert_eq!(of().as_deref(), Some("A"));
    folder.ok(&["set", "video", id, "section="]);
    assert_eq!(of(), None);
    folder.no(&["set", "video", id, "section=1.2"]);
    folder.no(&add("section=9.9"));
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
    assert_eq!(maths::books::load(&folder.store().record).unwrap().len(), 1);
}

#[test]
fn a_session_that_is_discarded_or_undone_leaves_the_order_as_it_was() {
    let folder = Folder::new();
    let before = contents(&folder.file());
    folder.ok(&["start", "num", "--quiet"]);
    assert_eq!(folder.turns(), ["num", "geo", "num", "geo"]);
    assert_eq!(folder.ok(&["today"])["next"]["kind"], "tutor");
    folder.ok(&["discard", "num"]);
    assert_eq!(contents(&folder.file()), before);
    folder.ok(&["start", "num", "--quiet"]);
    folder.ok(&["stop", "num"]);
    assert_eq!(folder.turns(), ["geo", "num", "geo", "num"]);
    folder.ok(&["undo", "num"]);
    assert_eq!(folder.turns(), ["geo", "num", "num", "geo"]);
}

#[test]
fn undo_takes_back_the_check_of_its_session() {
    let folder = Folder::new();
    folder.ok(&["log", "review", "20"]);
    folder.ok(&["unit", "done", "geo", "A"]);
    folder.ok(&["unit", "done", "geo", "B"]);
    let checked = |result: &str| {
        let before = contents(&folder.file());
        folder.ok(&["start", "geo", "--quiet"]);
        folder.ok(&["stop", "geo", result, "--score", "4/5"]);
        let after = contents(&folder.file());
        assert_ne!(after.exams, before.exams);
        folder.ok(&["undo", "geo"]);
        let undone = contents(&folder.file());
        assert_eq!(undone.exams, before.exams);
        assert_eq!(undone.subjects, before.subjects);
        assert_eq!(undone.courses, before.courses);
        after
    };
    // Nobody wrote this check down before.
    checked("--failed");
    folder.ok(&["set", "course", "later", "subject=geo", "status=next"]);
    let after = checked("--passed");
    let geo = after.subjects.iter().find(|row| row.id == "geo").unwrap();
    assert_eq!(geo.status, "done");
    // It failed before.
    folder.ok(&["check", "geo", "failed", "--score", "1/5"]);
    checked("--passed");
}

#[test]
fn a_final_assessment_finishes_its_course_however_it_is_named() {
    let folder = Folder::new();
    folder.ok(&["add", "exam", "subject=geo", "title=Final", "kind=final"]);
    folder.ok(&["check", "3", "passed", "--score", "5/5"]);
    assert_eq!(folder.ok(&["subject", "geo"])["status"], "done");
}

#[test]
fn a_course_without_sections_has_nothing_to_check() {
    let folder = Folder::new();
    folder.ok(&["add", "subject", "id=topo", "name=Topology"]);
    let message = folder.no(&["check", "topo", "passed"]);
    assert!(message.contains("no sections"), "{message}");
    folder.ok(&["start", "topo", "--quiet"]);
    folder.no(&["stop", "topo", "--passed"]);
    folder.ok(&["stop", "topo"]);
}

#[test]
fn a_course_that_is_not_studied_has_no_place_in_the_order() {
    let folder = Folder::new();
    folder.ok(&["set", "subject", "geo", "status=queued"]);
    let before = contents(&folder.file());
    for words in [&["first", "geo"][..], &["order", "geo", "num"]] {
        let message = folder.no(words);
        assert!(message.contains("status=active"), "{message}");
        assert_eq!(contents(&folder.file()), before);
    }
}

#[test]
fn a_mistyped_word_does_not_change_a_video() {
    let folder = Folder::new();
    let before = contents(&folder.file());
    folder.no(&["video", "dne", "3"]);
    assert_eq!(contents(&folder.file()), before);
}

#[test]
fn a_section_is_done_on_the_day_of_its_session() {
    let folder = Folder::new();
    folder.ok(&["log", "geo", "30", "--finish", "--day", "2026-12-01"]);
    let page = folder.ok(&["subject", "geo"]);
    assert_eq!(page["sections"][0]["done_on"], "2026-12-01");
}

#[test]
fn the_checks_of_the_chapters_come_before_the_final_assessment() {
    let folder = Folder::new();
    let today = Today::load(&folder.store());
    let num = today.subjects.iter().find(|row| row.id == "num").unwrap();
    let titles: Vec<_> = (0..5)
        .map(|ahead| num.step(today.date, ahead))
        .map(|step| format!("{step:?}"))
        .collect();
    let chapters = num.chapters();
    let check = |at: usize| format!("Check({:?})", chapters[at].0);
    assert_eq!(titles[2..], [check(0), check(1), "Final".into()]);
}

#[test]
fn only_web_pages_threads_and_books_are_opened() {
    let folder = Folder::new();
    let script = folder.0.join("book.command");
    std::fs::write(&script, "").unwrap();
    let script = format!("file={}", script.display());
    let app = "/System/Applications/Calculator.app";
    let before = contents(&folder.file());
    for (kind, key, field) in [
        ("video", "3", format!("url={app}")),
        ("video", "3", format!("url=file://{app}")),
        ("subject", "geo", format!("file=file://{app}")),
        ("subject", "geo", script),
    ] {
        folder.no(&["set", kind, key, &field]);
    }
    assert_eq!(contents(&folder.file()), before);
}

#[test]
fn what_is_being_studied_cannot_be_taken_away() {
    let folder = Folder::new();
    folder.ok(&["start", "num", "--quiet"]);
    let before = contents(&folder.file());
    for words in [
        &["remove", "section", "num/1.2"][..],
        &["set", "section", "num/1.2", "subject=geo"],
        &["remove", "subject", "num", "--again"],
    ] {
        let message = folder.no(words);
        assert!(message.contains("maths stop"), "{message}");
        assert_eq!(contents(&folder.file()), before);
    }
    folder.ok(&["stop", "num"]);
    folder.ok(&["remove", "section", "num/1.2"]);
}

#[test]
fn an_id_is_one_word() {
    let folder = Folder::new();
    for id in ["real analysis", "real/analysis", "real:tutor", ""] {
        folder.no(&["add", "subject", &format!("id={id}"), "name=Real Analysis"]);
    }
    folder.ok(&["add", "subject", "id=real-analysis", "name=Real Analysis"]);
}

#[test]
fn undo_leaves_an_order_agreed_since_then_alone() {
    let folder = Folder::new();
    folder.ok(&["order", "num", "geo"]);
    folder.ok(&["log", "num", "30"]);
    folder.ok(&["order", "geo", "num"]);
    folder.ok(&["undo", "num"]);
    assert_eq!(folder.turns(), ["geo", "num", "geo", "num"]);
}

#[test]
fn undo_returns_the_turn_of_a_session_from_the_old_app() {
    let folder = Folder::new();
    folder.ok(&["undo", "review"]);
    folder.ok(&["undo", "num"]);
    assert_eq!(folder.turns(), ["num", "geo", "num", "num"]);
}

#[test]
fn a_setting_takes_only_what_it_understands() {
    let folder = Folder::new();
    let value = |key| folder.ok(&["setting", key])["value"].clone();
    assert_eq!(value("side-by-side"), "on");
    folder.ok(&["setting", "side-by-side", "off"]);
    assert_eq!(value("side-by-side"), "off");
    folder.ok(&["setting", "side-by-side", "on"]);
    assert_eq!(value("side-by-side"), "on");
    folder.ok(&["setting", "remind", "8:05"]);
    assert_eq!(value("remind"), "08:05");
    let before = contents(&folder.file());
    for (key, wrong) in [
        ("menu-bar", "no"),
        ("side-by-side", "no"),
        ("remind", "7pm"),
        ("remind", "25:99"),
        ("remind", "8"),
    ] {
        folder.no(&["setting", key, wrong]);
    }
    assert_eq!(contents(&folder.file()), before);
}

#[test]
fn an_option_that_would_do_nothing_is_refused() {
    let folder = Folder::new();
    folder.ok(&[
        "exercise",
        "add",
        "geo",
        "A",
        "1",
        "--difficulty",
        "routine",
    ]);
    folder.ok(&["start", "geo", "--quiet"]);
    let before = contents(&folder.file());
    let mark = ["exercise", "mark", "geo", "A", "1", "unaided"];
    folder.no(&[&mark[..], &["--difficulty", "hard"]].concat());
    folder.no(&["stop", "geo", "--score", "4/5"]);
    folder.no(&["log", "review", "20", "--finish"]);
    folder.no(&["log", "review", "20", "--kind", "tutor"]);
    assert_eq!(contents(&folder.file()), before);
}
