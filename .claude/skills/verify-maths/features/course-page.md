# A course

A course's page lists its chapters and sections, its skills and its book.

## Sub-features

- Chapters open and close.
- Each section links to its own page.
- Open the tutor or the book from here.

## How to get to it (user POV)

Press a course under `Subjects` on today's page, or `maths show num`.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run course-page
```

It is proven when `log.txt` has a ✓ before each of these:

- tutor and book were opened

## Gotchas

- Chapters that are finished or not reached yet are closed at first. Press `Show <chapter>`.
