# All courses

The whole path in phases, with the books that each course uses.

## Sub-features

- The courses being studied, the next one first, with cover and progress. Then the whole path in phases, and the totals last.
- Each course opens its page: what it is about, what it builds on and leads to, its books, lectures and notes.
- `maths courses`, `maths course <id>`.

## How to get to it (user POV)

Press `Courses`, or `maths show courses`.

## How it is checked

`all_courses` in `tests/app.rs`:

```
cargo test --test app -- all-courses
```

## Gotchas

- This is the one feature that is opened with a mouse click at a place, so that clicks are proven too.
