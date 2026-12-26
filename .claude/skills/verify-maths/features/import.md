# Bringing in the old record

The old app's file comes in once, whole.

## Sub-features

- `maths import <maths.db>`, `--replace` when there is a record already.
- Other files are refused and change nothing.

## How to get to it (user POV)

By command, or on the first opening.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run import
```

It is proven when `log.txt` has a ✓ before each of these:

- the plan is the old one again
- a refused file changes nothing

## Gotchas

- `tests/import.rs` compares every row. This drives only the command.
