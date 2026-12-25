# Skills

A course's page shows the tutor's levels, 0 to 5.

## Sub-features

- `maths skill set <subject> <skill> <0-5>`.
- A level outside 0 to 5 is refused.

## How to get to it (user POV)

On the course's page.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run skills
```

It is proven when `log.txt` has a ✓ before each of these:

- the refused level changed nothing

## Gotchas

- Names can have spaces, so quote them.
