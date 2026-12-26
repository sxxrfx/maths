# What is next

The page and `maths` name the section to study now, what it needs, what it opens and what comes after.

## Sub-features

- The next course and section, its title and place in the book.
- `Needs` and `Opens` link to other sections, and Back returns.
- It waits: ten weeks later the same section is still next.

## How to get to it (user POV)

Open the app, or run `maths`.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run next-section
```

It is proven when `log.txt` has a ✓ before each of these:

- the command names the same section
- ten weeks later the same section is still next

## Gotchas

- The invented plan says Géométrie is next. `maths first num` makes it Numbers, which has more to show.
