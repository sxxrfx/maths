# Saved copies

The first change of a day keeps a copy, and a damaged record is replaced by one from the page.

## Sub-features

- `maths restore` lists them, `maths restore <day>` puts one back.
- With a damaged record the page says so and offers the copies.
- What was replaced is kept in `backups`.

## How to get to it (user POV)

By command, or on the page when the record cannot be read.

## How it is checked

`copies` in `tests/app.rs`:

```
cargo test --test app -- copies
```

## Gotchas

- Damage is made by cutting the file in half.
