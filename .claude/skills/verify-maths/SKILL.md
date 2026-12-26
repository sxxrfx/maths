---
name: verify-maths
description: Drives the real Maths app and its command line on an invented plan, hidden and without the user's data, and keeps a picture or an output for every feature. Use after a change to anything a user can see or type, before saying that it works.
---

# Verify Maths

`verify.py` opens `dist/Maths.app`, uses it as a person does, through the accessibility tree with `cua-driver` and through `maths`, and checks what it sees. The invented plan is `tests/common/old.sql`: Géométrie comes next, then Numbers.

The features are in [features/README.md](features/README.md), one file each. Read the file of a feature before you drive or change it.

## Launch

```
mission heavy -- nice -n 10 app/build.sh
```

Always the release build. It loads Apple's frameworks when they are needed, and the debug build used in tests has them from the start, so a missing one shows only here.

Each feature gets a new data folder in `$TMPDIR/mv`, the invented plan and an app of its own. The app is ready when its socket answers, which `verify.py` waits for.

These keep the user's things out of it, and `verify.py` sets all of them:

| Variable | What it does |
|---|---|
| `MATHS_HOME` | the data folder; keep the path short, the socket is in it |
| `MATHS_TODAY` | the day, 2026-12-25 unless a check moves it |
| `MATHS_OPEN=off` | nothing of the app is on the screen: its page stands outside of it, and its menu and its square are not shown. Tutors, books and videos are written to `opened` in the data folder and not opened, and macOS is not told of reminders |

## Doctor

```
.claude/skills/verify-maths/verify.py doctor
```

Read only. It checks that the build is there and newer than the source, that `cua-driver` answers, that no app of an earlier run is open, and that the screen is unlocked. Behind a locked screen macOS hides what is in every window, so nothing can be driven.

## Drive

```
.claude/skills/verify-maths/verify.py run                  # everything, about three minutes
.claude/skills/verify-maths/verify.py run reminder videos  # some
```

Run one at a time: macOS opens an app only once, and two runs would share the scratch folder.

By hand, with the three variables set:

```
maths show num              # open the page
maths state                 # its text and controls, as JSON
maths press "Start"         # press a control by its name
maths drive get_window_state '{}' | jq -r .tree_markdown
```

Without `jq`, `get_window_state` prints a whole picture as text.

## Evidence

In `target/verify/<time>/<feature>/`: `log.txt` with every command, what it said and every check, and pictures of the window, which the app draws itself, since macOS draws none that is outside every screen. `results.json` beside them has the commit and the result of each feature.

A feature is proven when its checks passed on the release build and you have looked at its pictures. A passed test or a clean build proves nothing here.

Not proven by this, because it needs the user's own screen, pointer or settings:

- a click on the square in the menu bar
- the banner of a reminder, and macOS asking whether Maths may send them
- opening at login
- the tutor's thread and the book side by side
- Show Study Data in Finder
- that the window has the keyboard when a person opens it, and the highlight under the pointer

## Cleanup

`run` quits every app it opened and deletes the scratch folder, also after a failure. After a run that was stopped:

```
.claude/skills/verify-maths/verify.py cleanup
```

The evidence stays. `cargo clean` deletes it.

## Helpers

- `verify.py list` names the features.
- `reminder_stand_in.m` answers in place of macOS's notifications. The `reminder` check builds it with `clang` and loads it into the helper. If it cannot take over every call it ends the program, so that no question reaches the user.

## A new feature

Add a function with `@feature("name")` to `verify.py`, a file with the same name to `features/` and a line to its README. Make it fail once on a copy without the feature.
