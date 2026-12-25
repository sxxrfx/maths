# Doing another course first

Another course can come next, and the rest keep their order.

## Sub-features

- `Do … first` beside each later turn.
- `maths first <subject>`.
- `maths order` shows the round and what is left of it, and agrees a new one.

## How to get to it (user POV)

Under `Then` on today's page, or by command.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run do-another-first
```

It is proven when `log.txt` has a ✓ before each of these:

- the others keep their order
- a new round is agreed
- a course that is not studied is refused

## Gotchas

- The same course can be in a round twice, once as a tutor turn. Its nearest turn is the one that moves.
