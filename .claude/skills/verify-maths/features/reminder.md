# The reminder

macOS reminds the user of the next section on study days, whether or not the app is open.

## Sub-features

- Remind Me in the Settings menu, `maths setting remind 08:30|off`.
- It names the next section and follows every change, with the app closed too.
- If the user says no, the page says where to allow it.

## How to get to it (user POV)

Settings, Remind Me at 08:30.

## How it is checked

`reminder` in `tests/app.rs`:

```
cargo test --test app -- reminder
```

## Gotchas

- `tests/app/reminder.m` answers in place of macOS, because the real one asks the user on their screen. It records what it is told. If it cannot take over every call it ends the program.
- The finished build loads Apple's frameworks when they are needed, and a quick build has them from the start. `app/build.sh` takes them out of the quick one, so that a missing one shows here too. The helper once failed only in the finished build.
- That macOS shows the banner is not proven here.
