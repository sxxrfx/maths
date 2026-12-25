# Studying a section

Start opens the tutor and the book at its page and runs the clock; Finish records the session.

## Sub-features

- Start, Finish, Stop here for now, Discard.
- `--minutes`, `--note`, `--finish`; `--quiet` opens nothing.
- A course without a link still starts. A second start is refused while one runs.

## How to get to it (user POV)

Start on today's page, or `maths start [subject]`, then `maths stop [subject] --finish`.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run start-and-finish
```

It is proven when `log.txt` has a ✓ before each of these:

- it opened the tutor, and the book at the section's page
- the tutor's thread
- the book at page 9
- one session more, of 50 minutes
- the section is done
- a course with nothing to open starts too

## Gotchas

- With `MATHS_OPEN=off` nothing opens. The links go to `opened` in the data folder instead, a line each, book first.
- The fake book is a real file, because a missing one is refused before anything is opened.
- Placing the two windows side by side needs the user's own windows. It is not proven here.
