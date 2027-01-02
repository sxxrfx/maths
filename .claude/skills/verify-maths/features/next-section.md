# What is next

The page and `maths` name the section to study now, what it needs, what it opens and what comes after.

## Sub-features

- The next course and section, its title and place in the book.
- The section's page says what it builds on and leads to, and Back returns.
- It waits: ten weeks later the same section is still next.

## How to get to it (user POV)

Open the app, or run `maths`.

## How it is checked

`next_section` in `tests/app.rs`:

```
cargo test --test app -- next-section
```

## Gotchas

- The invented plan says Géométrie is next. `maths first num` makes it Numbers, which has more to show.
