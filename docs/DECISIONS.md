# Decisions

**Essence.** Open it, see the one thing to do next, do it, close it.

What the user does most: look at what is next, start it (tutor thread, book at the right page), say it is done, and now and then look back at how far a subject has come. The tutor threads do the rest through the command line: record a session, set and mark exercises, set skill levels.

## The plan is a queue, not a calendar

The old app tied each course to a date. Miss a day and that course was gone, so it grew skip, move, push, catch-up, shift and ramp commands to repair the plan, and still opened on four red "Missed" days with an empty page. Here the agreed order is a list. The first thing in it waits until it is done. Doing something else first takes that course's next turn out of the list and leaves the rest in order. Nothing can be missed, so nothing needs repairing.

The list changes when a session is recorded, not when it starts, so one that was started by mistake and discarded leaves no trace. A course that has no turn left in this round can still be studied: that is extra, and takes nothing from the round after. The other way, a week with much algebra would silently cost the algebra of the next one.

Study days, blocks a day and easing in only decide how many squares the day has and whether to remind.

## Kept and cut

Kept: the order, the record, sections, exercises and their marks, tutor skill levels, chapter checks a few days after a chapter ends, videos, the 42 courses and 490 books, tutor thread links, the book opening at its page, one morning reminder. Since January 2027 also covers, pictures of videos, a page for every book and the calendar, which the first build had cut.

Cut: ten layouts, two themes, five book views, streaks and hour targets, homework dates, review tests every third chapter (the chapter check covers the subject so far), the settings window, notifications about tests, `progress.md`, the web site and demo tooling. Rows from old tables with no use here are kept word for word at the end of the file.

## Rust, and AppKit drawn directly

The same small job (open the store, read 133 rows, print JSON; 80 runs, interleaved): Rust 3.7 ms, Swift 4.9 ms. Swift's binary was smaller (54 KB against 337 KB), but its tests do not run with the Command Line Tools on this Mac, and the core has to be tested. The old app was SwiftUI over a separate command: 30 MB of memory closed, 60 MB open.

One crate and one program. Opened from the bundle as `Maths` it is the menu bar app, called as `maths` it is the command. Two programs would have carried the same rules twice. Apple's window frameworks are loaded only when the app face starts, so a command never pays for them.

Dependencies: `serde_json`, and the `objc2` bindings to Apple's frameworks. No framework is linked. The app loads the ones it needs when it needs them, so a command never waits for any.

A page is one description of text, squares and named controls. Drawing, clicks, keys, VoiceOver and `maths state` all read it. There is no tree of views behind it.

Only letters have pixels of their own, packed into one small picture. Squares, lines and colours are described to macOS, which draws them. A picture of the whole page took 8 MB more.

`MallocSpaceEfficient=1` in the bundle asks macOS to keep less memory in reserve.

## The look

The ground is nearly black, with blues, one brown and a yellow that means now, as in 3Blue1Brown's videos. The flat tiles, very large numbers and short charts come from Theo's Code Wrapped. Every drawing is our own. By day the same colours stand on paper.

Titles are in STIX Two, the serif that macOS has for mathematics. Everything else is in the Mac's own letters.

Today's page is a shelf: the book being read stands in front with a ribbon at its top, and the other courses' books beside it. Under it the sitting is a row of parts, each as wide as its minutes. A yellow line fills them while the clock runs.

`docs/PAGES.md` says what each page shows, in which order, and what each colour means.

Two charts, because there are two questions. How much lately: a column for each of the last weeks. How regularly: a square for each day of half a year. The one with the most is lit and has its value under it. Pointing at another, or Left and Right, lights that one instead.

A mark is never told by colour alone. Unaided is a full square, with a hint half full, unsolved an outline, to do a pale one, and the word stands beside each.

Charts and large numbers move once, the first time their page is opened, and the end of a session as it happens. Nothing moves when macOS is set to reduce motion. macOS moves the shapes on its own, with the real values set from the first moment.

## The window

It is 1120 by 720 at first, can be made any size from 440 by 480, and keeps the size it was given. The page is laid out again for each width. The bar with the pages stays while the page under it scrolls. Back, or Command and [, returns to the page before, at the place it was left.

## Pictures never hold up a page

The covers of a page are read from disk and made small by four threads before the page is drawn, so that it does not appear with holes. That takes 11 ms for today's page. What is not on the disk yet is fetched in the background, twelve at a time. Until then, and offline, a drawn cover stands there: a cloth, a figure and the title. One that could not be had is not asked for again until the next day, or for ten minutes when nobody answered.

## Nothing runs while the page is closed

Two things used to need a program that stays: the square in the menu bar, and the morning reminder. The reminder is handed to macOS, which shows it on its own. For someone who opens the page once a day, a square is not worth 13 MB from morning to night, so the app ends when its page closes and opens in about 70 ms from the Dock, Spotlight or a reminder. "Keep in the Menu Bar" in the menu brings the square back, and then the app stays.

What was told to macOS is written beside the data. When a command changes the plan and the app is closed, the program starts itself once more for a moment, tells macOS, and ends.

After `maths state`, `press`, `screenshot` or `drive` the app stays for ten minutes, since another question usually follows. The commands that record do not count, so a tutor never keeps it running.

## The start is macOS's own

An empty window takes as long to appear as today's page. Reading the data, laying out the page, drawing the letters and the covers happen on other threads while macOS starts the app, and take about as long as that does. Loading the letters earlier and measuring each text only once were tried and made no difference: 73 ms with and without, 36 launches each. So they are not in it. That thread's neighbour asks for the screen and the graphics chip early, which saves another 9 ms.

## The data is one plain file

`maths.record` is lines of text with a checksum of everything after it in the first one, except for the reading list. A command reads all of it, which takes 0.2 ms. SQLite took 0.9 ms only to set itself up.

A change holds a lock on the folder, reads the file again, writes a new file beside it, has the disk take that first, and puts it in place of the old one in a single step. Whenever it is stopped, the old file or the new one is there whole. It does not wait for the disk to empty its cache, which took 3 ms more. So a power cut, unlike a crash or a kill, can cost the last change, as it could with SQLite and in the old app.

Two ideas for the commands were measured and dropped. An answer prepared beforehand saves at most 0.4 ms and is wrong after midnight. A separate small program saves 0.2 ms and adds 0.4 MB.

## Several tutors, one record

`maths stop la`, `discard la` and `undo la` say which course they mean. Without the name they reach the last session, and that can be another tutor's: a check of every order of steps found it. The app's own buttons send the name. If the course is not the one that would be reached, nothing changes and the answer says what was found.

A command that was cut off may or may not have been recorded. Asking for the same sitting again says so instead of recording it twice.

A tutor can also change the plan while another studies. What is being studied cannot be removed or moved until its session has stopped, because the time would go with it.

## What may be opened

macOS's `open` starts programs too, and the links come from the study data, which tutors write. So only web pages, tutor threads and documents that are books are handed to it. A book that is gone does not keep the session from starting or the tutor from opening.

## The page numbers of the book

The record has the page of the PDF, which counts from the cover, because that is what opening it needs. The learner has the printed number in front of them: 2 where the PDF says 16. Most PDFs say themselves how their pages are numbered, so the app reads that once for each book and keeps one number, the pages before the printed 1. What a book has for its preface or its index does not count, only its longest run with plain numbers.

## The reading list is squeezed

490 books and 843 notes of which department uses them were most of the data. They change a few times a year, so they are kept as one compressed piece (LZMA, from macOS) of about 48 KB. The rest stays readable text. Squeezing that too would save 13 KB.

## What a section needs

`src/needs.txt` says which earlier sections each section builds on. It is a draft written from the books' tables of contents, not from a careful reading. A tutor corrects it with `maths set section la/3B needs="3A 2C"`.

## Driven by a program

The app listens on a socket in its own folder, which only this user can open. `maths state`, `press`, `show` and `screenshot` go through it, open the app if it is closed, and need no permission from macOS. `maths drive` runs the cua-driver already installed on the Mac, and only when it is asked to.

## Ten designs, twice

For the first build ten ways to do the next piece of maths were drawn with the same made-up data and scored on steps, whether a stranger would know, empty and crowded data, long names, failures, small screens, keys, and weight. One thing was built. It took three presses from closed to finished, and what a section needs and opens came into it from the map.

On 2 January 2027 ten more were drawn, because the first had lost the covers, the calendar and most of what there is to know about a book. Three judges scored each out of 50, without seeing each other's scores. All three were Claude, since no other company's model was connected.

| | Sum of 150 |
|---|---|
| Shelf (built) | 117 |
| The sitting | 114 |
| Number line | 109 |
| Open book | 108 |
| Desk | 107 |
| Tiles | 105 |
| Week board | 95 |
| Plane | 84 |
| One box | 81 |
| Columns | 72 |

The row of parts with their minutes came into the shelf from The sitting, and the contents of the book with its pages from Open book.

The built app was judged once more, by three new Claude reviewers with 50 points each. They gave 34, 35 and 36, together 105 of 150. What they found was changed after that:

| What was wrong | What it is now |
|---|---|
| Start stood at the far right, beside the books of other courses | Under the pages and minutes it is about |
| The parts of the sitting had three colours that meant nothing | One is blue, the one under way |
| The small books stood in another order than the list "After this" | Both follow the turns |
| Courses opened with the totals of half a year | It opens with the courses, and the totals are last |
| At 800 wide the chosen day was below the month, out of sight | It stays beside it |
| Back went through every day that was looked at | It leaves the calendar at once |
| A running session could be seen only on Today | Every page says it |
| A check that cannot be taken yet had a button | The button comes with the day it opens |

## How the old version was measured (25 December 2026)

| | Old | How |
|---|---|---|
| Installed size | 14.7 MB | all files of the app and the `maths` command, 14,664,145 bytes |
| Memory in use | 30 MB | `footprint` of the app running since login, panel closed |
| Memory, panel open | 60 MB | peak footprint of the same process, `vmmap --summary` |
| Start time | 231 ms | process start to the first drawing of today's page, on a copy of the data, median of 24, in turn with the new app |
| Command line answer | 6.9 ms | `maths today`, median of 100, in turn with the new one |
| Command line change | 7.0 ms | `maths skill set`, the same |
| Study data on disk | 504 KB | `maths.db` |
| Lines of code | 22,488 | all code in git, tests and tools too |

`docs/BUDGET.md` has the new numbers beside these, and what stopped each one.
