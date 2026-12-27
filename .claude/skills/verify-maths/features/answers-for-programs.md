# Answers for programs

Every command answers in JSON with `--json`, also when it refuses.

## Sub-features

- Reading commands give an object or a list.
- A refusal has `ok: false`, `message` and exit code 1.
- Unknown words are refused.

## How to get to it (user POV)

By command.

## How it is checked

`answers_for_programs` in `tests/app.rs`:

```
cargo test --test app -- answers-for-programs
```

## Gotchas

- `maths open` writes to `opened` when `MATHS_OPEN=off`.
