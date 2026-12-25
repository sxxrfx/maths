# Budget

Ten times better than the old app was the target. All of it was measured on the same Mac on 25 December 2026, on a copy of the same data, at commit 9242416.

| | Old | Target | New | Better by |
|---|---|---|---|---|
| Memory, page closed | 30 MB | 3 MB | 0, nothing runs | |
| The same, kept in the menu bar | 30 MB | 3 MB | 13 MB | 2.3 times |
| Memory, page open, at its highest | 60 MB | 6 MB | 22 MB | 2.7 times |
| Launch to today's page | 231 ms | 23 ms | 65 ms | 3.6 times |
| `maths today` | 6.9 ms | 0.7 ms | 2.0 ms | 3.4 times |
| A command that changes something | 7.0 ms | 0.7 ms | 4.3 ms | 1.6 times |
| Study data | 504 KB | 50 KB | 73 KB | 6.9 times |
| Installed size | 14.7 MB | 1.47 MB | 1.10 MB | 13 times |
| Lines of code | 22,488 | 2,249 | 12,484 | 1.8 times |

The installed size reached the target, and so did the memory for someone who opens the page and closes it. What stopped the others:

| | What is left | Measured by |
|---|---|---|
| Kept in the menu bar | A Mac app that shows nothing takes 6.9 MB, and 12 MB once it has one square in the menu bar | Two small apps written for the test, `footprint` |
| Memory, page open | It is at its highest while macOS draws the page the first time, 11 to 24 MB. Three seconds later it is at 12 or 13 | `footprint`, now and at its peak |
| Launch | An empty window with nothing in it takes 66 ms. This is macOS starting an app | A small app written for the test, in turn with the others |
| `maths today` | A program that does nothing takes 1.45 ms to start and end. Under that nothing can go. Of the remaining 0.55 ms, reading the data is 0.2 | A Rust program with an empty `main`, in turn with the others |
| A command that changes something | 2.2 ms more than reading. That is a new file, handed to the disk before it takes the old one's place, so that a kill at any moment loses nothing | The same |
| Study data | 48 KB is the reading list, already squeezed: 490 books and which departments use them. Squeezing the rest too would save 13 KB, and then nobody could read the file | The file with and without it |
| Lines of code | The program is 9,231 of them, where the old app and command were 20,248. The rest are mostly tests, and what drives the app to check it | `wc -l` of everything in git but the study texts |

## How

| | Runs | How much they varied |
|---|---|---|
| Launch | 24 of each in two rounds, old, new and empty in random order | Old 215 to 248 ms, new 51 to 76, empty 52 to 85. Load 4 to 6 |
| Commands | 100 of each, in random order | Middle half: reading old 6.7 to 7.2 ms, new 1.9 to 2.1. Changing old 6.9 to 7.3, new 3.9 to 4.6. Load 4 |
| Memory of the new app | 5 with the square and 5 without, opened by macOS and closed with Escape | Page open 10 to 14 MB, kept and closed 12 to 16 |
| Memory of the old app | The one running since login, three days | 30 MB, 33 at the end of the day. Its peak was 60 |

After the timings the answers were read, and every change was there in the data. Opening and closing the page 40 times left the memory where it was, at 12 MB. The new app has not run for days yet, as the old one had.

The Mac is seldom this quiet. At a load of 25 everything took two to three times as long, and new was still 3 times as fast as old at reading and twice as fast at changing something.

An app that a program has asked something, such as `maths state`, stays for ten minutes in case it asks more. The commands that tutors record with do not count.
