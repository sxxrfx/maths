# Pictures

Covers of books and pictures of videos are fetched once, and drawn by the app until they are there.

## Sub-features

- A link from `cover=` or a video's own address is fetched in the background, and the open page shows it when it came.
- It is kept in `pictures` in the data folder.
- Some chapters of a book, as a course of their own, have the cover of the whole.
- One that cannot be had is left alone for a day, or for ten minutes when nobody answered.

## How to get to it (user POV)

Automatic.

## How it is checked

`pictures` in `tests/app.rs`:

```
cargo test --test app -- pictures
```

## Gotchas

- With `MATHS_OPEN=off` only `file:` links are fetched, so no test asks the net. `MATHS_ONLINE=1` lifts that.
