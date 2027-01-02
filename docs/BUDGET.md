# Budget

Ten times better than the old app was the target. All of it was measured on the same Mac on a copy of the same data: launch and commands on 25 December 2026, when it was quiet, and the rest on 26 December with the new look, at commit d18825f. The lines were counted again on 27 December with the new tests.

| | Old | Target | New | Better by |
|---|---|---|---|---|
| Memory, page closed | 30 MB | 3 MB | 0, nothing runs | |
| The same, kept in the menu bar | 30 MB | 3 MB | 12 MB | 2.5 times |
| Memory, page open, at its highest | 60 MB | 6 MB | 23 MB | 2.6 times |
| Launch to today's page | 231 ms | 23 ms | 65 ms | 3.6 times |
| `maths today` | 6.9 ms | 0.7 ms | 2.0 ms | 3.4 times |
| A command that changes something | 7.0 ms | 0.7 ms | 4.3 ms | 1.6 times |
| Study data | 504 KB | 50 KB | 73 KB | 6.9 times |
| Installed size | 14.7 MB | 1.47 MB | 1.12 MB | 13 times |
| Lines of code | 22,488 | 2,249 | 14,346 | 1.6 times |

The pictures and the wider window came after that. What they cost, memory above all, is [further down](#what-the-pictures-and-new-pages-cost).

The installed size reached the target, and so did the memory for someone who opens the page and closes it. What stopped the others:

| | What is left | Measured by |
|---|---|---|
| Kept in the menu bar | A Mac app that shows nothing takes 6.9 MB, and 12 MB once it has one square in the menu bar | Two small apps written for the test, `footprint` |
| Memory, page open | It is at its highest while macOS draws the page the first time, 16 to 23 MB. Three seconds later it is at 11 to 14, and up to 17 on the pages with charts | `footprint`, now and at its peak |
| Launch | An empty window with nothing in it takes 66 ms. This is macOS starting an app | A small app written for the test, in turn with the others |
| `maths today` | A program that does nothing takes 1.45 ms to start and end. Under that nothing can go. Of the remaining 0.55 ms, reading the data is 0.2 | A Rust program with an empty `main`, in turn with the others |
| A command that changes something | 2.2 ms more than reading. That is a new file, handed to the disk before it takes the old one's place, so that a kill at any moment loses nothing | The same |
| Study data | 48 KB is the reading list, already squeezed: 490 books and which departments use them. Squeezing the rest too would save 13 KB, and then nobody could read the file | The file with and without it |
| Lines of code | The program is 10,462 of them, where the old app and command were 20,248. The rest are mostly tests | `wc -l` of all code in git, without the texts and web pages |

## How

| | Runs | How much they varied |
|---|---|---|
| Launch | 24 of each in two rounds, old, new and empty in random order | Old 215 to 248 ms, new 51 to 76, empty 52 to 85. Load 4 to 6 |
| Commands | 100 of each, in random order | Middle half: reading old 6.7 to 7.2 ms, new 1.9 to 2.1. Changing old 6.9 to 7.3, new 3.9 to 4.6. Load 4 |
| Memory of the new app | 5 with the square and 5 without, opened by macOS and closed with Escape | Page open 11 to 14 MB, kept and closed 11 to 12 |
| Memory of the old app | The one running since login, three days | 30 MB, 33 at the end of the day. Its peak was 60 |

## What the new look costs

The tiles, large numbers and charts of 26 December came after the timings above. The app before them, the app with them and the old one were timed in turn, 12 launches each in two rounds and 100 commands, at a load of 9.

| | Old | Before the look | With it |
|---|---|---|---|
| Launch, both rounds | 277 and 306 ms | 85 and 99 ms | 94 and 92 ms |
| `maths today` | 9.5 ms | | 2.7 ms |
| A command that changes something | 9.7 ms | | 4.9 ms |
| Installed size | 14.7 MB | 1.10 MB | 1.12 MB |

The difference in launch is smaller than between two rounds of the same app. Charts are drawn once, as shapes that macOS keeps, and nothing runs when nothing moves: 0.01 seconds of work in 15 seconds with the page open.

## What the pictures and new pages cost

The covers, the calendar and a page for everything came on 2 January 2027. The version before them and this one were timed in turn, 36 launches each, at a load of 6, on a copy of the real data with its covers on the disk.

| | Before | With them |
|---|---|---|
| Launch to today's page | 69 ms | 73 ms |
| `maths today` | 2.4 ms | 2.5 ms |
| Memory, page open, three seconds later | 10 MB | 18 MB |
| Memory, page open, at its highest | 19 MB | 30 MB |
| Installed size | 1.12 MB | 1.32 MB |
| Lines of code | 14,346 | 18,172 |

Most of the memory is the wider window and the covers in it, each kept in the size it is shown.

These are for a launch to today's page and nothing more. Measured again on the same day, with every page opened in turn (`footprint`, as in Activity Monitor; what `ps` calls resident counts macOS's own libraries too and says about twice as much):

| | Memory |
|---|---|
| Kept in the menu bar since login, page not opened yet | 14 MB |
| Today | 31 to 36 MB |
| A course, a section, a book, the calendar | 32 to 49 MB |
| Videos | 43 to 50 MB |
| Books | 50 to 56 MB |
| At its highest, from Books to Videos | 65 to 72 MB |
| Page closed again, kept in the menu bar | 29 to 36 MB |

So with the pictures the app takes a little more at its highest than the old one, which had none and took 60 MB. It was 92 to 97 until each picture was drawn into memory that the screen shows as it is; before, macOS made a copy of every one. A page keeps only its own pictures. Opening and closing them all six times over ends where the first time did, so nothing adds up. Launch is as fast as without that, 64 and 65 ms in 40 launches each.

## Beyond that

After the timings the answers were read, and every change was there in the data. Opening and closing the page 40 times left the memory where it was, at 12 MB. The new app has not run for days yet, as the old one had.

The Mac is seldom as quiet as it was for the first timings. At a load of 25 everything took two to three times as long, and new was still 3 times as fast as old at reading and twice as fast at changing something.

An app that a program has asked something, such as `maths state`, stays for ten minutes in case it asks more. The commands that tutors record with do not count.
