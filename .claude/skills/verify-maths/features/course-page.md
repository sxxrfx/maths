# A course

A course's page says what the course is about, and lists its chapters and sections, its skills, its books and its videos.

## Sub-features

- Each chapter and section links to its own page, and says its page in the book.
- A sentence on what it is about, and links to the courses it builds on and leads to.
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

- The sentence and the courses before it come from `src/courses.txt`, which goes by the path's own names. The invented plan has none of them, so add one: `maths add course id=ode title=…`.
- A chapter has the full name in its address: `maths show "chapter:num/1 Whole numbers"`.
