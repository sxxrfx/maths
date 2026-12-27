# Driving it from the command line

A program can look at the app, press its controls and take pictures of it.

## Sub-features

- `maths state`, `press`, `show`, `hide`, `screenshot`, `drive`, `quit`.
- A question opens the app without its page.
- It listens only on a socket that this user can open.

## How to get to it (user POV)

By command.

## How it is checked

`agents` in `tests/app.rs`:

```
cargo test --test app -- agents
```

## Gotchas

- Settings and its menu need the page to be open.
