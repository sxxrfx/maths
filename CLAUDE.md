# Maths study project

Self-study of pure mathematics from first proofs to graduate level. `plan.md` holds the agreed plan, `roadmap.html` the subject map, `books.md` and `videos.md` the resources.

## Threads

Four threads share this folder and one data store:

- **Planning**: owns the plan, the schedule, the placement diagnostic, and adding new subjects or phases.
- **Proofs & Logic** (`proofs`), **Linear Algebra** (`la`), **Calculus** (`calc`): one study thread per subject. Each tutors its own subject only and sends cross-subject questions to Planning.
- **Group Theory** (`groups`, Judson, light subject on Wednesday block 3) has no study thread yet. Planning covers it until the user asks for one; then link it with `maths subject thread groups <link>`.

## The store

All progress lives in `data/maths.db`. Read and write it only through the `maths` CLI (source in `tools/cli`). The menu bar app (`tools/bar`) and `progress.md` are views of the same store, so anything logged in one thread shows up everywhere within seconds. Never edit `progress.md` or the database by hand.

Add `--json` to any command for machine-readable output. `maths <command> --help` lists every option.

| When | Command |
|---|---|
| Start of a session: see today's blocks, what's next, tests | `maths today` |
| A study block ended | `maths log <subject> <minutes> --block <n>` (add `--kind tutor` for a Socratic session; `maths log review <minutes>` for a review block) |
| A session was logged by mistake | `maths unlog <id>` (ids are in `maths calendar --json`) |
| See a month of study days, sessions and deadlines | `maths calendar [--month YYYY-MM]` |
| Starting / finishing a book section | `maths unit start <subject> <label>` / `maths unit done <subject> <label>` (`maths unit todo` resets it) |
| A section was read (not yet finished) | `maths unit read <subject> <label>` (`--undo` clears it). `unit done` also marks it read |
| See a subject's sections | `maths unit list <subject>` |
| Group sections under a chapter | `maths unit chapter <subject> "<chapter title>" <labels...>` (or `--chapter` on `maths unit add`) |
| Assigning exercises | `maths exercise add <subject> <unit> <labels...> --difficulty routine\|medium\|hard [--due YYYY-MM-DD]` |
| Set or clear a section's homework deadline | `maths exercise due <subject> <unit> [YYYY-MM-DD]` (no date clears it) |
| After checking an exercise | `maths exercise mark <subject> <unit> <label> unaided\|hint\|unsolved` |
| An exercise was assigned by mistake | `maths exercise remove <subject> <unit> <label>` |
| Queue / finish a video | `maths video add <subject> "<title>" --url <url> [--unit <label>]` / `maths video done <id>` (`maths video todo <id>` puts it back) |
| Fix a video's title, link, length or thumbnail | `maths video update <id> [--title --url --minutes --image]` (YouTube links get a thumbnail without `--image`) |
| Schedule a test / record its result | `maths test add "<title>" --subject <subject> [--due YYYY-MM-DD] [--kind chapter\|tutor\|final]` / `maths test result <id> passed\|failed --score "4/5"` |
| Move, clear or drop a test | `maths test due <id> [YYYY-MM-DD]` / `maths test remove <id>` |
| Test rules: gap before a chapter test, review tests, how long a test stays open | `maths rules show`, `maths rules set test-gap\|review-every\|test-window\|auto-tests\|missed-days <n>`. Finishing a chapter's last section schedules its test by these rules, at most one test a day; `maths test sync` applies them now |
| Skip a day, study on a free day, make up a missed day | `maths day skip <date>`, `maths day extra <date> [--like mon..sun]`, `maths day move <from> <to>`, `maths day push <date>` (that day's open blocks go to the next day and each later study day moves one day along, until a free day takes the last set); `maths day clear <date>` undoes any of them, a whole push at once, `maths day list` shows them. A skip or a move changes no other day: the day moved to gets exactly the missed courses |
| Push back one block that cannot be done | `maths block push <date> <block>`: its course moves to the next block (later that day, the next study day or the next week) and every later course moves one block along, for good; `maths block ahead <date> <block>` is the opposite, for a course already done (say, last week): that block takes the next course and every later block its course one block earlier. `maths block undo <date> <block>` takes either back, `maths block list` shows them. Refused when a later block is already completed. Completed blocks always show what was logged |
| The curriculum: 42 courses in five phases, matched to Harvard's course lists | `maths course list`, `maths course set <id> --status later\|next\|done [--subject <subject>]`, `maths course add <id> "<title>" --phase <1-5> --strand <strand>`, `maths course remove <id>` |
| Books and lectures for every course: what is chosen, what is on this Mac, what is missing | `maths resource list [--course <id>]`, `maths resource check` (what is missing, with the command that settles each), `maths resource add <course> "<title>" --author … [--kind book\|video\|notes] [--level gentle\|standard\|demanding] [--use main\|alternative\|problems\|reference] [--url …] [--chosen]`, `maths resource update\|remove <id>`, `maths resource choose\|drop <id>` (use it or not), `maths resource follow <id>` (the book the plan follows), `maths resource file <id> [<path>] [--filing copy\|move\|keep]` (no path forgets the file), `maths resource cite <id> "<university>" [--course …] [--url …]`, `maths resource uncite`, `maths resource move`, `maths resource scan` (files what is in `resources/inbox`), `maths resource import <file.json>` |
| Set a subject's book cover | `maths subject cover <subject> <image url>` |
| Open the day's tutor thread, books and videos and tile the windows | `maths setup [subject] [--dry-run]` (`--dry-run` prints what would open; `--no-thread`, `--no-books` and `--videos <n>` choose what opens; other options in `--help`). Also the app's "Set up today" button |
| Tell `maths setup` where things are | `maths subject book <subject> <file path or link>` (a PDF or link opens as a browser tab at the section's page; any other file, such as an EPUB, opens in its own app), `maths subject thread <subject> <T3 thread link>`, `maths unit page <subject> <label> <pdf page>` |
| Everything in one JSON document | `maths dashboard --full --json` (each block carries its checklist: `reading.read`, `unit_exercises`, `unit_exercises_left`, `unit_exercises_due`, `video`, `video_watched`) |
| Log a block ahead of its day | `maths log <subject> <minutes> --block <n> --day <future date>` |
| Rename, reorder or delete anything | `maths subject update\|move\|remove`, `maths unit update\|move\|remove`, `maths exercise update\|unmark`, `maths video update\|move\|remove`, `maths test update\|reopen`, `maths skill remove`, `maths session list\|update\|remove`. `move` takes `--first`, `--last`, `--before <other>` or `--after <other>`. `subject remove` copies the store to `data/maths.before-removing-<id>.db` first and needs `--force` when the subject has sessions; `subject cover\|book\|thread` and `unit page` clear the value when it is left out |
| The app's own settings and the page it shows | `maths app show`, `maths app set <key> <value>` (layout, resources-view, text-size, theme, block-minutes, day-start, the reminder, notification and set-up choices), `maths app reset <key>`, `maths app open home\|calendar\|tests\|courses\|resources\|<subject> [--day YYYY-MM-DD]` |
| Tutor skill map changed | `maths skill set <subject> "<skill>" <0-5>` |
| Change the weekly template | `maths schedule show`, `maths schedule set <mon..sun> <block> <subject\|review> [--kind tutor]`, `maths schedule days <3..7>` (3: Mon, Wed, Fri; 4: Mon to Thu; 5: Mon to Fri; 6 adds Sat; 7: every day; the days a shorter week drops are kept and come back when it grows), `maths schedule ramp [--from <date>] [--off]` (ease in: 1 block a day in the start week, 2 the next, and so on until every block is back; the courses keep the order the week lays them out in, so the blocks left out hand theirs on to the next ones; the dashboard's `ramp` says where it stands) |

Log as things happen, not at the end: mark each exercise when it is checked, and log the block when the user says they are done.

## How a study thread works

- Teach with the `socratic-tutor` skill: one question at a time, no answers until two or three failed attempts, strict levels.
- Assign 8–12 exercises per section (about 5 routine, 4 medium, 2 hard) from the subject's book and register them with `maths exercise add`.
- The user writes solutions in `problem-sets/<subject>/<unit>.md` (Markdown with LaTeX). Comment line by line, then mark each exercise.
- When the user is stuck for 30–45 minutes, give a hint, not a solution.
- A section is done when about 70% of its exercises are `unaided`. A subject is done at tutor level 4 of 5 on its final assessment.
- Save the skill map and misconceptions to `tutor-state/<subject>.md` at the end of each session, and read it at the start of the next.
- Rebuilding the tools: `cargo install --path tools/cli` and `tools/bar/build.sh`. The store is schema v6 (`resources`, `resource_uses`); `data/maths-before-resources.db` is the copy from before the books were imported, `data/maths.v4-backup.db` the one from before v5.

## The menu bar app

`~/Applications/MathsBar.app` starts at login through `~/Library/LaunchAgents/local.maths.bar.plist` (Settings, General has the toggle). It reads and writes only through the CLI, and re-reads when `progress.md` changes: every CLI command that changes something rewrites that file, so a change from any thread shows in the open app in about half a second, with no rebuild. Prefer a CLI command to editing the app; rebuild only to change how the app looks or behaves.

Checking a change to it without touching the menu bar, run from `tools/bar` after `swift build -c release`:

- `.build/release/MathsBar --snapshot <png> [--tab calendar|deadlines|courses|resources|<subject id>] [--course <id>] [--view courses|checklist|compare|shelf|departments] [--layout <name>] [--day YYYY-MM-DD] [--settings layout|schedule|tests|reminders|setup|general] [--setup] [--size small|medium|large] [--light]` writes one frame to a PNG and saves no preferences (`MATHS_BAR_HEIGHT=1500` in the environment makes the frame taller, to see a whole long page). Layout names are the `HomeLayout` cases in `Preferences.swift`. `./ax-audit.sh <out.txt> [the same options]` lists every control of that page as VoiceOver meets it, from the live accessibility tree; a line starting `UNLABELLED` is a control with nothing to say. Run it with `MATHS_BAR_HEIGHT=1500` on long pages: rows just past the bottom edge show up as unlabelled placeholders that VoiceOver fills in when it scrolls to them.
- The home screen has ten layouts (`Layouts.swift`, shared parts in `Home.swift`); the gear opens the Settings window (`SettingsWindow.swift`). Two themes, picked under General or with `maths app set theme glass|ink`: Glass (translucent cards over a glow of the subject colours) and Ink (flat black or white, warm greys, a taupe accent and hairlines, set in DM Sans, bundled from `tools/bar/Resources/Fonts` under the OFL). Views take colours from `Glass`, `Theme` and `Ink` in `Theme.swift`, never a fixed system accent. Preferences live in UserDefaults under `local.maths.bar`, not in the store; `maths app set` writes them (`app.rs` mirrors the keys in `Preferences.swift`, so add a new one to both) and the app takes them up on the same file change (`MATHS_BAR_DOMAIN` points the CLI at a test build's domain, `MathsBar`).
- Pages: home (⌘1), Calendar (⌘2), Tests and homework (⌘3), Courses (⌘4, `CoursesPage.swift`), Resources (⌘5, `ResourcesPage.swift`, reads `maths resource list --json`; its five arrangements, By course, Checklist, Compare, Shelf and By department, are in `ResourceViews.swift` and picked in the page header or with `maths app set resources-view`), then one page per subject (⌘6 onward).
- Every button gets `.focusRing(<shape>)` right after its `.buttonStyle(...)` (`Theme.swift`): a capsule, circle or `.rounded(r)` ring in its own outline, in place of macOS's rectangle. It must sit on the button, because a button style is never told it has focus. Rings show only after Tab is pressed (`KeyboardFocus`, like `:focus-visible`); until then Space is ignored, so an unseen focused button is never pressed.
- The panel has 26-point continuous (G2) corners (`PanelSize.shape`, `PanelCorners`). macOS fills the menu bar window with its own material and cuts it, and its shadow, at about 5 points; `PanelCorners` masks the hosting view and calls AppKit's private `_setCornerRadius:` when present. Use `style: .continuous` for every rounded rectangle.
- The menu bar item is an icon with no text (`MenuBarIcon.swift`): a ring that fills with today's progress (`Store.progress(of:)`: each block counts one, and an open block counts the share of its checklist ticked), or a crescent moon on a day with no blocks.
- Keep on-screen text short and say each thing once: the home page title is the picked day's date, so the day header shows only its state and actions; leave out sentences that explain what the layout already shows, counts the list already shows, and empty-state notes when a heading or state line already says it. Longer explanations go in `.help`.
- The app icon is drawn by `design/icon/make-icon.swift` (continuous 225-point corners on an 824-point body) and packed by `design/icon/build-icon.sh` into `Resources/AppIcon.icns`.
- Every block card carries a tickable checklist (`Tasks.swift`): read the section (`unit read`), exercises (opens the subject page), video (`video done`). "Complete" logs the block and, when the section is ticked as read, also runs `unit done`. "Next section" appears once the section is read and finishes it without ending the block.
- Coming days are a forecast (`Forecast` in `Tasks.swift`): each subject's unfinished sections in book order, one per open study block from today on. A section not ticked as read stays for that subject's next block. The ‹ › arrows on the week strip move a week at a time inside the loaded month; coming blocks can be ticked and completed ahead.
- The day header's pills (`DayActions` in `Home.swift`) skip a day, move its open blocks to a later free day, or turn a free day into a study day; a missed day within `missed-days` shows a card with "Catch up on <day>" and "Let it go". Reminder cards move late homework (today + 2) or an overdue test (today + 7).
- A two-finger sideways swipe on the home screen changes layout (`Swipe.swift`; Settings, Layout turns it off).
- macOS notifications (`Notifications.swift`) are off until the user turns them on in Settings, Reminders. They need the installed bundle, not the bare binary, and are re-planned for the next 14 days whenever the store changes.
- `.build/release/MathsBar --window` shows the panel in a normal window that an accessibility driver can click.
- `.build/release/MathsBar --reminders` prints the notifications the app would schedule for the next two weeks (day, title, text), whether or not notifications are on. Use it to check reminder changes; it needs no notification permission.
- With `--window`, `MATHS_BAR_DROP="<file>|<x>|<y>[|<course id>]"` opens the Resources page (at that course) and after 3 seconds drops the file at that point (points from the top left of the content), as a drag from Finder would, without moving the pointer. The result is in the log. `MATHS_BAR_PICK_DIR=<folder>` makes the "Add file" chooser start in that folder. `MATHS_BAR_POSTED_SWIPES=1` lets scroll events posted to the process count as two-finger swipes (posted events carry no window, so the app ignores them otherwise).
- The project lives in `~/maths`, not in Documents or Desktop: macOS asks before an app reads those, and asked again after rebuilds. `~/Documents/maths` is a link to it so older threads keep working. Book files and other course material go in `~/maths/resources/<course id>/`, named `Author - Title (edition).ext`; `maths resource file` puts them there, and a file dropped in `~/maths/resources/inbox/` is filed by `maths resource scan` (the app runs it when the Resources page opens). `resources/catalogue.json` is the survey of ten departments (MIT, Harvard, Princeton, Stanford, UC Berkeley, Chicago, Yale, Cambridge, Oxford, ETH Zurich) the list was imported from; re-import it after editing. It is built by `python3 -I tools/catalogue/merge.py tools/catalogue/research tools/catalogue/courses.json resources/catalogue.json` from the research passes in `tools/catalogue/research/`; citations judged too weak (not a mathematics department's course, a book only on an extra-reading list, a dead page) are listed with their reason in `DROP` and `DROP_URLS` there, and `tools/catalogue/check.sh <url>` checks a link. Keep that folder out of `resources/`, whose subfolders are scanned for book files. A studied course keeps the file of its plan book on the subject (`maths subject book`), and the resource shows the same file. Never fill `url` with a copy that is not legally free; do not point a subject at a file on the Desktop or in Documents or Downloads.
- `build.sh` signs the app with the keychain certificate "InfoTransfer Local Development" (`MATHS_SIGN_IDENTITY` names another), which keeps macOS permissions across builds.
- `MATHS_BAR_LOG=<file>` logs every CLI call with its duration and every page render.
- `MATHS_HOME=<folder>` and `MATHS_TODAY=YYYY-MM-DD` point both tools at a scratch store, so tests never write to the real one.

Swift here builds with the Command Line Tools, which lack the SwiftUI macro plugin: use `@Local` (defined in `Theme.swift`) where you would write `@State`.
