# Bringing in the old record

The old app's file comes in once, whole.

## Sub-features

- `maths import <maths.db>`, `--replace` when there is a record already.
- Other files are refused and change nothing.

## How to get to it (user POV)

By command, or on the first opening.

## How it is checked

`bring_in` in `tests/app.rs`:

```
cargo test --test app -- import
```

## Gotchas

- Every row is compared by "disk: the old app's file" in `REST_OF_IT`. This drives the command.
