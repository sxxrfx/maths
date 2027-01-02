# Videos

A video for the next section is offered on today's page until it was watched.

## Sub-features

- A video's page has its picture, its minutes, its section and course, and `Watch`.
- `Videos` shows all of them, and a course its own.
- A series of lectures is a book with `kind=video`. It stands with the videos, and its page has `Watch`.
- `Mark as watched` and `Not watched after all`.
- A sitting has one video. Watched during it, it stays there as `Watched`. Not marked by its end, `Mark the video as watched` stands beside `Undo`.
- `maths video done <number>`.
- `maths add video subject=num section=1.2 title=… url=…`.

## How to get to it (user POV)

Press `Videos`, or the part `Watch` of today's sitting, or a video on a course's page.

## How it is checked

`videos` in `tests/app.rs`:

```
cargo test --test app -- videos
```

## Gotchas

- `section=` takes the section's label. `maths subject num --json` has the video's number.
