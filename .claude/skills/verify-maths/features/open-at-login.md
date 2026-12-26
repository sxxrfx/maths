# Open at Login

The app can open at login.

## Sub-features

- The menu offers it.
- `maths login` says whether it does, and `maths login on|off` changes it.

## How to get to it (user POV)

Settings, Open at Login, or `maths login on`.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run open-at-login
```

It is proven when `log.txt` has a ✓ before each of these:

- the menu offers it
- the command says whether it does
- an app that is tried out changes nothing

## Gotchas

- It changes the user's real login items. An app opened with `MATHS_OPEN=off` refuses to, so this proves all but the login itself.
