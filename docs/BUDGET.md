# Budget

Ten times better than the old app was the target. All of it was measured on the same Mac on 25 December 2026, on a copy of the same data.

| | Old | Target | New | Better by |
|---|---|---|---|---|
| Installed size | 14.4 MB | 1.44 MB | 0.98 MB | 14.7 times |
| Memory, page closed | 30 MB | 3 MB | 11.0 MB | 2.7 times |
| Memory, page open | 60 MB | 6 MB | 20.8 MB | 2.9 times |
| Launch to today's page | 294 ms | 29 ms | 132 ms | 2.2 times |
| `maths today` | 8.0 ms | 0.8 ms | 4.2 ms | 1.9 times |
| Study data on disk | 504 KB | 50 KB | 100 KB | 5 times |
| Lines of code | 22,465 | 2,247 | 7,617 | 2.9 times |

Only the installed size reached the target. What stopped the others:

| | What is left | Measured by |
|---|---|---|
| Memory, page closed | A Mac app that shows nothing takes 6.9 MB, and 12 MB once it has one menu bar item. Maths is under that because it asks macOS to keep less in reserve | Two small apps written for the test, `footprint` |
| Memory, page open | It peaks at 26.4 MB while drawing. Closing the page brings it down to between 12 and 16 MB | `vmmap --summary` |
| Launch | An empty window with one word in it took 147 ms, the same afternoon that Maths took 142. 65 to 110 ms of that is macOS starting any app | A small app written for the test |
| `maths today` | macOS takes 1.1 ms to start a program that does nothing, and Apple's SQLite about 0.9 ms to set itself up. The target is under the first of these | Runs in random order with `/usr/bin/true`, and a timer inside |
| Study data | 48 KB is the reading list, already squeezed: 490 books and which departments use them | `maths.db` with and without it |
| Lines of code | The tests are another 1,226. The largest parts are the commands and the page layout, about 1,200 each | `wc -l` |

The Mac was busy with other builds all day. So the two times were taken with old and new in turn: medians of 12 launches each and 120 commands each, at a load of about 16. At a load of 25 to 30 everything was slower, the new app 201 ms and 5.3 ms, and the ratio for commands the same. An earlier figure of 17 ms for the old command was taken on its own, so it was not a fair comparison.
