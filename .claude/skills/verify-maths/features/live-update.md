# Following changes

A command changes the open page at once.

## Sub-features

- The page is drawn again when the record changes.

## How to get to it (user POV)

Keep the page open and run a command, as a tutor does.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run live-update
```

It is proven when `log.txt` has a ✓ before each of these:

- the open window was redrawn

## Gotchas

- The check compares pictures of the window, not what `state` says.
