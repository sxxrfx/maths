# Videos

A video for the next section is offered on today's page until it was watched.

## Sub-features

- `Watch <title>` opens it.
- `maths video done <number>`.
- `maths add video subject=num section=1.2 title=… url=…`.

## How to get to it (user POV)

On today's page, under the section it belongs to.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run videos
```

It is proven when `log.txt` has a ✓ before each of these:

- the page offers it
- the video was opened
- once watched it is not offered

## Gotchas

- `section=` takes the section's label. `maths subject num --json` has the video's number.
