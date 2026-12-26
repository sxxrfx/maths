# Opening and closing the app

Maths shows today's page when it is opened, and is gone from memory when the page closes.

## Sub-features

- Opening the app shows today's page at once, with no command.
- Escape, or a click elsewhere, closes the page. Then the program ends.
- Opening it again starts it again; `maths quit` returns when it has ended.

## How to get to it (user POV)

Double-click Maths in Finder, or `maths app`. Press Escape to close.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run open-and-close
```

It is proven when `log.txt` has a ✓ before each of these:

- opening it shows today's page, unasked
- the page names the next section
- Escape closes it, and then nothing of it is running
- it opens again
- quit has ended it when it returns

## Gotchas

- `running()` asks `lsof` who holds the socket. Do not ask with `maths state`: any question by command keeps the app open for ten minutes.
- `launch()` opens through macOS, as Finder does. macOS refuses with -600 for a moment after a quit, so it tries again.
- The page is found among the windows by its layer (0) and height; the menu bar square is a window too.
