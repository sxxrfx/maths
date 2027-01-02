# What each page says

The first thing on a page is the largest, and there is one of it. The rest follows in the order it is wanted. A number has its unit or says what it counts, and nothing is on a page twice.

Every mention of a thing that has a page opens that page. A test in `tests/core/page.rs` walks all of them on the invented plan: none ends nowhere, and no plain text names a thing that has a page.

| Page | In this order |
|---|---|
| Today | The section to study, its course, its pages and its minutes, with Start. While it runs, the clock, Finish and Stop. Then the parts of the sitting: watch, read, solve, say it. Then what comes after it, the week so far, open checks, and the contents of the book |
| A day in the calendar | The month with each day's courses. Beside it the day, its time studied or planned, and a row for each session or turn with cover, section, course and pages |
| A course | Its name, where you are, its pages, Start. Then its chapters with their sections and pages, its books, its checks, its time and exercises, the tutor's view of each skill, and its videos |
| A chapter | Its name, its pages, and how much of it is done. Then its sections, its check and the book |
| A section | Its name, its pages, Start or Done. Then its exercises and its video, what it builds on, what it leads to, and when it was studied |
| An exercise | How it went, its section and its pages, and the marks to give it. Then the others of the section |
| A book | Cover, title, the page you are on and a button that opens it there. Then why it is on the list, its chapters with pages, and who assigns it |
| A video | Its picture, its name, its minutes and Watch. Then its section, and the others of the course |
| A check | What it covers and when it opens, or how it went |
| Courses | The courses being studied, with cover and progress. Then the whole path in phases, and the last half year day by day |
| Books | The books being read, then every other one by phase and course |
| Videos | Each course's videos with their pictures |

In a narrow window the columns go one under the other. Today then puts what comes next before the long contents.

## Colours

| Colour | What it means |
|---|---|
| Yellow | Now: the section you are at, the button to press first, the day it is, the part of the sitting that has passed |
| Blue | Done, and what can be pressed |
| Brown | The book, and the time for reading it |
| Everything else | The ground: nearly black by night, paper by day |

How an exercise went is a shape as well: full is unaided, half full with a hint, an outline is unsolved, pale is to do.

## Pictures

A book's cover and a video's picture are fetched once, from the link kept with it, in the small size that is shown. They are kept in `pictures` beside the study data and never in this repository. A page does not wait for them. Until one is there, and when there is none, the app draws a cover of its own.

The link of a book's cover is set with `maths set book <number> cover=<link>`, or `maths set subject la cover=<link>` for the book of a course.

## What the rewrite had left out

The first build of this version cut all of this. It is back:

- covers of books and pictures of videos
- a page for a book: edition, description, level, chapters with pages, and which universities assign it
- lecture series and notes that the reading list has for a course
- all videos of a course, and the section each belongs to
- the calendar: a month, each day's courses, and what was done or is planned on a day
- the minutes of each part of a sitting
- what area a course belongs to, and its number at Harvard

It stays out that a day can be missed. The calendar shows where the list of turns would land if it is followed. Skip a day and everything after it moves along.
