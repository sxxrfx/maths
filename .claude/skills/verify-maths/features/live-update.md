# Following changes

A command changes the open page at once.

## Sub-features

- The page is drawn again when the record changes.

## How to get to it (user POV)

Keep the page open and run a command, as a tutor does.

## How it is checked

`live_update` in `tests/app.rs`:

```
cargo test --test app -- live-update
```

## Gotchas

- The check compares pictures of the page, not what `state` says.
