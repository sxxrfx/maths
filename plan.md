# Study plan

Agreed 2026-12-13. Map of subjects: `roadmap.html`. Books: `books.md`.

## Goal
Pure mathematics, proof-based, from first proofs through the graduate core (PhD qualifying-exam level), then one or two research areas. Roughly four years: undergraduate core in 2–2.5 years, graduate core in about 2 more.

## Time
- 4–5 days a week, 2–3 blocks a day, 60–90 minutes each (about 8–13 hours a week). From 2026-12-21: 4 days, Monday to Thursday, 3 blocks a day (`maths schedule days` sets 3 to 7). The Friday review slot is set aside until the week grows again; the tutor's re-tests carry review meanwhile. Easing in from 2026-12-21: 1 block a day that week, 2 from 2026-12-28, all three from 2027-01-04, taking the courses in the week's order (Proofs, Linear Algebra, Calculus, Proofs, …). Proofs was done on 2026-12-15, so the queue starts at Linear Algebra (`maths block ahead 2026-12-21 1`): Mon Linear Algebra, Tue Calculus, Wed Proofs, Thu Linear Algebra. A block that cannot be done is pushed back one block (`maths block push`) rather than dropped, so no course loses its turn.
- Two main subjects plus one light subject at any time. Phase 1 is the exception: it has two light subjects, Calculus (Monday, block 3) and Group Theory (Wednesday, block 3), since Group Theory was added on 2026-12-13.
- Block 1: main subject A. Block 2: main subject B. Block 3 (when available): light subject or a tutoring session.
- Both main subjects appear on every study day.

## Method
- Textbook plus problem sets are the backbone; videos are supplements.
- Claude picks about 8–12 exercises per chapter, mixing routine and hard.
- Proofs go in `problem-sets/` as Markdown with LaTeX (photos of handwriting are fine) and are checked line by line.
- Stuck for 30–45 minutes: ask for a hint, not a solution; move on; come back later.
- About two Socratic tutoring sessions a week, one per main subject, plus on demand. State is saved in `tutor-state/`; say "resume <subject>" to continue.
- Review: the tutor's unannounced re-tests, plus one weekly slot rewriting key proofs from memory. No flashcard app.
- Prefer free legal editions where they are as good.

## Finishing a subject
Move on when about 70% of the chosen exercises are solved unaided and the tutor's final assessment is at level 4 of 5.

## Milestones
Measured in chapters finished, not dates. Every sixth week is catch-up and review.

## Sequence (provisional until the diagnostic)
| Phase | Main subjects | Light subject |
|---|---|---|
| 1 | Proofs & Logic (Velleman); Linear Algebra, proof-based (Axler) | Calculus (Spivak); Group Theory (Judson, chapters 1–6 and 9–15) |
| 2 | Real Analysis; Rings and Modules (abstract algebra after groups) | Multivariable calculus, ODE, then discrete maths and number theory |
| 3 | Measure & Integration, Complex Analysis, Topology; Fields & Galois Theory | Probability, Curves & Surfaces, PDEs & Fourier analysis |
| 4 | Graduate core: Functional Analysis, Smooth Manifolds, Algebraic Topology, Graduate Algebra, measure-theoretic Probability | |
| 5 | Advanced graduate subjects, then choose a research area | |

Every strand is studied through the graduate core before specialising.

## Courses
The phases are broken into 42 courses, matched to Harvard's course lists (introductory, upper level, graduate; links in `syllabus.md`). The store holds the list: `maths course list`, or the Courses page in the menu bar app. Harvard's pages name the courses but no textbooks, so each course's book comes from `books.md`. A course becomes a subject (`maths subject add`, then `maths course set <id> --subject <subject>`) when its turn comes.
