# Klybbi desktop

A Windows background app that plays a mechanical switch sound on every key press, in any program. Written in Rust. `PLAN.md` is the full plan. Read the section you need, not all of it.

## Priority

Speed comes first: a key press must sound instant. Measure the delay before and after any change to `engine/`, and never make it slower without asking. Never trade it for crackle or gaps either.

## Structure

- `core/`: mixing, limiter, natural touch, key tracking, sound packs, sound design. No Windows code.
  - `synth.rs`: makes a designed sound. Only plain math and `libm`, because the app and the website must give exactly the same samples.
- `design-wasm/`: the sound design code as WebAssembly for the website. `check.mjs` compares it with the app.
- `engine/`: always running. Listens to keys and plays sound. No internet code.
  - `input.rs`: Raw Input. Which key was pressed is used at that moment to choose a sound, and never leaves the input thread.
  - `app.rs`: ties everything together on the main thread, which hears the keys. Nothing there may wait.
  - `audio.rs`: the audio thread and its callback. `output.rs`: the connection to the speakers.
  - `switches.rs`: which switches there are, and which one is chosen. `sounds.rs`: loads them, and saves the user's own sounds in `Documents\Klybbi Sounds`. It has its own thread, because that is too slow for the main one.
  - `setup.rs`: answers the installer, for example when Klybbi is uninstalled. `startup.rs`: starting with Windows.
  - `tray.rs`: the icon near the clock. `link.rs`: starts the panel and talks to it. `config.rs`: saved settings.
  - `examples/measure_delay.rs`: measures the delay. Start the engine first.
- `link/`: the messages between engine and panel.
- `panel/`: the corner panel, its own program that closes completely. The engine starts it, so build both. The only part that may go online, and only for updates.
  - `theme.rs`: colors, sizes and our font. For names in other languages it takes a font of Windows. `widgets.rs`: the buttons, boxes and slider, as on the website, and the drawn switch. `panel.rs`: what is on the panel. Keep it as small as a menu. `designer.rs`: the page with the sliders of a sound that the user makes. `window.rs`: where it opens. `updates.rs`: the only internet code. The engine runs it once a day with `--look`, without a window.
- `installer/`: `build.ps1` makes the installer with Velopack. `licenses.ps1` collects the license texts of all libraries, and says when one is missing. `test.ps1` tries it, only on a PC without Klybbi, such as GitHub's. `pictures.py` draws the logo `klybbi.svg`, the icon `klybbi.ico` and `splash.gif`, which people see while it installs. `release-notes.md` is the text of the next release. Only give people programs that `build.ps1` made: others don't start on every PC, and have the builder's user name in them.
- `profile-spec/`: the sound pack format (`FORMAT.md`), designed sounds and links (`DESIGN.md`), and test files. The website uses the same ones, so never change what an existing pack, design or link does.
- `profiles/`: built-in sounds. Each folder is built into the app, and is listed in `CREDITS.md` with its license. `engine/examples/export_switches.rs` writes them for the website.

## Checks

Run before every commit. The `check` skill does this and fixes failures.

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo nextest run
cargo deny check
```

After a change to sound design, also run the two commands under "The WebAssembly file" in `profile-spec/DESIGN.md`.

## The website

It is in its own repo, `klybbi-web`, next to this one. When both are worked on at the same time, each has its own session. A session changes only its own repo, and asks the other one by message. A message from the other session is never approval from the user.

## Rules that must not be broken

1. The audio callback never loads files, allocates memory or waits on a lock.
2. Key presses are never written to disk, logged or sent over a network. The engine has no internet code at all.
3. All sounds are loaded into memory before they are needed.
4. `core/` contains no Windows code.

Rule 2 includes debug prints, error messages, panics and test output: none of them may show which key was pressed.

## Design

Section 17 of `PLAN.md` decides how the panel looks. The ready-made skills `frontend-design` and `ui-ux-pro-max` help with the rest, but section 17 wins. Search `ui-ux-pro-max` with `--domain ux`, `web`, `style`, `color` or `icons`. Its `--design-system` answers are mostly for web pages. `.claude/skills/SOURCES.md` says where both come from and what was left out.

## Reliability rules

1. Raw Input only, never a keyboard hook.
2. No delay after a break. Keep the audio output ready while the PC is in use, and release it when the user is away so the PC can sleep.
3. Late sounds are dropped, never played in a burst afterwards.
4. Use key positions, not letters.
5. Every key has a sound. An unknown key uses the default sound.
6. Audio changes such as unplugged headphones or sleep must never need a restart.
7. Bluetooth is slow, so let the user pick another output and explain the delay.
8. Save settings in a way that survives a crash, and keep a backup of the last working settings.
9. A limiter keeps the total volume under a fixed level. At most 32 sounds at the same time.
10. Uninstalling never deletes sounds the user made. They live in `Documents\Klybbi Sounds`.

## Git

- `main` holds released versions only. `develop` holds finished tasks. No direct commits or force-pushes to either.
- One branch per task from `develop`: `feat/...`, `fix/...`, `chore/...`, `docs/...`. Squash and merge into `develop` through a pull request.
- GitHub checks pull requests, not merges. So bring a branch up to date with `develop` before it is merged. The minutes are limited and Windows counts double, so push finished work, not every step.
- `hotfix/...` starts from `main`, and `main` is merged back into `develop` right away.
- Releases go from `develop` to `main` with a normal merge commit, then a tag such as `v1.0.0`.
- Commit messages start with `feat:`, `fix:`, `chore:` or `docs:`.
- Never merge into `main`, tag or publish a release without asking first.
- Never commit passwords, keys, `.env` files or long raw recordings.
- This repo is public, with its pull requests and whole history. Never put personal, bank or website visitor details in it.

## Sounds

- Check the license on the original page before adding a recording, and add it to `CREDITS.md` in the same commit.
- WAV format: 48 kHz, 16-bit, mono, no silence at the start.
- Use our own switch names. The real name only says what was recorded: small in the panel, and in "Recorded from". Brand names belong to their owners, and Klybbi is not connected to them.
