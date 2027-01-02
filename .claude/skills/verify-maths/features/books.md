# Books

Every book of the plan and the reading list, and a page for each.

## Sub-features

- The books being read with the page each is on, then the chosen one of every other course. A line at the end leads to the rest.
- A book: cover, title, the page you are on, why it is on the list, its chapters with pages, and who assigns it.
- Page numbers are the printed ones. The app reads from the PDF which of its pages has the first, and `Open at page 5` opens it where that page is in the file. One that is free online has `Read it online`.

## How to get to it (user POV)

Press `Books`, or a book's cover or name on any page, or `maths show book:num`.

## How it is checked

`books_and_their_pages` in `tests/app.rs`:

```
cargo test --test app -- books
```

## Gotchas

- A book of a studied course is `book:<subject>`. Any other is `book:<number>`, the number in `maths course <id> --json`.
