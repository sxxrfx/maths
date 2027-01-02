# Doing another course first

Another course can come next, and the rest keep their order.

## Sub-features

- `Do this next` on the page of a course or a section.
- `maths first <subject>`.
- `Don't do it next`, beside Start, or `maths first <subject> --undo` puts it back in its turn. That is there until a turn is used or another order agreed.
- `maths order` shows the round and what is left of it, and agrees a new one.

## How to get to it (user POV)

On a course's or a section's page, or by command.

## How it is checked

`do_another_first` in `tests/app.rs`:

```
cargo test --test app -- do-another-first
```

## Gotchas

- The same course can be in a round twice, once as a tutor turn. Its nearest turn is the one that moves.
