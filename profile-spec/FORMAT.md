# Klybbi sound pack format, version 1

A sound pack is one zip file with the sounds of one switch. The same file works in the Windows app and on the website. This repo owns the format, and the website keeps a copy.

```text
my-switch.zip
├── profile.toml
└── sounds/
    ├── key_down_1.wav
    └── ...
```

`profile.toml` must be at the top of the zip, not inside a folder. Other files, such as a license text, are allowed and ignored.

## Smallest example

```toml
format_version = 1
name = "My switch"
author = "Your name"
license = "Own recording"

[default]
down = ["key_down_1.wav"]
```

## Full example

```toml
format_version = 1
name = "My switch"
author = "Your name"
license = "CC0"
description = "Deep and soft."
credits = "Recorded from my own keyboard."
category = "thocky"

[default]
down = ["key_down_1.wav", "key_down_2.wav"]
up = ["key_up_1.wav"]

[groups.arrows]
down = ["arrow_down_1.wav"]
volume_percent = 80

[keys.Space]
down = ["space_down_1.wav"]
up = ["space_up_1.wav"]

[variation]
pitch_percent = 3
volume_percent = 10
```

## Fields

| Field | Needed | Value |
|---|---|---|
| `format_version` | Yes | `1` |
| `name` | Yes | 1 to 60 characters |
| `author` | Yes | 1 to 100 characters |
| `license` | Yes | 1 to 100 characters, such as `CC0`, `MIT` or `Own recording` |
| `description` | No | Up to 300 characters |
| `credits` | No | Up to 1,000 characters, and more than one line is fine |
| `category` | No | `creamy`, `thocky`, `clacky`, `clicky` or `quiet` |

The file is saved as UTF-8 text.

## Sliders

A sound that was designed in Klybbi also says which sliders made it, so people can change it later:

```toml
[design]
version = 1
depth = 45
click = 0
body = 25
spring = 4
length = 45
softness = 38
```

All seven are needed, and `DESIGN.md` says what they mean. An app plays the sounds in the pack and never makes them again from the sliders, unless someone moves one. If anything in `[design]` is wrong or newer than the app, the pack still plays, but its sliders are left out with a note.

## Sounds for keys

`[default]`, `[groups.<name>]` and `[keys.<name>]` all have the same fields, and each one is optional. Only `down` in `[default]` is needed, with at least one sound.

| Field | Value | If it's nowhere |
|---|---|---|
| `down` | Sounds for pressing the key | Not allowed |
| `up` | Sounds for letting it go | Silent |
| `volume_percent` | 0 to 200 | 100 |
| `pitch_percent` | -50 to 100. 0 is unchanged, 100 plays twice as fast | 0 |

- **Each field is looked up separately:** first in the key, then in its group, then in the default. So a key can change only its pitch and keep everything else.
- **An empty list is silent:** `up = []` means no sound, and the search stops there.
- **More than one sound:** a random one is played, but never the same one twice in a row.
- **A key that isn't in the list below** uses the default.

`[variation]` makes each press a little different, up or down. `pitch_percent` is 0 to 20, normally 3. `volume_percent` is 0 to 50, normally 10.

Apps also make typing sound like fingers: fast typing and little fingers are a bit softer, and a soft press is a bit duller. That is part of the app, not of the pack.

## Sound files

- WAV, 48 kHz, 16-bit, mono
- At most 5 seconds each, and never empty
- The click starts right away, because silence at the start is heard as delay
- Loudest point at about half of the maximum, so many keys together stay clean
- File names of up to 64 letters, numbers, spaces, `-`, `_` and `.`, starting with a letter or number and ending in `.wav`. In `profile.toml`, write only the name, without `sounds/`.

## Limits

| What | At most |
|---|---|
| The zip | 25 MB |
| All sounds together, unpacked | 20 MB |
| `profile.toml` | 256 KB |
| Files in the zip | 1,000 |

An app must count these while unpacking, because the sizes written in a zip can be wrong. It must never write a file from a pack to a path that the pack chooses.

## Key names

The names are the same as `KeyboardEvent.code` in web browsers. They mean a place on the keyboard, not a letter: `KeyQ` is the key next to Tab in every language.

| Group | Keys |
|---|---|
| `letters` | `KeyA` to `KeyZ` |
| `numbers` | `Digit0` to `Digit9` |
| `symbols` | `Backquote` `Minus` `Equal` `BracketLeft` `BracketRight` `Backslash` `Semicolon` `Quote` `Comma` `Period` `Slash` `IntlBackslash` `IntlRo` `IntlYen` |
| `editing` | `Space` `Enter` `Backspace` `Tab` |
| `modifiers` | `ShiftLeft` `ShiftRight` `ControlLeft` `ControlRight` `AltLeft` `AltRight` `MetaLeft` `MetaRight` `CapsLock` `ContextMenu` |
| `arrows` | `ArrowUp` `ArrowDown` `ArrowLeft` `ArrowRight` |
| `navigation` | `Insert` `Delete` `Home` `End` `PageUp` `PageDown` |
| `function` | `Escape` `F1` to `F24` `PrintScreen` `ScrollLock` `Pause` |
| `numpad` | `NumLock` `Numpad0` to `Numpad9` `NumpadAdd` `NumpadSubtract` `NumpadMultiply` `NumpadDivide` `NumpadDecimal` `NumpadComma` `NumpadEqual` `NumpadEnter` |
| `media` | `AudioVolumeUp` `AudioVolumeDown` `AudioVolumeMute` `MediaPlayPause` `MediaStop` `MediaTrackNext` `MediaTrackPrevious` `MediaSelect` `LaunchMail` `LaunchApp1` `LaunchApp2` `BrowserBack` `BrowserForward` `BrowserRefresh` `BrowserStop` `BrowserSearch` `BrowserFavorites` `BrowserHome` |

`MetaLeft` and `MetaRight` are the Windows keys. `ContextMenu` is the menu key.

## Problems

An app refuses a pack with one of these codes, and explains it in plain words.

| Code | Problem |
|---|---|
| `not-a-zip` | Not a zip, or a damaged one |
| `too-big` | Over one of the limits above |
| `no-profile` | No `profile.toml` |
| `profile-in-folder` | `profile.toml` is inside a folder |
| `broken-profile` | Not valid TOML, not UTF-8, a needed field is missing, or a field has the wrong type |
| `newer-version` | Made for a later format. Checked before anything else in `profile.toml` |
| `wrong-value` | A text is empty or too long, or a number is out of range |
| `no-default-sound` | No `down` sound in `[default]` |
| `bad-file-name` | A sound name breaks the rules above |
| `missing-sound` | A sound isn't in the `sounds` folder |
| `bad-sound` | Not a WAV, or not 48 kHz, 16-bit, mono |
| `sound-too-long` | Longer than 5 seconds |

Unknown fields, groups, keys and categories are **not** a problem. They are skipped with a note, so a later version can add new ones without breaking older apps.

## Changing the format

- New optional fields, keys, groups and categories can be added to version 1, because older apps skip them.
- Anything that changes what an existing pack sounds like, or that older apps can't safely skip, needs `format_version = 2`. Every app keeps reading version 1.

## Test packs

`test-zips/good` must load. `test-zips/broken` must be refused with the code at the start of the file name, up to the first dot. Every app runs both sets in its automated tests.

They are made by `core/examples/make_test_zips.rs`. The sounds in them are made-up clicks, free to use for anything (CC0).
