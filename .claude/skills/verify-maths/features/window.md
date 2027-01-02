# The window

The page fits itself to the width of its window, and the window keeps the size it was given.

## Sub-features

- Columns go one under the other when there is no room for them.
- The bar stays while the page under it scrolls.
- Back, and Command with [, return to the page before.
- While a session runs, every page but Today has it in yellow at the top right, and across the page when narrow. Pressing it opens Today.

## How to get to it (user POV)

Drag an edge of the window. Drag the empty part of the bar to move it.

## How it is checked

`window` in `tests/app.rs`:

```
cargo test --test app -- window
```

## Gotchas

- `input size 500 600` stands for dragging an edge. With `MATHS_OPEN=off` the size is not kept.
- `maths screenshot page.png --width 500` draws the page at that width without changing the window.
