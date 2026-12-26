# Study days and pace

Which days are study days, how many blocks each has, and easing in.

## Sub-features

- Study Days, Blocks a Day and Ease In in the Settings menu.
- `maths pace 3 3 3 3 0 0 0`, `maths ease <date|off>`.

## How to get to it (user POV)

The Settings button on every page.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run study-days
```

It is proven when `log.txt` has a ✓ before each of these:

- Friday is a study day now
- two blocks on each
- not easing in any more
- easing in again

## Gotchas

- The driver opens submenus itself. Give `choose` the path; only its last word is pressed.
