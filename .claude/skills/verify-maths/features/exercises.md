# Exercises

Exercises are set for a section and marked after checking.

## Sub-features

- `maths exercise add` with a difficulty.
- `maths exercise mark` unaided, hint, unsolved.
- The section's page shows each with its mark, and each opens its own page, where it can be marked by hand.

## How to get to it (user POV)

Tutors set and mark them by command. Press one on the section's page to see or mark it.

## How it is checked

`exercises` in `tests/app.rs`:

```
cargo test --test app -- exercises
```

## Gotchas

- Setting an exercise again keeps its mark.
