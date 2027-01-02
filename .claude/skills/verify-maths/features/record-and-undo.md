# Recording by hand, and undo

A session the app did not run is recorded by a command, and the last one can be taken back.

## Sub-features

- `maths log <subject|review> <minutes>` with `--finish`, `--kind tutor`, `--day`, `--note`.
- A second session of a course on one day needs `--again`.
- `maths undo [subject]` takes back the session, its finished section, the result of its check and its turn. The page has Undo.
- Beside Undo stands the other way to end that session: Mark as not done, Mark as done, Mark as passed or Mark as not passed. It keeps the minutes.

## How to get to it (user POV)

By command; Undo is on today's page once something is recorded today.

## How it is checked

`record_and_undo` in `tests/app.rs`:

```
cargo test --test app -- record-and-undo
```

## Gotchas

- Undo with a course's name is refused when the last session is of another course.
