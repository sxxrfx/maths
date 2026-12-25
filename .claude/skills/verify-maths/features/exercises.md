# Exercises

Exercises are set for a section and marked after checking.

## Sub-features

- `maths exercise add` with a difficulty.
- `maths exercise mark` unaided, hint, unsolved.
- The section's page shows each with its mark.

## How to get to it (user POV)

By command, from a tutor's thread. The section's page shows them.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run exercises
```

It is proven when `log.txt` has a ✓ before each of these:

- each has its mark

## Gotchas

- Setting an exercise again keeps its mark.
