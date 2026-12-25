# Budget

Ten times better than the old app was the target. All of it was measured on the same Mac on 25 December 2026, on a copy of the same data.

| | Old | Target | New | Better by |
|---|---|---|---|---|
| Installed size | 14.4 MB | 1.44 MB | 0.98 MB | 14.7 times |
| Memory, page closed | 30 MB | 3 MB | 11.0 MB | 2.7 times |
| Memory, page open | 60 MB | 6 MB | 20.8 MB | 2.9 times |
| Launch to today's page | 327 ms | 33 ms | 142 ms | 2.3 times |
| `maths today` | 17.0 ms | 1.7 ms | 3.4 ms | 5 times |
| Study data on disk | 504 KB | 50 KB | 100 KB | 5 times |
| Lines of code | 22,465 | 2,247 | 7,617 | 2.9 times |

Only the installed size reached the target. What stopped the others:

| | What is left | Measured by |
|---|---|---|
| Memory, page closed | A Mac app that shows nothing takes 6.9 MB, and 12 MB once it has one menu bar item. Maths is under that because it asks macOS to keep less in reserve | Two small apps written for the test, `footprint` |
| Memory, page open | It peaks at 26.4 MB while drawing. Closing the page brings it down to between 12 and 16 MB | `vmmap --summary` |
| Launch | An empty window with one word in it took 147 ms the same afternoon. 65 to 110 ms of that is macOS starting any app | A small app written for the test |
| `maths today` | A C program that does nothing takes 1.2 ms, and setting up Apple's SQLite 0.7 to 0.9 ms | 150 runs, in random order with the others |
| Study data | 48 KB is the reading list, already squeezed: 490 books and which departments use them | `maths.db` with and without it |
| Lines of code | The tests are another 1,226. The largest parts are the commands and the page layout, about 1,200 each | `wc -l` |

The Mac was busy with other builds all afternoon, so times are medians, taken with an empty program in between to see the noise.
