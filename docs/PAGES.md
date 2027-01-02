# What each page says

The first thing on a page is the largest, and there is one of it. That is the name of what the page is about: no number is as tall. The rest follows in the order it is wanted. A number has its unit or says what it counts, and nothing is on a page twice.

Page numbers are the ones printed in the book, and a press on them opens its file at that page. Every mention of a thing that has a page opens that page. A test in `tests/core/page.rs` walks all of them on the invented plan: none ends nowhere, and no plain text names a thing that has a page.

| Page | In this order |
|---|---|
| Today | The section to study, its pages and its minutes, and Start under them. While it runs, Finish and Stop stand in the same place. Beside it the books of the other courses, in the order of their turns. Then the parts of the sitting with their minutes: watch, read, solve, say it. Of a lecture longer than 20 minutes there is a quarter of an hour at a time, so that the exercises keep their share. A sitting has one video: once it was watched it stays there as watched, and the next one waits for the next sitting. What earlier sittings have read is not read again: that time goes to the exercises, and a line says how long the section has had so far. Then the contents of the book, what comes after this section, the week so far, where an outline is a block that is planned, as in the calendar, and open checks. A week with nothing studied and nothing planned is left out. A sitting with the tutor has no parts, so there is no row of them. Until every course has begun or one is finished, the placement check comes before what follows. After a session its end stands at the top, with the way to take it back or to end it the other way and keep its minutes, and to say that its video was watched. After a session was discarded, its minutes and the way to go on with it stand there until the page closes. A clock that has run for more than three hours was forgotten: the page says so, and its buttons record one block. When every course is finished it says that, and leads to the Planning tutor and to the courses that are next on the path |
| A day in the calendar | The month with each day's courses. Beside it the day, its time studied or planned, and a row for each session or turn with cover, section, course and pages, whether the section was finished then, how its check went and the note. A day to come that is empty says when the next block is |
| A course | Its name, how much of it is done, and large under it where you are, be it a section or a check. A course without a turn in the order says so. Its pages, Start, or the day it was finished and how its final assessment went. Under them a sentence on what the course is about, what it builds on, what it leads to and its phase. Of a course that has not begun that sentence comes right after the name. Then its chapters with their sections and pages, its books, its checks, its time and exercises with the sections they are in, the tutor's view of each skill, its videos and lectures, and the other books for it |
| A chapter | Its name, its pages, and how much of it is done. Then its sections, its check and the book |
| A section | Its name, its pages, Start, or the day it was done. Then its exercises, routine, medium and hard side by side, with the next one in yellow. Then in one row its video, or the course's next one while it is not done, what it builds on, what it leads to, and when it was studied |
| An exercise | How it went, its section and its pages, and the marks to give it. Then the others of the section |
| A book | Cover, title, the page you are on and a button that opens it there. Then why it is on the list, its chapters with pages, which page of its PDF has the printed 1, and who assigns it in which course and term |
| A video | Its picture, its name, its minutes and Watch. Then its section, and the others of the course. A series of lectures has the same page, with what is good about it, and Watch opens where it is on the web |
| A check | When it opens, or how it went and when. Start once it can be taken, then Passed and Not passed. Then each attempt, when there are several, and what it covers |
| Courses | The courses being studied, the next one first, with cover and progress. Then the whole path in phases. Last, the time so far and the last half year day by day |
| Books | The books being read and the page each is on, then the chosen one of every other course, finished or to come, with its author, by phase. The rest are on the pages of their courses, and a line says so |
| Videos | The videos of the courses being studied, with who made them and how long they are, the next one marked. Then the lectures of every other course, by phase |

The sentence on what a course is about and the courses it builds on are in `src/courses.txt`. A course that is added says it in its `note`.

While a session runs, every other page says so in yellow at the top, with its section and minutes, and that leads back to Today.

In a narrow window the columns go one under the other. Today then puts what comes next before the long contents. The calendar keeps the names of the courses in the month for as long as they fit, so below 1000 wide the day stands under it, and a day that is pressed comes into sight.

## Colours

| Colour | What it means |
|---|---|
| Yellow | Now: the section you are at, the button to press first, the day it is, how much of a part of the sitting has passed. As an outline, where another course stands |
| A pale outline | A block that is planned, in the week and in a small month |
| Blue | Done, what can be pressed, and the part of the sitting under way |
| Brown | The shelf, and the cloth of some drawn covers |
| Everything else | The ground: nearly black by night, paper by day |

How an exercise went is a shape as well: full is unaided, half full with a hint, an outline is unsolved, pale is to do.

## Pictures

A book's cover and a video's picture are fetched once, from the link kept with it, in the small size that is shown. They are kept in `pictures` beside the study data and never in this repository. A page does not wait for them. Until one is there, and when there is none, the app draws a cover of its own.

The link of a book's cover is set with `maths set book <number> cover=<link>`, or `maths set subject la cover=<link>` for the book of a course. A course that is given a book takes the cover the reading list has for it.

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
