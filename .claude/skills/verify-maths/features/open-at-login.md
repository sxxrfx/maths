# Open at Login

The app can open at login.

## Sub-features

- The menu offers it.
- `maths login` says whether it does, and `maths login on|off` changes it.

## How to get to it (user POV)

Settings, Open at Login, or `maths login on`.

## How it is checked

`open_at_login` in `tests/app.rs`:

```
cargo test --test app -- open-at-login
```

## Gotchas

- It changes the user's real login items. An app opened with `MATHS_OPEN=off` refuses to, so this proves all but the login itself.
