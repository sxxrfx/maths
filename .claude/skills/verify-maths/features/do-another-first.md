# Doing another course first

Another course can come next, and the rest keep their order.

## Sub-features

- `Do … first` beside each later turn.
- `maths first <subject>`.
- `maths order` shows the round and what is left of it, and agrees a new one.

## How to get to it (user POV)

Under `Then` on today's page, or by command.

## How it is checked

`do_another_first` in `tests/app.rs`:

```
cargo test --test app -- do-another-first
```

## Gotchas

- The same course can be in a round twice, once as a tutor turn. Its nearest turn is the one that moves.
