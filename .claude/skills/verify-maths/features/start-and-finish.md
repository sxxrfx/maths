# Studying a section

Start opens the tutor and the book at its page and runs the clock; Finish records the session.

## Sub-features

- Start, Finish, Stop here for now, Discard.
- When a session ends the page says its time and its section, with Undo, until the next one starts.
- `--minutes`, `--note`, `--finish`; `--quiet` opens nothing.
- A course without a link still starts. A second start is refused while one runs.
- A book that is gone is said, and the tutor still opens.
- Side by Side, on and off.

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
- a session that is discarded leaves the order as it was
- with the book gone it starts and says so
- and the tutor opens
- the windows go side by side from the start
- the menu switches it off
- and on again

## Gotchas

- With `MATHS_OPEN=off` nothing opens. The links go to `opened` in the data folder instead, a line each, book first.
- The fake book is a real file until the step that moves it away.
- Placing the two windows side by side needs the user's own windows. It is not proven here.
