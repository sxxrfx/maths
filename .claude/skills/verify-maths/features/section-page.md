# A section

A section's page says what it needs, what it opens, its page in the book and its exercises.

## Sub-features

- Exercises are grouped as routine, medium and hard, and the next one is yellow.
- `maths unit done|todo` closes and reopens it.
- The course's count follows.

## How to get to it (user POV)

Press a section on a course's page, or `maths show num/1.2`.

## How it is checked

`section_page` in `tests/app.rs`:

```
cargo test --test app -- section-page
```

## Gotchas

- `maths subject num 1.2` prints no word for done. Ask with `--json`.
