# Answers for programs

Every command answers in JSON with `--json`, also when it refuses.

## Sub-features

- Reading commands give an object or a list.
- A refusal has `ok: false`, `message` and exit code 1.
- Unknown words are refused.

## How to get to it (user POV)

By command.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run answers-for-programs
```

It is proven when `log.txt` has a ✓ before each of these:

- is JSON
- a refusal is JSON too, and fails
- open takes a section

## Gotchas

- `maths open` writes to `opened` when `MATHS_OPEN=off`.
