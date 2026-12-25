# Changing the plan

Everything in the plan can be added, changed and removed by command.

## Sub-features

- `maths add|set|remove <kind>`; `maths help edit` lists the fields.
- The open page follows.
- Wrong fields and unknown sections are refused and change nothing.
- What is being studied cannot be removed.
- A course's book is a PDF or a web page, never a program.

## How to get to it (user POV)

By command.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run change-anything
```

It is proven when `log.txt` has a ✓ before each of these:

- removed
- the new book is listed
- what is being studied stays
- a program is not a book

## Gotchas

- Removing a course that has sessions needs `--again`.
