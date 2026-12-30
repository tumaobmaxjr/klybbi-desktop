# Designed sounds, version 1

A designed sound is made from six sliders. The app and the website use the same code from `core/`, so the same values give exactly the same sound in both.

Everything is generated. No recordings are used, so people own what they make and need no credits.

## The sliders

Each value is a whole number from 0 to 100, always in this order.

| Slider | 0 | 100 |
|---|---|---|
| `depth` | Light and high | Deep and low |
| `click` | Smooth | Sharp click |
| `body` | Solid | Hollow case |
| `spring` | None | Metallic ping |
| `length` | Short and tight | Long and soft |
| `softness` | Hard plastic | Cushioned |

The result is a normal sound pack (see `FORMAT.md`), with its own sounds for Space, Enter, Backspace and letting go of a key. Its `[design]` holds the sliders, so people can change it later.

`designs.json` has:

- `starting_points`: one design for each sound group.
- `surprise`: the lowest and highest value that **Surprise me** may pick for each slider.
- `checks`: designs with a number for their sounds. `sound` is the CRC-32 of all WAV files of the pack, one after the other. If a number is different, the sound is different.

It is made by `cargo run --release -p klybbi-core --example make_designs`.

## Versions

A design keeps its sound forever. If a released sound has to change, that becomes a new version, and the old one stays in the code. So old links and saved designs always sound the same.

## Links

A link holds the sliders and a name, never any sound:

```
https://<website>/design#v=1&depth=45&click=0&body=25&spring=4&length=45&softness=38&name=My%20sound
```

Everything is after the `#`, so it is never sent to a server.

Treat every link as untrusted. Check the parts in this order:

1. Leave out the `#` and split the rest the way web forms do (`URLSearchParams`): `&` between fields, `=` between name and value, `+` is a space, and `%2B` is a plus.
2. `v` must be there exactly once, and be a whole number from 1. If it is higher than the newest version you know, say that the link needs a newer version, and stop. Otherwise a mistake below means the link is broken.
3. All six sliders must be there exactly once. Each is a plain whole number from 0 to 100, written with digits only and without extra zeros: `7`, not `07`, `7.0`, `+7` or `7e0`. `v` follows the same way of writing.
4. `name` may be left out. If it is there, it must be there only once and follow the rule for `name` in `FORMAT.md`: 1 to 60 characters, no control characters, and not only spaces. Always show it as plain text, never as HTML.
5. Ignore every other field.

A broken link never makes a sound and never changes a slider. `design-links.json` has links for each rule: `good` with the values and name they must give, `broken`, and `newer`.

## The WebAssembly file

```bash
cargo build --release -p klybbi-design --target wasm32-unknown-unknown
node design-wasm/check.mjs
```

This makes `target/wasm32-unknown-unknown/release/klybbi_design.wasm`. The second command checks that it sounds exactly like the app. The file needs no imports.

| Export | What it does |
|---|---|
| `memory` | Where the result is |
| `version()` | The newest design version it knows |
| `make(version, depth, click, body, spring, length, softness)` | Makes the sound pack and returns its size in bytes, or 0 for an unknown version or a value over 100 |
| `result()` | Where the pack starts in `memory`. Copy it before the next `make`, because then it is gone |

The pack is a zip without compression. Check that values are whole numbers before calling `make`, because WebAssembly turns 1.5 into 1 without an error.
