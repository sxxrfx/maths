# Open at Login

The app can open at login.

## Sub-features

- The menu offers it.

## How to get to it (user POV)

Settings, Open at Login.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run open-at-login
```

It is proven when `log.txt` has a ✓ before each of these:

- the menu offers it

## Gotchas

- Never choose it in a check: it changes the user's real login items. Only that the menu offers it is proven.
