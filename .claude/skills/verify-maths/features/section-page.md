# A section

A section's page says what it needs, what it opens, its page in the book and its exercises.

## Sub-features

- `maths unit done|todo` closes and reopens it.
- The course's count follows.

## How to get to it (user POV)

Press a section on a course's page, or `maths show num/1.2`.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run section-page
```

It is proven when `log.txt` has a ✓ before each of these:

- its course counts it
- and not any more

## Gotchas

- `maths subject num 1.2` prints no word for done. Ask with `--json`.
