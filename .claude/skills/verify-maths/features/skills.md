# Skills

A course's page shows the tutor's levels, 0 to 5.

## Sub-features

- `maths skill set <subject> <skill> <0-5>`.
- A level outside 0 to 5 is refused.

## How to get to it (user POV)

On the course's page.

## How it is checked

`skills` in `tests/app.rs`:

```
cargo test --test app -- skills
```

## Gotchas

- Names can have spaces, so quote them.
