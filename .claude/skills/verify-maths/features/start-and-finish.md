# Studying a section

Start opens the tutor and the book at its page and runs the clock; Finish records the session.

## Sub-features

- Start, Finish, Stop here for now, Discard. Start and Finish stand in one place, under the pages.
- The part of the sitting under way is blue, and a yellow line under each part fills with the clock.
- When a session ends the page says its time and its section, with Undo and the other way it could have ended, until the next one starts.
- A session that was discarded can go on with its minutes, on the page until it closes or the next session starts, and by `maths start <course> --minutes <n>`. Less than a minute is not worth a way back.
- A clock forgotten for more than three hours counts as one block of 75 minutes. The page says so, and the command names the way to put it right. `--minutes` says it more exactly.
- A session that goes on over midnight belongs to the day it began, and so does its video.
- `--minutes`, `--note`, `--finish`; `--quiet` opens nothing.
- A course without a link still starts. A second start is refused while one runs.
- A book that is gone is said, and the tutor still opens.
- Side by Side, on and off.

## How to get to it (user POV)

Start on today's page, or `maths start [subject]`, then `maths stop [subject] --finish`.

## How it is checked

`start_and_finish` in `tests/app.rs`:

```
cargo test --test app -- start-and-finish
```

## Gotchas

- With `MATHS_OPEN=off` nothing opens. The links go to `opened` in the data folder instead, a line each, book first.
- The fake book is a real file until the step that moves it away.
- Placing the two windows side by side needs the user's own windows. It is not proven here.
