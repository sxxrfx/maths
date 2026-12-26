# What was checked

Commit 7a9b6ac, the release build, on 27 December 2026. Every feature that a user can reach has a page in `.claude/skills/verify-maths/features/` that says how it is driven and what proves it.

## Every feature, in the real app

`verify.py run` opened `dist/Maths.app` outside of the screen, on an invented plan in a folder of its own, pressed its controls through macOS's accessibility, sent it keys, clicks and the wheel, and ran its commands. The logs and pictures of the run are in `target/verify/20261227-004212/`, which git ignores.

An earlier run showed the app's menu above the user's browser, because macOS draws an open menu over everything. So an app that is tried out builds its menu and never shows it. While this run went on, the list of windows was read 1,017 times, about eight times a second: Maths was on a screen 0 times.

| Feature | | What was kept |
|---|---|---|
| [open-and-close](../.claude/skills/verify-maths/features/open-and-close.md) | proven | 7 checks |
| [first-open](../.claude/skills/verify-maths/features/first-open.md) | proven | 7 checks, 2 pictures |
| [next-section](../.claude/skills/verify-maths/features/next-section.md) | proven | 7 checks, 1 picture |
| [start-and-finish](../.claude/skills/verify-maths/features/start-and-finish.md) | proven | 25 checks, 3 pictures |
| [do-another-first](../.claude/skills/verify-maths/features/do-another-first.md) | proven | 6 checks, 1 picture |
| [record-and-undo](../.claude/skills/verify-maths/features/record-and-undo.md) | proven | 4 checks |
| [course-page](../.claude/skills/verify-maths/features/course-page.md) | proven | 12 checks, 2 pictures |
| [section-page](../.claude/skills/verify-maths/features/section-page.md) | proven | 6 checks, 2 pictures |
| [exercises](../.claude/skills/verify-maths/features/exercises.md) | proven | 3 checks, 2 pictures |
| [charts](../.claude/skills/verify-maths/features/charts.md) | proven | 10 checks, 3 pictures |
| [skills](../.claude/skills/verify-maths/features/skills.md) | proven | 3 checks, 1 picture |
| [checks](../.claude/skills/verify-maths/features/checks.md) | proven | 11 checks, 2 pictures |
| [videos](../.claude/skills/verify-maths/features/videos.md) | proven | 5 checks, 1 picture |
| [all-courses](../.claude/skills/verify-maths/features/all-courses.md) | proven | 8 checks, 1 picture |
| [study-days](../.claude/skills/verify-maths/features/study-days.md) | proven | 8 checks, 1 picture |
| [reminder](../.claude/skills/verify-maths/features/reminder.md) | proven | 10 checks |
| [menu-bar](../.claude/skills/verify-maths/features/menu-bar.md) | proven | 9 checks |
| [open-at-login](../.claude/skills/verify-maths/features/open-at-login.md) | proven | 3 checks |
| [copies](../.claude/skills/verify-maths/features/copies.md) | proven | 7 checks, 2 pictures |
| [import](../.claude/skills/verify-maths/features/import.md) | proven | 2 checks |
| [change-anything](../.claude/skills/verify-maths/features/change-anything.md) | proven | 7 checks, 1 picture |
| [keys-and-voiceover](../.claude/skills/verify-maths/features/keys-and-voiceover.md) | proven | 6 checks, 3 pictures |
| [light-dark-and-tall](../.claude/skills/verify-maths/features/light-dark-and-tall.md) | proven | 9 checks, 5 pictures |
| [live-update](../.claude/skills/verify-maths/features/live-update.md) | proven | 5 checks, 2 pictures |
| [agents](../.claude/skills/verify-maths/features/agents.md) | proven | 9 checks, 1 picture |
| [answers-for-programs](../.claude/skills/verify-maths/features/answers-for-programs.md) | proven | 12 checks |

Not proven here, because it needs the user's own screen, pointer or settings:

- a click on the square in the menu bar
- the banner of a reminder, and macOS asking whether Maths may send them. A stand-in for macOS got the right reminders
- a real login. macOS has the installed app on its list, and a start with the word that macOS sends at login put the square there and no page
- the tutor and the book side by side
- Show Study Data in Finder
- that the keyboard is on the page when a person opens it, and the highlight under the pointer

## The promise

A finished session is recorded exactly once, and the order of what comes next is never lost, with the app and several tutors writing at the same moment and a kill at any step.

`MathsRecord.tla` in `.claude/skills/verify-maths-record/` is a model of the steps that the code takes. TLC tried every order of them: up to three writers, six commands in all, two kills or one power cut, on one day. Every promise held in all seven scopes, 1.7 million states. Nine copies, each without one thing the code does, broke the promise that this thing keeps.

The model is not the code. `check.py` says so when one of the 22 functions it describes has changed since the two were compared. `tests/safety.rs` tries the real files: twelve writers at once, sixty kills while saving, and every single bit of the file turned over.

Making the model found three faults: two restores in one second lost a record, a tutor's `stop` or `undo` could reach another tutor's session, and undo could put a turn back in the wrong place. All three are fixed.

## Two reviewers

An Opus and a Fable each got the code and what it is for, and no opinion. A finding counted if a command showed it. They made 28, some of them the same. Each was run again here, and those that were right have a test that failed before the fix.

| Fault | Now |
|---|---|
| Damage to the first line of the file went unnoticed | It is noticed, and a copy is offered |
| Undo took back the session and left the result of its check | Both go |
| Starting a course moved it to the front, also when it was discarded | The order changes when a session is recorded |
| Undo after a new order brought back a turn of the old one | The new order stays |
| Undo of a session from the old app did not return its turn | It does |
| Removing the section being studied lost the running session | It is refused until the session has stopped |
| A missing book kept the tutor from opening, and the answer said the start had failed | The tutor opens, and the answer says what is missing |
| A link in the study data could start any program | Only web pages, tutor threads and books are opened |
| Side by Side could not be switched off | It can |
| A final assessment recorded by its number did not finish the course | It does |
| A course without sections could be finished | It is refused |
| A section finished with `--day` got today's date | It gets that day |
| The forecast named the final assessment before the chapter checks | The checks come first |
| Mistyped words, settings, ids and options were taken or ignored | They are refused, with what is allowed |
| `-h` or `--json` as a note was taken for an option | It is the note |
| `maths screenshot page.png` saved nowhere | It saves in the folder it was given in |
| Two sections with one name in two books had one control name | Each names its course |

One is left as it is, on purpose: a course that has no turn left in this round can be studied, and the order does not change. `docs/DECISIONS.md` says why.

## The numbers

`docs/BUDGET.md` has each with its limits, how it was measured and how much it varied.
