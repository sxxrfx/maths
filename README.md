<p align="center">
  <a href="https://sxxrfx.github.io/maths/"><img src="site/media/hero.svg" width="100%" alt="Maths: a study planner for pure mathematics, in your menu bar. A ring around an integral sign fills in three steps as the day's blocks are finished."></a>
</p>

<p align="center">
  <strong>Learn pure maths one block at a time.</strong><br>
  A macOS menu bar app that plans each day from first proofs to the graduate core,<br>
  keeps the books and lectures ten top departments assign in one place,<br>
  and comes with a CLI your AI tutor can drive.
</p>

<p align="center">
  <a href="https://sxxrfx.github.io/maths/"><img alt="Website" src="https://img.shields.io/badge/website-sxxrfx.github.io%2Fmaths-d2549a?style=flat-square"></a>
  <img alt="macOS 14+" src="https://img.shields.io/badge/macOS-14%2B-d2549a?style=flat-square&logo=apple&logoColor=white">
  <img alt="SwiftUI" src="https://img.shields.io/badge/app-SwiftUI-d2549a?style=flat-square&logo=swift&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/CLI-Rust-d2549a?style=flat-square&logo=rust&logoColor=white">
  <img alt="SQLite" src="https://img.shields.io/badge/store-SQLite-d2549a?style=flat-square&logo=sqlite&logoColor=white">
  <img alt="MIT license" src="https://img.shields.io/badge/license-MIT-d2549a?style=flat-square">
</p>

<p align="center">
  <a href="https://sxxrfx.github.io/maths/">Website</a> ·
  <a href="#install">Install</a> ·
  <a href="#the-cli">CLI</a> ·
  <a href="#built-for-ai-tutors">AI tutors</a> ·
  <a href="site/media/demo.mp4">Demo video (MP4)</a>
</p>

<p align="center">
  <img src="site/media/demo.gif" width="900" alt="Demo: clicking the ring in the menu bar opens the day's plan. The first block is marked complete and the ring fills by a third. In a terminal, maths log la 75 --block 2 logs the second block and the app updates at once. Then the calendar, tests, courses, books, departments and a subject page are shown in turn.">
</p>

<p align="center"><sub>Click the ring → study the block → tick it off. The CLI changes the same store, so the app follows along. <a href="site/media/demo.mp4">MP4 version</a>.</sub></p>

## What it does

| | |
| --- | --- |
| <img src="site/media/shots/today.webp" alt="The Today page: three study blocks, a test reminder and the week's hours"> | **Today, at a glance.** The ring in the menu bar fills as you finish each block. Each block names the section to read and the exercises due. Complete it, skip it, move the day to Saturday or push everything back a day. |
| <img src="site/media/shots/calendar.webp" alt="The calendar: a month of study days, sessions and deadlines"> | **A plan that bends.** A month of study days, logged sessions and deadlines. Miss a day and every later block, test and homework date moves with it. |
| <img src="site/media/shots/tests.webp" alt="Tests and homework with due dates"> | **Tests on a schedule.** Chapter tests and tutor checks are set by rules you choose. Open exercises come back as homework with a due date. |
| <img src="site/media/shots/courses.webp" alt="The curriculum: 42 courses in four phases"> | **The whole curriculum.** 42 courses in four phases, from proofs and linear algebra to measure theory and algebraic topology. |
| <img src="site/media/shots/departments.webp" alt="What ten departments assign for a course"> | **What ten departments assign.** For each course, the books MIT, Harvard, Princeton, Stanford, Berkeley, Chicago, Yale, Cambridge, Oxford and ETH Zurich use, with a link to the page that names each one. |
| <img src="site/media/shots/shelf.webp" alt="The book shelf: covers marked gentle or demanding"> | **Every book and lecture.** 407 books and 83 lecture series, marked gentle or demanding, free online or already on your Mac, with the one your plan follows. |
| <img src="site/media/shots/subject.webp" alt="A subject page with chapters, exercises and videos"> | **A page per subject.** Chapters, every exercise and how it went, the next lecture video and the tutor's skill levels from 0 to 5. |

It also has ten home layouts (swipe with two fingers to change), light and dark mode, notifications on study days and a **Set up today** button that puts your tutor thread on Desktop 1, the next video on Desktop 2 and the book, open at the right page, on Desktop 3, each filling the screen.

<p align="center">
  <img src="site/media/layouts/timeline.webp" width="24%" alt="Timeline layout">
  <img src="site/media/layouts/focus.webp" width="24%" alt="Focus layout">
  <img src="site/media/layouts/weekBoard.webp" width="24%" alt="Week board layout">
  <img src="site/media/layouts/dashboard.webp" width="24%" alt="Dashboard layout">
</p>

## The CLI

The app and the `maths` CLI share one SQLite store in `data/maths.db`. Anything the app shows, the CLI can change, and the open app updates in about half a second. Every command takes `--json`.

```console
$ maths today
Tuesday 2027-01-19
Week: 3h 45m of 18h 45m · 3/15 blocks · streak 22 days

Blocks today
  [ ] 1 study  Proofs & Logic · read 3.4 Proofs Involving Conjunctions and Biconditionals · 7 exercises open
  [ ] 2 study  Linear Algebra · read 3F Duality
  [ ] 3 tutor  Proofs & Logic · read 3.4 Proofs Involving Conjunctions and Biconditionals · 7 exercises open

$ maths log proofs 90 --block 1
logged 90 min of proofs on 2027-01-19
$ maths unit done proofs 3.4
proofs 3.4 done
$ maths skill set proofs induction 4
proofs · induction: level 4/5
$ maths app set layout focus
layout is now focus
$ maths app set theme ink
theme is now ink
```

| To | Run |
| --- | --- |
| See today, the week and what is due | `maths today` |
| Log a finished block | `maths log <subject> <minutes> --block <n>` (add `--kind tutor` for a tutor session) |
| Read and finish sections | `maths unit read <subject> <label>`, `maths unit done <subject> <label>` |
| Set and grade exercises | `maths exercise add <subject> <unit> 1 2 3 --difficulty medium`, `maths exercise mark <subject> <unit> 2 unaided\|hint\|unsolved` |
| Tests | `maths test add`, `maths test result`, `maths test sync` (schedules what the rules call for), `maths rules` |
| Move days | `maths day skip\|move\|push <date>`, `maths day extra`, `maths schedule set wed 3 groups`, `maths schedule days 4` |
| Push back a block | `maths block push <date> <block>`: its course takes the next block and every later course moves one along; `maths block ahead` moves every course a block earlier when one was already done; `maths block undo` takes either back |
| Ease in | `maths schedule ramp`: 1 block a day this week, 2 the next, then all of them, with the courses kept in order; `--off` stops it |
| Lectures | `maths video add`, `maths video done <id>` |
| Curriculum and books | `maths course list`, `maths resource list --course <id>`, `maths resource file <id> <path>` |
| The app | `maths app show`, `maths app set <key> <value>`, `maths app open calendar` |
| Open the day's thread, video and book, one desktop each | `maths setup` |

`maths help <command>` covers the rest, including renaming, reordering and removing anything.

## Built for AI tutors

Maths was built to be run by agents as much as by hand. [`CLAUDE.md`](CLAUDE.md) (also `AGENTS.md`) tells an agent how the project works:

1. **Plan.** A planning thread owns the schedule, the rules for tests and making up missed days, and the curriculum.
2. **Tutor.** One study thread per subject teaches Socratically, sets exercises with `maths exercise add` and grades them.
3. **Record.** At the end of a block the tutor runs `maths log`, `maths unit done` and `maths skill set`. The ring fills in your menu bar and `progress.md` is rewritten for any tool that reads plain text.

The store is never edited by hand, so every thread, the app and the CLI always agree.

## Install

You need macOS 14 or later, the Xcode Command Line Tools (`xcode-select --install`) and [Rust](https://rustup.rs).

```sh
git clone https://github.com/sxxrfx/maths ~/maths && cd ~/maths
cargo install --path tools/cli         # the maths CLI
sh tools/setup.sh                      # fills an empty store with the whole plan
tools/bar/build.sh                     # builds MathsBar.app into ~/Applications
open ~/Applications/MathsBar.app
```

The project expects to live in `~/maths`. `setup.sh` adds the four first subjects with their chapters and videos, the weekly schedule, the 42 courses and the catalogue of 490 books and lecture series. The app turns on launch at login the first time it runs; the toggle is in Settings, General.

Book files are not included. Put your own copies in `resources/<course id>/`, or drop them in `resources/inbox/` and the Resources page files them.

### Make it yours

- **Your own subjects:** `maths subject add`, `maths unit add` and `maths video add`, or edit `tools/seed*.sh` before running `setup.sh`.
- **Your own schedule:** `maths schedule set <day> <block> <subject>` and `maths rules`.
- **Another catalogue:** `resources/catalogue.json` is built from the research passes in `tools/catalogue/` by `python3 -I tools/catalogue/merge.py`; re-import it with `maths resource import`.

## Project layout

| Path | What it is |
| --- | --- |
| `tools/cli/` | The `maths` CLI, in Rust. The only thing that writes the store |
| `tools/bar/` | MathsBar, the SwiftUI menu bar app. `build.sh` builds, signs and installs it |
| `tools/setup.sh`, `tools/seed*.sh` | Fill an empty store with the plan |
| `tools/catalogue/` | The survey of ten departments behind the book catalogue, and the script that merges it |
| `tools/demo/` | How the demo video, banner and screenshots on this page were made |
| `site/` | The website, deployed to GitHub Pages by `.github/workflows/pages.yml` |
| `CLAUDE.md` | Instructions for agent threads, including every CLI command |
| `plan.md`, `syllabus.md`, `books.md`, `videos.md`, `roadmap.html` | The study plan, the undergraduate to graduate syllabus, recommended books, lecture series and a dependency map of every subject |
| `data/`, `progress.md`, `notes/`, `problem-sets/`, `tutor-state/` | Your own store and study work, created as you go and kept out of git |

## How the demo was made

The video, the screenshots and the banner are drawn from the real app. `tools/demo/seed.py` fills a scratch store with five weeks of study, `MathsBar --snapshot` renders each page to a PNG from that store, and `tools/demo/render.swift` composes the frames (menu bar, cursor, terminal and captions) and pipes them to ffmpeg. See [`tools/demo/README.md`](tools/demo/README.md).

## License

[MIT](LICENSE). The catalogue lists books and lectures with links to the course pages that assign them. It contains no book files, and links only to copies that are free from their authors or publishers.
