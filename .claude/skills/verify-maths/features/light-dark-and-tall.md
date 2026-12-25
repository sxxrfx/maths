# Light, dark and long pages

Pages follow the Mac's appearance and scroll when they are longer than the screen.

## Sub-features

- `maths screenshot <file> --light|--dark`.
- The wheel scrolls; the keys bring what they reach into sight.

## How to get to it (user POV)

Automatic.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run light-dark-and-tall
```

It is proven when `log.txt` has a ✓ before each of these:

- two different pictures
- the page of  points is taller than any screen here
- the wheel scrolls it
- the keys go on from there, in sight

## Gotchas

- A scroll without a place goes to the focused control and does nothing here. Give it `x` and `y`.
