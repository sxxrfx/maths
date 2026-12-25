# Checks

A chapter's check opens three days after its last section, and the placement test has a result.

## Sub-features

- The check comes before the next section once it opens.
- Passed or not passed, with a score.
- `maths check <subject|number> passed|failed`.

## How to get to it (user POV)

It appears as what is next. Passed and Not passed are on the page after Start.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run checks
```

It is proven when `log.txt` has a ✓ before each of these:

- the check waits three days
- on the third day it comes first
- undo takes the result back with its session
- the result is kept
- the placement test has its result
- a passed final assessment finishes the course

## Gotchas

- Days pass with `t.day`, which sets `MATHS_TODAY`. Quit first if the app is open: it keeps the day it was started with.
