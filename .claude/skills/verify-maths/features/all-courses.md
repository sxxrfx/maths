# All courses

The whole path in phases, with the books that each course uses.

## Sub-features

- Phases and courses, `Go to` for one that is studied.
- A course opens its books: title, level, who uses it.
- `maths courses`, `maths course <id>`.

## How to get to it (user POV)

`All courses` at the end of today's page, or `maths show courses`.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run all-courses
```

It is proven when `log.txt` has a ✓ before each of these:

- the command lists its books

## Gotchas

- This is the one feature that is opened with a mouse click at a place, so that clicks are proven too.
