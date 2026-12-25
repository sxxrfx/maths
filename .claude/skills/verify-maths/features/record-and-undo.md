# Recording by hand, and undo

A session the app did not run is recorded by a command, and the last one can be taken back.

## Sub-features

- `maths log <subject|review> <minutes>` with `--finish`, `--kind tutor`, `--day`, `--note`.
- A second session of a course on one day needs `--again`.
- `maths undo [subject]` takes back the session, its finished section, the result of its check and its turn. The page has Undo.

## How to get to it (user POV)

By command; Undo is on today's page once something is recorded today.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run record-and-undo
```

It is proven when `log.txt` has a ✓ before each of these:

- the plan moved on
- undo puts everything back
- two undos take back two sessions
- a note can be any word

## Gotchas

- Undo with a course's name is refused when the last session is of another course.
