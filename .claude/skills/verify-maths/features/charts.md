# Time and practice

A course sums up its time by the week and its exercises by how they went. All courses shows the last half year by day.

## Sub-features

- A column for each week with its exact value, the highest one lit.
- A square for each day, darker for more.
- Pointing at a part, or Left and Right, shows that part's value instead.
- How many exercises were unaided, with a hint, unsolved or to do, each with its own shape and word.

## How to get to it (user POV)

Open a course, or `All courses`.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run charts
```

It is proven when `log.txt` has a ✓ before each of these:

- the chart is one stop for Tab, on its highest column
- Left goes to the week before
- Tab goes on past the chart

## Gotchas

- The first time a course is opened its shapes rise for a second. Wait for them before a picture.
- `focus` in `maths state` names what the keyboard is on.
