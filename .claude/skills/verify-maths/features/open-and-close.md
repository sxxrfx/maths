# Opening and closing the app

Maths shows today's page when it is opened, and is gone from memory when the page closes.

## Sub-features

- Opening the app shows today's page at once, with no command.
- Escape, or a click elsewhere, closes the page. Then the program ends.
- Opening it again starts it again; `maths quit` returns when it has ended.

## How to get to it (user POV)

Double-click Maths in Finder, or `maths app`. Press Escape to close.

## How it is checked

`open_and_close` in `tests/app.rs`:

```
cargo test --test app -- open-and-close
```

## Gotchas

- Do not ask `maths state` whether it is still there: any question by command keeps the app open for ten minutes. The check waits for the program to end.
