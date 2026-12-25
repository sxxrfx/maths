# Decisions

**Essence.** Open it, see the one thing to do next, do it, close it.

What the user does most: look at what is next, start it (tutor thread, book at the right page), say it is done, and now and then look back at how far a subject has come. The tutor threads do the rest through the command line: record a session, set and mark exercises, set skill levels.

## The plan is a queue, not a calendar

The old app tied each course to a date. Miss a day and that course was gone, so it grew skip, move, push, catch-up, shift and ramp commands to repair the plan, and still opened on four red "Missed" days with an empty page. Here the agreed order is a list. The first thing in it waits until it is done. Doing something else first takes that course's next turn out of the list and leaves the rest in order. Nothing can be missed, so nothing needs repairing.

Study days, blocks a day and easing in only decide how many squares the day has and whether to remind.

## Kept and cut

Kept: the order, the record, sections, exercises and their marks, tutor skill levels, chapter checks a few days after a chapter ends, videos, the 42 courses and 490 books, tutor thread links, the book opening at its page, one morning reminder.

Cut: ten layouts, two themes, five book views, the calendar, week grid, streaks and hour targets, homework dates, review tests every third chapter (the chapter check covers the subject so far), the settings window, notifications about tests, `progress.md`, the web site and demo tooling. Rows from old tables with no use here are kept word for word in the `retired` table.

## Rust, and AppKit drawn directly

The same small job (open the store, read 133 rows, print JSON; 80 runs, interleaved): Rust 3.7 ms, Swift 4.9 ms. Swift's binary was smaller (54 KB against 337 KB), but its tests do not run with the Command Line Tools on this Mac, and the core has to be tested. The old app was SwiftUI over a separate command: 30 MB of memory closed, 60 MB open.

One crate, one library, two programs: `maths` (command line) and the menu bar app. Dependencies: `rusqlite` using the SQLite that macOS ships, `serde_json`, and the `objc2` bindings to Apple's frameworks.

## How the old version was measured (25 December 2026)

| | Old | How |
|---|---|---|
| Installed size | 14.4 MB | `du -sk` of the app (9,356 KB) plus the `maths` command (5,099,376 bytes), in millions of bytes |
| Memory in use | 30 MB | `footprint` of the app running since login, panel closed |
| Memory, panel open | 60 MB | peak footprint of the same process, `vmmap --summary` |
| Start time | 327 ms | process start to the first drawing of today's page, on a copy of the data, median of 5 |
| Command line answer | 17 ms | `maths today`, median of 40 |
| Study data on disk | 504 KB | `maths.db` |
| Lines of code | 22,465 | from the audit |
