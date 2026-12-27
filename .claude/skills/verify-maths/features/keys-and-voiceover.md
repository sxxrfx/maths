# Keyboard and VoiceOver

Everything on a page can be reached and pressed without a mouse, and has a name.

## Sub-features

- Tab, Shift-Tab, Up and Down move; Left and Right go through a map or chart; Return and Space press; Escape closes.
- Every text and control has a name in the accessibility tree.

## How to get to it (user POV)

On any page.

## How it is checked

`keys_and_voiceover` in `tests/app.rs`:

```
cargo test --test app -- keys-and-voiceover
```

## Gotchas

- Keys and the wheel go to the trial app alone, through the `input` that the app takes on its socket, and only an app opened with `MATHS_OPEN=off` takes them. That the window has the keyboard when a person opens it is not proven here.
