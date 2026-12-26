# Keeping it in the menu bar

With this setting the app stays when its page closes, with a square in the menu bar.

## Sub-features

- Keep in the Menu Bar in the Settings menu, `maths setting menu-bar on|off`.
- On: closing the page leaves the app running. Off: the square goes at once and the app ends with its page.

## How to get to it (user POV)

Settings, Keep in the Menu Bar.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run menu-bar
```

It is proven when `log.txt` has a ✓ before each of these:

- without the setting there is no square
- the square is there
- the setting is kept
- with it, closing the page leaves the app running
- and the square stays
- opened by the command, it says where to look
- switched off, the square goes at once

## Gotchas

- macOS draws the square in its own process and gives it no accessible press, so a click on it is not proven here. `state` says `kept`.
