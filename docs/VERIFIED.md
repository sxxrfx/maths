# What was checked

`./check` proves everything that a change could have broken and remembers what it proved. Every feature that a user can reach has a page in `.claude/skills/verify-maths/features/`, and a test that carries its name.

| Part | What it proves | Takes |
|---|---|---|
| The rules | The order, the dates, the sums, what each page says and what a kill or a power cut leaves behind, on a disk in memory | half a second |
| The app | The 26 features in the real app, with keys, clicks, the wheel and its commands. One app is opened where nobody sees it, and a few more for how it starts and ends. Then many writers at once, ten kills while saving, the files of the first builds and of the old app on a real disk | one to two seconds |
| The model | Every order of the steps in which the record is changed, see below. Only when the model has changed | about a minute |

The quick build that is tested has Apple's frameworks taken out by `app/build.sh`, as the finished one has them, so a missing one shows here too.

## How long it takes

On one Mac, each measured once, build and all features included:

| | Before | Now | What is left |
|---|---|---|---|
| Nothing changed | 206 s | 0.04 s | Reading the files and comparing them with what was proven, five times |
| One line of the core changed | 252 s | 5.8 s | The rules and the app take about two seconds, and the rest is the Rust compiler and linker |
| From nothing | 234 s | 95 s | 77 s are the model, which tries 1.7 million states, and most of the rest is the compiler |

## Twenty planted faults

Each was put into a copy, alone, and the tests of before (84 of them and a run through the app of three minutes) and those of now were run on it.

| Fault | Feature | Before | Now |
|---|---|---|---|
| the sections that build on one are not found | next-section | a test | the rules |
| a clock left running all night counts as 30 hours | start-and-finish | a test | the rules |
| undo after `first` puts a turn back in the wrong place | do-another-first | a test | the rules |
| undo leaves the section finished | record-and-undo | a test | the rules |
| a check opens a day early | checks | a test | the rules |
| a section is secure with half of its exercises | exercises | a test | the rules |
| easing in begins with two blocks | study-days | a test | the rules |
| the charts' weeks begin on Sunday | charts | a test | the rules |
| a skill can have level 6 | skills | no effect | no effect |
| the data can start a program | change-anything | a test | the rules |
| the sum leaves out the length of the text | copies | a test | the rules |
| the day an exercise was marked is not brought in | import | a test | the app |
| a new name reaches the disk before the bytes | saving | **missed** | the rules |
| nobody waits for the others before writing | saving | a test | the app |
| the reminder comes a day late | reminder | a test | the app |
| closing the page ends the app also with the square | menu-bar | the run through the app | the app |
| Return presses nothing | keys-and-voiceover | the run through the app | the app |
| a tall page does not scroll | light-dark-and-tall | the run through the app | the app |
| a command does not reach the open page | live-update | a test | the app |
| AppKit is not loaded before it is used | open-and-close | the run through the app | the app |

Before, 18 were caught, four of them only by the run through the app. Now 19 are. The last one changes nothing, because the record itself refuses a level 6 too.

The new tests first missed the app that ends although its square is in the menu bar: the test had asked it something, and a question keeps the app open for ten minutes. It asks nothing now.

## Not proven

It needs the user's own screen, pointer or settings:

- a click on the square in the menu bar
- the banner of a reminder, and macOS asking whether Maths may send them. A stand-in for macOS got the right reminders
- a real login. macOS has the installed app on its list, and a start with the word that macOS sends at login put the square there and no page
- the tutor and the book side by side
- Show Study Data in Finder
- VoiceOver reading a page aloud
- that the keyboard is on the page when a person opens it, and the highlight under the pointer

The clock on an open page moves every 20 seconds, and no test waits for that.

## The promise

A finished session is recorded exactly once, and the order of what comes next is never lost, with the app and several tutors writing at the same moment and a kill at any step.

`MathsRecord.tla` in `.claude/skills/verify-maths-record/` is a model of the steps that the code takes. TLC tried every order of them: up to three writers, six commands in all, two kills or one power cut, on one day. Every promise held in all seven scopes, 1.7 million states. Nine copies, each without one thing the code does, broke the promise that this thing keeps.

The model is not the code. `./check` fails when one of the 24 functions it describes has changed since the two were compared. `tests/core/disk.rs` stops the code itself at every step of saving and turns over every single bit of the file, and plays any commands in any order against the same promises.

Making the model found three faults: two restores in one second lost a record, a tutor's `stop` or `undo` could reach another tutor's session, and undo could put a turn back in the wrong place. All three are fixed.

## Two reviewers

An Opus and a Fable each got the code and what it is for, and no opinion. A finding counted if a command showed it. They made 28, some of them the same. Each was run again here, and those that were right have a test that failed before the fix.

| Fault | Now |
|---|---|
| Damage to the first line of the file went unnoticed | It is noticed, and a copy is offered |
| Undo took back the session and left the result of its check | Both go |
| Starting a course moved it to the front, also when it was discarded | The order changes when a session is recorded |
| Undo after a new order brought back a turn of the old one | The new order stays |
| Undo of a session from the old app did not return its turn | It does |
| Removing the section being studied lost the running session | It is refused until the session has stopped |
| A missing book kept the tutor from opening, and the answer said the start had failed | The tutor opens, and the answer says what is missing |
| A link in the study data could start any program | Only web pages, tutor threads and books are opened |
| Side by Side could not be switched off | It can |
| A final assessment recorded by its number did not finish the course | It does |
| A course without sections could be finished | It is refused |
| A section finished with `--day` got today's date | It gets that day |
| The forecast named the final assessment before the chapter checks | The checks come first |
| Mistyped words, settings, ids and options were taken or ignored | They are refused, with what is allowed |
| `-h` or `--json` as a note was taken for an option | It is the note |
| `maths screenshot page.png` saved nowhere | It saves in the folder it was given in |
| Two sections with one name in two books had one control name | Each names its course |

One is left as it is, on purpose: a course that has no turn left in this round can be studied, and the order does not change. `docs/DECISIONS.md` says why.

## The numbers

`docs/BUDGET.md` has each with its limits, how it was measured and how much it varied.
