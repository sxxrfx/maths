# A course

A course's page lists its chapters and sections, its skills and its book.

## Sub-features

- Each chapter and section links to its own page, and says its page in the book.
- The books, the checks and the videos of the course link to theirs.
- Open the tutor or the book from here.

## How to get to it (user POV)

Press a course wherever it is named, or `maths show num`.

## How it is checked

`course_page` in `tests/app.rs`:

```
cargo test --test app -- course-page
```

## Gotchas

- A chapter has the full name in its address: `maths show "chapter:num/1 Whole numbers"`.
