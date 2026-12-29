<img src="installer/klybbi.svg" width="96" alt="The Klybbi logo: a small white blob with two eyes on a black square">

# Klybbi

Klybbi plays a mechanical switch sound on every key press, in any Windows program. It is free, without ads, an account or anything locked.

**[Download the newest version](https://github.com/tumaobmaxjr/klybbi-desktop/releases/latest)** for Windows 10 and 11. That page also says how to install, update and remove it. It is still an early version, so please tell us what doesn't work.

**[Hear the switches first](https://klybbi.pages.dev)** on the website. You can type there, and make your own sound.

- Mechanical switches, all recorded from real ones, a little different each time, as on a real keyboard
- Made to sound instant, without crackle
- Lives beside the clock. A click opens a small panel with the switches and the volume.

It is silent while you type in a program that runs as administrator, because Windows doesn't let it hear those keys.

## Is it a keylogger?

No. It has to hear every key to play a sound, so please don't just believe us:

- Which key you pressed is used at that moment to choose a sound. It is never saved, logged or sent. See [`engine/src/input.rs`](engine/src/input.rs).
- The program that hears the keys has no internet code at all. [`installer/build.ps1`](installer/build.ps1) stops if it finds any, and [`deny.toml`](deny.toml) bans the usual libraries.
- A second program, which never hears the keys, asks GitHub once a day for a new version. Nothing is installed without a click, and **Look for updates** in the icon's menu turns it off. See [`panel/src/updates.rs`](panel/src/updates.rs).

## Build it

You need Windows, [Rust](https://rustup.rs) and the Visual Studio Build Tools.

```
cargo build --release
target\release\klybbi-engine.exe
```

`cargo test` runs the tests. [`CLAUDE.md`](CLAUDE.md) explains the folders and [`PLAN.md`](PLAN.md) is the full plan. [`profile-spec/FORMAT.md`](profile-spec/FORMAT.md) describes sound packs.

## Help

Found a problem or have an idea? [Tell us here](https://github.com/tumaobmaxjr/klybbi-desktop/issues/new/choose). Please do that before a pull request too, so nobody works for nothing.

## Code signing policy

Klybbi isn't signed yet, so Windows doesn't know who made it. We want to apply for this:

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- **Committers and reviewers:** [tumaobmaxjr](https://github.com/tumaobmaxjr)
- **Approvers:** [tumaobmaxjr](https://github.com/tumaobmaxjr), who approves every release before it is signed
- **How it is built:** GitHub builds every release from the public code here. See [`installer.yml`](.github/workflows/installer.yml).
- **Privacy:** Klybbi never saves or sends key presses. It only goes online to ask GitHub for new versions, and you can turn that off. See the [privacy policy](https://klybbi.pages.dev/privacy).

## License

The code is under the [GNU General Public License, version 3](LICENSE): you may use, change and share it, and if you share your version, you must share its code too.

It doesn't give the right to use the name Klybbi, the mascot or the logo for your own version. Please choose your own.

The recordings and the font belong to the people who made them and keep their own licenses. They are listed in [`CREDITS.md`](CREDITS.md).
