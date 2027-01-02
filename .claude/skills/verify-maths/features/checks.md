# Checks

A chapter's check opens three days after its last section, and the placement test has a result.

## Sub-features

- The check comes before the next section once it opens. Until then its page says after how many sections that is, and has no button.
- Passed or not passed, with a score.
- `maths check <subject|number> passed|failed`.
- Each attempt keeps its day and its result, on the check's page and in the calendar. On the same day the command puts the result right or adds the score. On a later day a passed check is refused without `--again`.
- A check by its number is refused while its chapter has sections to go, and so is a score that is not such as 4/5.

## How to get to it (user POV)

It appears as what is next. Passed and Not passed are on the page after Start.

## How it is checked

`checks` in `tests/app.rs`:

```
cargo test --test app -- checks
```
