# Light, dark and long pages

Pages follow the Mac's appearance and scroll when they are longer than the screen.

## Sub-features

- `maths screenshot <file> --light|--dark`.
- The wheel scrolls; the keys bring what they reach into sight.

## How to get to it (user POV)

Automatic.

## How it is checked

`light_dark_and_tall` in `tests/app.rs`:

```
cargo test --test app -- light-dark-and-tall
```

## Gotchas

- The wheel turns the page only with the pointer over it, so `input scroll` names a place.
