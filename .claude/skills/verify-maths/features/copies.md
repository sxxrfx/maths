# Saved copies

The first change of a day keeps a copy, and a damaged record is replaced by one from the page.

## Sub-features

- `maths restore` lists them, `maths restore <day>` puts one back.
- With a damaged record the page says so and offers the copies.
- What was replaced is kept in `backups`.

## How to get to it (user POV)

By command, or on the page when the record cannot be read.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run copies
```

It is proven when `log.txt` has a ✓ before each of these:

- the first change of a day keeps a copy
- the page offers the copy
- the damaged file is kept beside it

## Gotchas

- Damage is made by cutting the file in half.
