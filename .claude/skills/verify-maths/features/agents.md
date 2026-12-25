# Driving it from the command line

A program can look at the app, press its controls and take pictures of it.

## Sub-features

- `maths state`, `press`, `show`, `hide`, `screenshot`, `drive`, `quit`.
- A question opens the app without its page.
- It listens only on a socket that this user can open.

## How to get to it (user POV)

By command.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run agents
```

It is proven when `log.txt` has a ✓ before each of these:

- nothing is running
- state opens the app without its panel
- press works with the panel closed
- show opens the panel
- a picture is saved where the command was given
- hide closes it
- the driver finds it
- it listens on no network port
- only this user can open its socket

## Gotchas

- Settings and its menu need the page to be open.
