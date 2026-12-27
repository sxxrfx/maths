# Changing the plan

Everything in the plan can be added, changed and removed by command.

## Sub-features

- `maths add|set|remove <kind>`; `maths help edit` lists the fields.
- The open page follows.
- Wrong fields and unknown sections are refused and change nothing.
- What is being studied cannot be removed.
- A course's book is a PDF or a web page, never a program.

## How to get to it (user POV)

By command.

## How it is checked

`change_anything` in `tests/app.rs`:

```
cargo test --test app -- change-anything
```

## Gotchas

- Removing a course that has sessions needs `--again`.
