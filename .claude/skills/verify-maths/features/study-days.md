# Study days and pace

Which days are study days, how many blocks each has, and easing in.

## Sub-features

- Study Days, Blocks a Day and Ease In in the Settings menu.
- `maths pace 3 3 3 3 0 0 0`, `maths ease <date|off>`.

## How to get to it (user POV)

The Settings button on every page.

## How it is checked

`study_days` in `tests/app.rs`:

```
cargo test --test app -- study-days
```

## Gotchas

- `maths menu` takes the path to the choice: `"Study Days/Friday"`.
