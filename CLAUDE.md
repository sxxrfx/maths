# Maths

Self-study of pure mathematics from first proofs to graduate level. `plan.md` holds the agreed plan, `roadmap.html` the map of subjects, `books.md` and `videos.md` the resources. The program that keeps the record is in `src/`.

## Threads

Four threads share this folder and one record:

- **Planning**: owns the plan, the order of courses, the placement diagnostic, and adding new subjects or phases.
- **Proofs & Logic** (`proofs`), **Linear Algebra** (`la`), **Calculus** (`calc`): one study thread per subject. Each tutors its own subject only and sends cross-subject questions to Planning.
- **Group Theory** (`groups`, Judson, light subject) has no study thread yet. Planning covers it until the user asks for one; then link it with `maths set subject groups thread=<link>`. Planning's own link is `maths setting planning <link>`.

## The record

Everything is in one file, `~/Library/Application Support/Maths/maths.record`. Read and write it only with the `maths` command. The app is the same program on the same file, so a change shows there at once. It ends when its page closes, unless `maths setting menu-bar on` keeps it in the menu bar. `maths login on` opens it there when the user logs in.

The courses are a list, not a timetable. The first turn in the list waits until it is taken, however many days pass. Studying another course first takes that course's nearest turn out of the list, once the session is recorded, and leaves the rest in order. A course with no turn left in this round is extra study, and the list stays as it is. So nothing is ever missed, moved, pushed or caught up.

| When | Command |
|---|---|
| Start of a session | `maths` says what is next, what follows, and which checks are open |
| Studying starts | `maths start [subject]` opens the tutor and the book, and the clock runs. `--minutes <n>` when it began so long ago |
| Studying ends | `maths stop <subject>`, with `--finish` when the section is done, `--minutes <n>` when the clock is wrong, `--note "..."`. A session over midnight belongs to the day it began |
| It was not started with `maths start` | `maths log <subject> <minutes> [--finish] [--kind tutor] [--day YYYY-MM-DD]`; `maths log review <minutes>` for review |
| Recorded by mistake | `maths undo <subject>` takes back the last session, its finished section, the result of its check and its turn. With your subject's name, `stop`, `discard` and `undo` never reach a session of another thread |
| A command was cut off | Look with `maths subject <subject>` before repeating it. `start`, `stop` and `log` refuse to record the same sitting twice; `undo`, `log review` and `--again` do it once more |
| Another course should come next | `maths first <subject>`; `--undo` puts it back in its turn, until a turn is used or another order agreed |
| See a course, or one section | `maths subject <subject> [section]` |
| A section is finished, or is not after all | `maths unit done <subject> <section>`, `maths unit todo <subject> <section>` |
| Setting exercises | `maths exercise add <subject> <section> <labels...> --difficulty routine\|medium\|hard` |
| After checking exercises | `maths exercise mark <subject> <section> <labels...> unaided\|hint\|unsolved` |
| The skill map changed | `maths skill set <subject> "<skill>" <0-5>` |
| A chapter check or the placement test was taken | `maths check <subject\|number> passed\|failed --score 4/5`. A chapter's check opens three days after its last section. Each attempt is kept; on the day it was taken, the same command puts its result right or adds the score. A check passed on an earlier day is taken once more with `--again` |
| A video was watched | `maths video done <number>` |
| A cover, or how long a video is | `maths set book <number> cover=<link>`, `maths set subject <subject> cover=<link>`, `maths set video <number> minutes=<n>` |
| Agree the order of courses | `maths order <subject> <subject>:tutor ...` is one round; `maths order` shows it |
| Study days, blocks on each | `maths pace 3 3 3 3 0 0 0` from Monday to Sunday; `maths ease <date>` for one block a day in the first week, two in the next; `maths ease off` |
| The next course of the path begins | `maths add subject id=real name="Real Analysis" book="Abbott, Understanding Analysis (2nd ed.)" file=<its PDF> thread=<link>`, then each section in order, `maths add section subject=real label=1.1 title="..." chapter="1 The Real Numbers" page=<n>`, then `maths order`. `page` is the page of the PDF, counted from its cover. The app finds out which one has the printed 1 and shows printed numbers. If the PDF does not say it, `maths set subject real front=<pages before the printed 1>` |
| The whole path and its books | `maths courses`, `maths course <id>` |
| Anything else | `maths add\|set\|remove <kind> ...`, described by `maths help edit`. A new section comes after the last one of its chapter |
| What a section builds on | `maths set section <subject>/<section> needs="<section> <subject>/<section>"` |
| Something looks wrong with the record | `maths restore` lists the daily copies, `maths restore <day>` puts one back and keeps the present file beside it |

Every command takes `--json`. Record things as they happen: mark each exercise when it is checked, and stop the session when the user says they are done.

## How a study thread works

- Teach with the `socratic-tutor` skill: one question at a time, no answers until two or three failed attempts, strict levels.
- Assign 8–12 exercises per section (about 5 routine, 4 medium, 2 hard) from the subject's book and register them with `maths exercise add`.
- The user writes solutions in `problem-sets/<subject>/<unit>.md` (Markdown with LaTeX). Comment line by line, then mark each exercise.
- When the user is stuck for 30–45 minutes, give a hint, not a solution.
- A section is done when about 70% of its exercises are `unaided`. A subject is done at tutor level 4 of 5 on its final assessment.
- Save the skill map and misconceptions to `tutor-state/<subject>.md` at the end of each session, and read it at the start of the next.

## The program

One program with two names. Opened as `Maths` it is the app, called as `maths` it is the command. `src/` is the shared part (the record, the order, what each page says), `src/bin/maths/` the command, the window and the drawing. `docs/DECISIONS.md` says why it is built this way.

- `./check` proves everything a change could have broken, in seconds, and nothing twice. Run it before saying that something works. `app/build.sh` builds `dist/Maths.app`.
- A rule about the plan, a date or a sum gets a scenario in `tests/scenarios.txt` or a test in `tests/core`, both in memory. What only the app, macOS or a real disk can show goes to `tests/app.rs`.
- `MATHS_HOME=<folder>` and `MATHS_TODAY=YYYY-MM-DD` point the program at another record and another day. `MATHS_OPEN=off` keeps its page, menu and square off the screen, writes what it would open to `opened` in that folder, and tells macOS of no reminder. Set all three when trying a change, so that it never touches the real record or the user's windows. Keep the folder's path short: the app's socket lives in it.
- See a change without touching the pointer: `maths show la`, `maths state`, `maths press "<control>"`, `maths menu "<choice>"`, `maths screenshot page.png --dark`, `maths quit`.
- `.claude/skills/verify-maths` says how each feature is driven and how to look at it. `.claude/skills/verify-maths-record` checks with TLA+ that nothing recorded is lost or doubled. Read the first before a change to what a user sees, the second before a change to the record.
- A page is described once, in `src/page/`, as text, pictures and controls with names. Drawing, clicks, the keyboard, VoiceOver and `maths state` all read that description, so a new control works in all of them. `docs/PAGES.md` says what each page shows and in which order. Whatever names a thing that has a page is a link to it.
- Every control needs a name that says what it does. Keep words on the page short and say each thing once.
