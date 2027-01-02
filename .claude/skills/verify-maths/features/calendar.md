# The calendar

A month with each day's courses, and beside it what was studied on one day or is planned for it.

## Sub-features

- A day, a month before and after.
- Studied courses stand on blue, planned ones are plain.
- Every course, section, chapter and book on a day opens its page.
- A day with nothing names the next one that has something.
- From 1000 wide the day stands beside the month, below that under it, and a day that is pressed comes into sight. Going to another day keeps the place on the page, and Back leaves the calendar at once.

## How to get to it (user POV)

Press `Calendar`, or the week on today's page, or `maths show calendar`. `maths show 2026-12-28` shows that day.

## How it is checked

`calendar` in `tests/app.rs`:

```
cargo test --test app -- calendar
```

## Gotchas

- What is planned is where the list of turns lands if it is followed. It moves when a day is skipped.
- In a narrow window a day shows a square for each course and no names. The names are in its spoken name and below the month.
