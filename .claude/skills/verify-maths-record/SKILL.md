---
name: verify-maths-record
description: Checks with TLA+ that a finished session is recorded exactly once and that the order of what comes next is never lost, with the app and several tutors writing at the same moment and a kill at any step. Use when changing how maths.record is locked, read, written, backed up or restored, or what start, stop, discard, log, undo, first and its undo do.
---

# Verify how the record is changed

**The promise:** a finished session is in `maths.record` exactly once, and every turn of the agreed order is either waiting in its place or was used by one session. If it breaks, the user loses study time they did, or studies the wrong thing next, and does not notice.

The app and three tutor threads all change one file through `Store::change`. Tests try some orders of their steps. `MathsRecord.tla` is a model of those steps, and TLC tries every order of them within the bounds below.

## Does a change touch it?

| In the model | In the code |
|---|---|
| `Ask` | `Store::open` in `src/store.rs` |
| `TakeLock`, `GiveUp` | `lock` in `src/store.rs` |
| `ReadAndWork` | `Store::change` in `src/store.rs`, from the read under the lock to `check` |
| `BackUp` | `Store::back_up`, and `replace` with `unused`, in `src/store.rs` |
| `OpenNew`, `Write`, `Rename` | `put` and `save` in `src/store.rs` |
| `Answer` | the end of `Store::change`, where the lock is dropped, and the command's answer |
| `Start`, `Stop`, `Discard`, `Log`, `Undo`, `Enter` | `start`, `stop`, `write`, `log`, `undo`, `enter` and `reach` in `src/command.rs` |
| `Round`, `Take`, `First`, `Followed`, `Insert` | `round`, `without`, `take`, `first` and `give_back` in `src/plan.rs` |
| `CanGoBack`, `OfEach`, `NotFirst` | `moved`, `put_first`, `written` and `not_first` in `src/plan.rs` |

`confirmed.json` has the day on which the model was last compared with the code, and a sum of each function's text. `check.py same` names every function that is no longer the same and the part of the model to compare it with. Read both, change the model if they differ, and run the check. When they agree:

```
.claude/skills/verify-maths-record/check.py confirm
```

Never confirm only to make the line go away: it is what notices that a change removed the lock.

## Run

```
.claude/skills/verify-maths-record/check.py
```

About a minute, with Java 11 or later and `tla2tools` 1.7.4, which it expects at `~/.cache/tla/tla2tools-1.7.4.jar` or in `TLA_JAR`. `check.py same` runs only the first part below, `check.py model` the other two. `./check` runs each when something it reads has changed: the code for the first, the model for the others.

1. The functions in the table are the ones that the model describes.
2. Every promise holds, in nine scopes.
3. Ten copies, each without one thing the code does, break the promise that this thing keeps:

| Without | What it is | What breaks |
|---|---|---|
| `Locks` | the lock is taken before the file is read | a session disappears |
| `ReadsAgain` | the file is read again under the lock | a session disappears |
| `Renames` | a second file is written and renamed | a reader finds half a file |
| `DataFirst` | the bytes reach the disk before the new name | half a file after a power cut |
| `Guards` | a second session of a course on one day needs `--again` | one sitting is recorded twice |
| `Names` | stop, discard and undo can say which course they mean | they reach another course |
| `Follows` | `first` moves the places undo puts turns back to | undo changes the agreed order |
| `Fresh` | `first --undo` goes back only while no turn was used or given back since | a turn that was used comes back |
| `Stays` | starting a course leaves the order alone until the session is recorded | a session that was forgotten again has changed the order |
| `Unused` | a replaced record gets a name not used yet | a second restore overwrites it |

A copy that no longer breaks is a failure too: the check has gone blind.

## Read a failure

`check.py <name>` prints the shortest way to break that copy, one step on each line, and the file after each change. For a promise that breaks in the code as it is, `check.py code` prints the same. `/statechart` tells it in plain words and draws it.

Then do the same steps with the real program, one command for each writer, in a folder of its own (`MATHS_HOME`, `MATHS_TODAY`, `MATHS_OPEN=off`). If it happens, it is a bug: write it as a test, see it fail, and fix the code. If it does not, the model is wrong: correct the action in the table above. Never weaken a promise to make it pass.

`tests/core/disk.rs` stops the code itself at every step of saving, on a disk in memory, and `tests/app.rs` has many writers at once and kills on the real one. `tests/scenarios.txt` has the steps that this model found.

## What it covers

- Up to three writers, six commands in all, two kills or one power cut, a round of two or three courses, all on one day.
- After a kill, whoever asked looks at the record and asks again if it is not done.
- After a power cut or a restore only these hold: the file is whole, nothing is in it twice, no turn is lost. The last moment before a power cut can be missing.

## What it does not cover

- Two sessions of one course that both agents would call "the last one". `maths undo la` reaches the last session of `la`, whichever it is.
- `maths log` while the clock of that course runs counts as that sitting, and says so.
- `--again`, `log review` and another `--day` are a wish for one more session. Look before repeating them after a kill.
- One sitting logged by two agents on both sides of midnight.
- `maths order`, which starts a new round, and pausing or removing a course.
- Minutes, sections, exercises and the result of a check. `tests/scenarios.txt` covers those.
- Whether macOS keeps its own promises about locks, renames and `F_BARRIERFSYNC`.
