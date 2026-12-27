# The first opening

With no study data yet, the page offers to copy the record of the old app.

## Sub-features

- The page says there is nothing yet and where the old record is.
- One button copies it. The old file is only read.

## How to get to it (user POV)

Open the app with no `maths.record`, and the old app's file in `~/maths/data/maths.db`.

## How it is checked

`first_open` in `tests/app.rs`:

```
cargo test --test app -- first-open
```

## Gotchas

- The check gives the app another `HOME`, with an old file of the invented plan where the old app kept its own. Without that it would find the user's real one.
