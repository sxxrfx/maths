# The reminder

macOS reminds the user of the next section on study days, whether or not the app is open.

## Sub-features

- Remind Me in the Settings menu, `maths setting remind 08:30|off`.
- It names the next section and follows every change, with the app closed too.
- If the user says no, the page says where to allow it.

## How to get to it (user POV)

Settings, Remind Me at 08:30.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run reminder
```

It is proven when `log.txt` has a ✓ before each of these:

- the setting is on
- the app handed it over
- macOS gets one for Monday and one for Wednesday, each week
- it names the next section
- the same is not told twice
- with the app closed, a change of plan is told
- the file changed
- when the user says no, nothing is set
- switched off, macOS is told so

## Gotchas

- `reminder_stand_in.m` answers in place of macOS, because the real one asks the user on their screen. It records what it is told.
- Only the release build shows whether the frameworks are loaded. The helper once failed there and nowhere else.
- That macOS shows the banner is not proven here.
