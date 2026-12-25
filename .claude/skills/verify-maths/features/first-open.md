# The first opening

With no study data yet, the page offers to copy the record of the old app.

## Sub-features

- The page says there is nothing yet and where the old record is.
- One button copies it. The old file is only read.

## How to get to it (user POV)

Open the app with no `maths.record`, and the old app's file in `~/maths/data/maths.db`.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run first-open
```

It is proven when `log.txt` has a ✓ before each of these:

- the app is running
- it offers to copy the old record
- the old file is as it was

## Gotchas

- The check gives the app another `HOME`, with the invented plan where the old app kept its own. Without that it would find the user's real one.
- The program is started directly here, because `open --env HOME=` is not passed on.
