---
name: verify-maths
description: Drives the real Maths app and its command line on an invented plan, hidden and without the user's data, feature by feature, and keeps a picture of each. Use after a change to anything a user can see or type, before saying that it works.
---

# Verify Maths

`tests/app.rs` opens the app where nobody sees it, uses it as a person does, with keys, clicks and the wheel, and through `maths`, and checks what it says and draws. The invented plan is in `tests/plan`: Géométrie comes next, then Numbers.

The features are in [features/README.md](features/README.md), one file each. Read the file of a feature before you drive or change it.

## Run

```
./check                                                    # all that a change could have broken
cargo test --test app                                      # every feature, in one app
cargo test --test app -- reminder videos                   # some
cargo test --test app -- charts --keep target/tmp/pictures # and a picture of the page as each left it
```

Look at the picture when the look of a page changed. A passed test says nothing about looks.

The screen can be locked, and nothing of the user's is touched. The test sets these, and so does whoever tries something by hand:

| Variable | What it does |
|---|---|
| `MATHS_HOME` | the data folder; keep the path short, the socket is in it |
| `MATHS_TODAY` | the day, 2026-12-25 in the tests |
| `MATHS_OPEN=off` | nothing of the app is on the screen: its page stands outside of it, and its menu and its square are not shown. Tutors, books and videos are written to `opened` in the data folder and not opened, and macOS is not told of reminders |

By hand, with the three set:

```
maths show num              # open the page
maths state                 # its text and controls, as JSON
maths press "Start"         # press a control by its name
maths screenshot page.png   # what it looks like
```

## Not proven by this

It needs the user's own screen, pointer or settings:

- a click on the square in the menu bar
- the banner of a reminder, and macOS asking whether Maths may send them
- a real login
- the tutor's thread and the book side by side
- Show Study Data in Finder
- VoiceOver reading a page aloud; that every control and text has a name is checked
- that the window has the keyboard when a person opens it, and the highlight under the pointer

The clock on an open page moves every 20 seconds. Nothing waits for that.

## A new feature

Add a function to `FEATURES` in `tests/app.rs`, a file with the same name to `features/` and a line to its README. What needs no app, such as a rule about the order or a date, belongs in `tests/scenarios.txt` or `tests/core`, where it takes a thousandth of the time. Make the test fail once on a copy without the feature.
