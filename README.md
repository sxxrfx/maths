# Maths

Open it, see the next section, study it, close it.

Maths keeps your place in four years of pure mathematics. Open it and it names one section, the pages to read, what that section needs and what it opens. Start puts your tutor and the book side by side. Finish records the time and moves on.

![Today's page, the calendar, a section and a book](docs/maths.jpg)

Your courses are a list, not a calendar. Miss a day, or a month, and the next section is still the next section. There is nothing to catch up on and nothing to repair.

## What is in it

- The next section, with one button to start it and one to finish it.
- A page for each course, chapter, section, exercise, book and video. Every name on a page opens what it names.
- Books with their covers, chapters and pages, and who assigns them. Videos with their pictures.
- A calendar: what you studied on each day, and where your list would land if you follow it.
- A check a few days after each chapter, taken with your tutor.
- The whole path, with the last half year day by day: 42 courses from first proofs to the graduate core, with 490 books and lecture series that ten mathematics departments assign for them.
- One reminder in the morning, if you ask for it.
- A small square in the menu bar, if you ask for it. Without it nothing runs while the page is closed.

It is one app of about 1.3 MB, it needs no account, and it listens on no network port. It asks the internet for covers and for the pictures of videos, once each, and works without them. Your study data is one text file on your Mac, copied once a day before the first change.

## Build it

You need macOS 14 or later, the Xcode Command Line Tools (`xcode-select --install`) and [Rust](https://rustup.rs).

```sh
git clone https://github.com/sxxrfx/maths && cd maths
app/build.sh
open dist/Maths.app
```

To use the commands from any folder, link them: `ln -s "$PWD/dist/Maths.app/Contents/Helpers/maths" ~/.local/bin/maths`.

Coming from the first version? The app offers to copy your record the first time it opens. The old file is only read.

## Commands

The app and the `maths` command are the same program working on the same file, so a change made in one shows in the other at once.

```console
$ maths
Tuesday 2 March, 1 of 3 done

Next: Linear Algebra
  2C Dimension
  Axler, pages 58 to 65

$ maths start
$ maths stop --finish
$ maths exercise mark la 2C 1 2 5 unaided
$ maths skill set la "Finding a basis" 3
```

`maths help` lists the rest. Add `--json` to any of them to read the answer from a program.

## For tutors that are programs

A planning thread agrees the order of courses, and one thread per course teaches it and records what happened. [CLAUDE.md](CLAUDE.md) tells them how.

They can also drive the app itself, without the pointer or the keyboard, whether or not it is open: `maths state` says what is on the page, `maths press "Start"` presses it, and `maths screenshot today.png` draws it.

## The rest of the folder

| | |
|---|---|
| `src/`, `tests/`, `app/` | The program, its tests, and how the app is put together. `./check` proves all of it |
| `plan.md`, `syllabus.md`, `books.md`, `videos.md`, `roadmap.html` | The plan of study |
| `resources/catalogue.json` | What ten departments assign, with a link to each page that says so |
| `docs/` | Why it is built this way, and what it weighs |

## License

[MIT](LICENSE). The catalogue names books and lectures and holds none of them. It links only to copies that are free from their authors or publishers.
