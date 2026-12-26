# Keyboard and VoiceOver

Everything on a page can be reached and pressed without a mouse, and has a name.

## Sub-features

- Tab, Shift-Tab, Up and Down move; Left and Right go through a map or chart; Return and Space press; Escape closes.
- Every text and control has a name in the accessibility tree.

## How to get to it (user POV)

On any page.

## Driving it with verify.py

```
.claude/skills/verify-maths/verify.py run keys-and-voiceover
```

It is proven when `log.txt` has a ✓ before each of these:

- every control and text has a name
- Escape closes

## Gotchas

- `verify.py` sends keys and the wheel to the trial app alone, and only an app opened with `MATHS_OPEN=off` takes them that way. That the window has the keyboard when a person opens it is not proven here.
