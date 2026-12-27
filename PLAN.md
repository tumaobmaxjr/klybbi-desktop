# Klybbi: Project Plan

**Name:** Klybbi (say "KLIB-ee"). Decided on December 26, 2026. The official trademark check is still to do (section 13).
**Status:** building, milestone 6
**Business model:** paid, one payment with a license key. Decided on December 27, 2026. Price, trial and payment company are not decided yet (section 18).
**Where to get it:** our own website, not the Microsoft Store. No signing certificate for now, because there is no budget for one (section 18).
**Platform:** Windows desktop app (Rust) for Windows 11 and Windows 10 22H2, 64-bit, plus a supporting web app in its own repo

## 1. Goal

A Windows background app that plays a realistic mechanical switch sound on every key press, in any program. Users can create their own keyboard sounds. A website lets people try the sounds, then get the app for free.

### Version 1 is done when

- [ ] Sound follows a key press in under about 20 ms on wired audio
- [ ] Fast typing never cuts off or crackles
- [ ] The app runs for a full day without crashing or growing in memory
- [ ] Everyday changes take one or two clicks from the bottom-right corner of the screen
- [ ] Users can create a full keyboard sound of their own, by designing it or recording it
- [ ] Users can use their own sounds and change them per key, without editing files
- [ ] 24 built-in switches at the same loudness, easy to browse, plus stereo and 3D sound, a tone dial and a typing visualizer all work
- [ ] It goes quiet by itself in calls, password boxes and any app the user chooses
- [ ] A designed sound can be shared with a link and sounds the same on the website and in the app
- [ ] No key presses are saved or sent anywhere
- [ ] Terms and Privacy pages are live, and everything they promise has been tested
- [ ] Visitors can try the sounds on the website, then install the app and have it running within a few minutes
- [ ] Everything works for free, with no trial, account or locked feature
- [ ] Many keys at once, or a very loud imported file, never plays louder than the set limit

### Quality targets

These are our own targets. Check the delay from milestone 2, and everything else from milestone 6 onward.

| Area | Target |
|---|---|
| Delay, wired audio | Under about 20 ms from key press to sound |
| First key after 30 minutes idle | No slower than any other key |
| Memory, panel closed | Under 60 MB |
| CPU while typing fast | Under 1% on a normal laptop |
| Download size | Under 20 MB |
| Silent keys | None. Every key plays something, including F-keys, media keys and modifiers |
| Full-day test | No crash, no crackle, no memory growth |
| PC sleep | Klybbi never stops the PC from going to sleep |

### Not in version 1

- macOS, Linux or mobile apps
- User accounts, community library, subscriptions, ads
- Mouse sounds, background sounds, typing stats (planned for 1.1)

## 2. What each app does

A web page only hears keys while its own tab is focused. The Windows app is therefore the main product, and the web app supports it.

| Feature | Windows app | Web app |
|---|---|---|
| Sound in every program | Version 1 | Not possible |
| Customize sounds | Version 1 | Design sliders in version 1, full profile maker in version 2 |
| Quick controls in the bottom-right corner | Version 1 | Not needed |
| Volume and mute | Version 1 (corner panel) | Version 1 |
| Live typing demo | Not needed | Version 1 |
| Getting it | Free download with everything included | "Download free" button |
| Support button, optional | Version 1 (About window) | Version 1 (footer and after downloading) |
| Terms and Privacy | Version 1 (first run, About) | Version 1 (own pages) |
| 24 switches in 5 sound groups | Version 1 | Version 1 (3 at first, then all) |
| Stereo sound by key position | Version 1 | Version 1 |
| 3D sound for headphones | Version 1 | Version 1 |
| Thock-to-clack tone dial | Version 1 | Version 1 |
| Typing visualizer | Version 1 | Version 1 |
| Create your own sound: design with sliders | Version 1 | Version 1 (from the test demo) |
| Create your own sound: record a keyboard | Version 1 | Not planned |
| Share a designed sound by link | Version 1 | Version 1 |
| Night mode, Caps Lock sound | Version 1 | Not needed |
| Smart mute: calls, passwords, chosen apps | Version 1 | Not needed |
| Choose the speaker or headphones | Version 1 | Not needed |
| Choose which keyboards make sound | Version 1 | Not possible |
| Streamer mode | Version 1 | Not needed |
| Start with Windows, installer, updates inside the app | Version 1 | Not needed |
| Import of Mechvibes sound packs the user already has | Version 1 | Not needed |
| Mouse sounds | Version 1.1 | Not needed |
| Community library | Not needed | Version 3 |

## 3. Repos

There are two separate repos.

### Windows app repo

```text
klybbi-desktop/
├── CLAUDE.md
├── PLAN.md
├── Cargo.toml            # Rust workspace
├── .claude/skills/       # Claude Code skills
├── .github/workflows/    # Automated checks and releases
├── core/                 # Mixer, variation, profile loading, sound design
├── engine/               # Always running: keys, sound, tray
│   └── src/
│       ├── main.rs
│       ├── app.rs       # Ties keys, sound, settings, tray and panel together
│       ├── input.rs      # Raw Input, press/release, ignores auto-repeat
│       ├── audio.rs      # Output stream, limiter, reconnects on device change
│       ├── tray.rs       # Tray icon and right-click menu
│       ├── rules.rs      # Smart mute, app rules, keyboard choice
│       ├── hotkeys.rs    # Shortcuts that work in every app
│       ├── link.rs       # Talks to the panel process
│       └── config.rs     # Saved settings
├── link/                 # The messages between engine and panel
├── panel/                # Opens only when needed, then closes fully
│   └── src/
│       ├── main.rs
│       ├── theme.rs      # Colors and sizes from section 17
│       ├── panel.rs      # Quick panel in the bottom-right corner
│       ├── updates.rs    # The only internet code: checks for a new version
│       ├── editor.rs     # Per-key sound editor
│       ├── maker.rs      # Sound Maker window
│       ├── recorder.rs   # Microphone recording and cutting
│       └── visualizer.rs # Overlay that reacts to typing
├── design-wasm/          # Sound design as WebAssembly, for the website
├── profile-spec/         # Official profile format, design links and test files
├── legal/                # Copy of Terms and Privacy shipped with the app
└── profiles/             # Built-in sound packs
```

### Web app repo

```text
klybbi-web/
├── CLAUDE.md
├── .claude/skills/
├── .github/workflows/    # Automated checks (Vercel handles deploys)
├── src/                  # Svelte site, including /privacy and /terms
├── legal/                # Official Terms and Privacy text, with dates
├── static/profiles/      # Demo sound packs
├── svelte.config.js
├── profile-spec/         # Copy of the official format and test zips
└── tests/
```

### Keeping the two repos in sync

- The Windows repo owns the profile format.
- The web repo keeps a copy and records which `format_version` it supports.
- Both repos run automated tests on the same test zips.
- A format change is made in the Windows repo first, then copied to the web repo.
- The Windows repo builds the WebAssembly version of the sound design code. The web repo uses a fixed version of it.
- The website's "Download free" button gets the newest installer from `klybbi-releases`, a public GitHub repo that holds only installers and release notes, never code.
- `klybbi-desktop` is private for now. Making it public is an open decision (section 18). `klybbi-web` stays private, because it holds the support QR code.

## 4. Windows app design

```text
Key press -> Raw Input (main thread) -> lock-free queue -> Mixer (audio thread) -> Speakers
```

- **Main thread:** a hidden window receives key events and handles the tray menu.
- **Audio thread:** mixes sounds. It only receives "play sound X" messages.

### Two processes

| Process | Runs | Job |
|---|---|---|
| **Engine** | All the time | Listens to keys, plays sound, shows the tray icon |
| **Panel** | Only while a Klybbi window or the visualizer is open | Draws the corner panel, key editor, Sound Maker and visualizer |

- Closing the panel frees its memory, which helps meet the memory target.
- If the panel crashes, the sounds keep playing.
- The two talk through a private connection on the same PC. The engine only tells the visualizer that a key was pressed, never which one.
- `egui` is used only in the panel. If it can't look good enough at milestone 6, switch the panel to Slint and leave the engine unchanged.

### Rules that must not be broken

1. The audio callback never loads files, allocates memory or waits on a lock.
2. Key presses are never written to disk, logged or sent over a network. The engine, which hears the keys, has no internet code at all. Only the panel can go online, to check for updates.
3. All sounds are loaded into memory before they are needed.
4. `core/` contains no Windows code, so it can be tested anywhere.

### What makes it fun

| Feature | How it works |
|---|---|
| **Stereo sound** | Keys on the left play more from the left speaker, keys on the right from the right. The default, because it works on speakers and headphones. |
| **3D sound** | On headphones, each key seems to come from its real place on your desk: left or right, near or far, in front of you and below. |
| **Tone dial** | One slider from deep "thock" to sharp "clack", using a simple filter in the mixer |
| **Visualizer** | A small overlay that pulses and ripples as you type. Off by default. |
| **24 switches** | Grouped by how they sound, with previews |
| **Natural strength** | The first key after a pause sounds a little stronger, and fast typing sounds a little lighter |
| **Every key is different** | Each key has its own slight tone from its row and place, so typing never sounds like one sound repeated |
| **Night mode** | Between two times, sounds become softer and deeper instead of silent. Off by default. |
| **Caps Lock sound** | A slightly different sound when Caps Lock turns on or off. Can be turned off. |
| **Mascot** | A small character that reacts as you type, used in the panel, visualizer and website. The look is not decided (section 13). |

**Visualizer privacy rule:** it never shows letters or which key was pressed, because it could reveal a password during a call or stream.

Keeby is the inspiration for this feel. The look, sounds, text and code must all be our own.

### Corner panel: a small menu

Clicking the Klybbi icon near the clock opens a small panel just above the taskbar, about as big as a menu. Changes are heard right away, with no Save button.

```text
+--------------------------+
| Klybbi            [ On ] |
|                          |
| (s) Bamboo        Thocky |
|[(s) Custard       Creamy]|
| (s) Pepper        Clacky |
| (s) Thunder       Clicky |
| ------------------------ |
| Volume   ------o----     |
+--------------------------+
        taskbar    ^  (o)  clock
```

- `(s)` is a small drawn switch, the same one as on the website. Only the chosen one shows its color.
- **Only three things are on the panel:** on/off, the switches and the volume. Everything else goes in the right-click menu or in a **Settings** window, which comes with the first thing that needs it: tone, Stereo and 3D, visualizer, play through, rules, customize keys and the Sound Maker.
- **Left-click** the icon to open or close the panel. **Right-click** for Mute, Mute for 1 hour, Release sounds, Settings (later) and Exit.
- Clicking outside the panel or pressing Esc closes it.
- Picking a switch plays a short preview.
- When there are more switches than fit, the list scrolls and is grouped by sound: Creamy, Thocky, Clacky, Clicky and Quiet.
- The mouse wheel changes the volume while the pointer is over the panel.
- When Klybbi is quiet because of a rule, the panel says why, such as "Muted: microphone in use".
- **3D** shows a small "best with headphones" note. If speakers are in use, Klybbi suggests Stereo but lets the user choose.
- The panel works with the keyboard alone and with Windows Narrator, and follows the Windows light or dark theme.
- It opens in the right place with different screen sizes, display scaling and several monitors.
- **First run:** Windows may hide new icons behind the `^` arrow. Open the panel automatically once and show how to drag the icon beside the clock.

### Smart mute and rules

Klybbi should never embarrass the user or get in the way.

| Rule | Default | How it works |
|---|---|---|
| **In calls** | On | Goes quiet while another app is using the microphone. Recording apps such as OBS use it all the time, so the panel names the app and offers **Keep sound on for this app**. |
| **Password boxes** | On | Goes quiet when Windows reports a password box. Some apps don't report it, so this is not a guarantee. Check only when the active box changes, never on every key, because this check may slow some browsers. |
| **Chosen apps** | Empty list | Mute, or use a different switch, while a chosen app is in front |
| **Games** | Ask on first full-screen app | Keep playing, or stop listening to keys completely until the game closes |
| **Headphones only** | Off | Stays silent when sound goes to speakers, so other people in the room never hear it |
| **While music or video plays** | Off | Mute, or play more softly |
| **Quiet hours** | Off | Mute between two times |
| **Which keyboards** | All | For example: play for the laptop keyboard, stay quiet for a real mechanical one |
| **Keys sent by software** | Silent | Typing tools and some language keyboards send bursts of keys when they correct a word. A separate switch turns on sound for on-screen keyboards. |
| **Streamer mode** | Off | Uses shuffled sounds and turns off Stereo and 3D, so nobody can work out typing by listening. Also ignores the In calls rule, because streamers keep the microphone on. |

**Shortcuts that work in every app:** mute, next switch, volume up and volume down. All can be changed or turned off.

### Reliability rules

Most of these prevent problems that users have reported in similar apps (see section 14).

1. **Raw Input only, never a keyboard hook.** A slow hook can slow down typing, and Windows can remove it without telling the app.
2. **No delay after a break.** Keep the audio output ready while the PC is in use. Release it when the user is away so the PC can sleep, and get it ready again on the first mouse or keyboard activity.
3. **Late sounds are dropped.** If the PC is busy, skip old key sounds and never play them in a burst afterwards.
4. **Use key positions, not letters.** Changing keyboard language must not change, break or crash anything.
5. **Every key has a sound.** An unknown key uses the default sound.
6. **Audio changes are normal.** Unplugging headphones, sleep, or another app taking over the device must never need a restart.
7. **Bluetooth is slow, so offer a way around it.** Let the user pick another output for Klybbi only, and explain the delay when a Bluetooth device is chosen.
8. **Safe settings.** Save in a way that survives a crash or power cut, and keep a backup of the last working settings.
9. **Protect ears.** A limiter keeps the total volume under a fixed level, even with many keys at once or a very loud imported file. Allow at most 32 sounds at the same time.
10. **Never lose the user's sounds.** Uninstalling removes the app's settings folder. Save sounds people make or import in `Documents\Klybbi Sounds`, which stays.

### Sound Maker: the main reason to choose us

**Design has to be excellent, because it is not unique.** At least one small free app, Clacky on GitHub, already has a switch designer with similar sliders. Ours must win by being easier, sounding better and being shareable with a link. Record only has to match other apps.

"Create your own sound" offers three ways to start. Each one makes a full sound pack that appears beside the built-in switches.

| Way | Best for | Steps |
|---|---|---|
| **Design** | Anyone, no keyboard or microphone needed | Pick a starting sound, move the sliders, type to test, name it, save |
| **Record** | People with a keyboard they love | Press the keys the app asks for, listen, name it, save |
| **Import** | People who already have sound files | Choose WAV, MP3, OGG or FLAC files, match them to keys, save |

**Design sliders:**

| Slider | From | To |
|---|---|---|
| Depth | Light and high | Deep and low |
| Click | Smooth | Sharp click |
| Body | Solid | Hollow case |
| Spring | None | Metallic ping |
| Length | Short and tight | Long and soft |
| Softness | Hard plastic | Cushioned |

- A test area plays the sound as the user types, so every change is heard right away.
- **Compare** switches between the last two versions of a sound with one key.
- Undo and redo work for every slider.
- **Surprise me** picks random values within a range that still sounds good.
- The app creates the space, enter, backspace and release sounds automatically. Each can be adjusted.
- The finished sound is saved as normal WAV files, so playback works the same as any other pack.
- Build designed sounds only from our own recordings, CC0 recordings and generated layers. Then people really own what they make, with no credit needed.

**Record steps:**

1. Choose a microphone and check the level. The app warns if the room is noisy or the sound is too quiet.
2. Press a normal key 8 times, then space, enter and backspace 4 times each.
3. The app cuts each press and release, trims silence and matches the volume. It already knows when each key was pressed, which makes the cuts accurate.
4. Play back each sound, and redo any that sound bad.
5. Name it and save.

**Recording rules:**

- The microphone is only on during a recording, with a clear indicator.
- Recordings stay on the PC. The full recording is deleted after the sounds are cut.
- Klybbi's own sounds are muted while recording.

### Share by link

A designed sound is only a set of slider values, so the whole sound fits inside a link. No account, upload or server is needed.

1. In the Sound Maker, click **Copy link**.
2. The friend opens it, hears the sound on the website and can type to try it.
3. **Add to Klybbi** opens the Windows app, which shows the name, plays a preview and asks before saving.

- Works only for sounds made in **Design**. Recordings and imported sounds are shared as a file.
- Put the values after the `#` in the link. Browsers don't send that part to the server, so Vercel never receives it.
- Each link has a version number, so old links keep working after an update.
- Treat every link as untrusted: check each value, limit the name length and never run anything from it.
- The app and website must make the same sound, so both use the sound design code in `core/`. The website runs it as WebAssembly.

### Key editor

"Customize keys" opens a larger window with a picture of a keyboard. Click a key, then choose or drop in a sound.

**Version 1 includes:**

- Duplicate a built-in sound pack to make your own
- Swap in a sound made in the Sound Maker, or a WAV file
- Set a sound for all keys, a key group (letters, modifiers, arrows) or one key
- Set separate press and release sounds, or turn release sounds off
- Adjust volume, pitch and the amount of random variation
- Set the volume of a single key or group, or mute it
- Preview each sound, and reset to the original
- Import and export a profile as a zip

**Which sound plays:** one key's own sound comes first, then its group, then the default.

**How it stays safe:**

- Imported sound files are checked and converted to the app's format, with a clear message if a file can't be used.
- Files inside an imported sound pack can never be written outside its own folder.
- Importing never replaces an existing pack without asking.
- Built-in profiles are never changed. Edits are saved to the user's copy in `Documents\Klybbi Sounds`.
- A copy of a built-in switch keeps its credit and license, including when it is exported.
- New sounds load outside the audio thread and are then swapped in, so typing never crackles.

### What makes it sound real

- Separate press and release sounds
- 5 recordings for normal keys. Our sources often have only one for space, enter and backspace, so make small variations from it.
- Slight pitch and volume change on every press
- Deeper sounds for space, enter and backspace
- One click per press, even when a key is held

### Switch library

**24 switches at launch,** all free. Use only recordings whose licenses also allow use in a sold app, so adding Pro later stays possible.

Brand names such as Cherry MX are trademarks, so each switch gets our own cute name. These are drafts.

| Our name | Recorded from | Source |
|---|---|---|
| **Creamy** | | |
| Cookie | EG Oreo | Mechvibes |
| Grape Jelly | EG Crystal Purple | Mechvibes |
| Custard | NovelKeys Cream | kbsim |
| Fluff | Alpaca | kbsim |
| Butter | Gateron Yellow, modified | Freesound |
| **Thocky** | | |
| Plum | Topre Purple Hybrid | Mechvibes |
| Bamboo | Holy Panda | kbsim |
| Raindrop | Topre | kbsim |
| Midnight | Gateron Black Ink | kbsim |
| Lagoon | Turquoise Tealios | kbsim |
| **Clacky** | | |
| Poppy | Cherry MX Red | Mechvibes |
| Pepper | Cherry MX Black | kbsim |
| Cocoa | Cherry MX Brown | kbsim |
| Icicle | Cherry MX Clear | Freesound |
| Ruby | Gateron Red Ink | kbsim |
| Radish | Gateron Red | Freesound |
| **Clicky** | | |
| Bluebird | Cherry MX Blue | Mechvibes |
| Thunder | Kailh Box Navy | kbsim |
| Glacier | Alps SKCM Blue | kbsim |
| Boing | IBM Buckling Spring | kbsim |
| Anvil | IBM Model F | Freesound |
| **Quiet and special** | | |
| Cafe | Laptop keyboard | Freesound |
| Whisper | Hako Violet | Freesound |
| Ding | Electric typewriter with a bell on Enter | Freesound |

The groups are a first guess. Set them by listening.

| Source | License | What we must do | What we found |
|---|---|---|---|
| Mechvibes built-in packs: 5 switches | CC BY 4.0, confirmed in its sound folder | Credit "Keyboard sounds from Mechvibes (https://mechvibes.com)", say what we changed, and link to the originals | Separate recordings for 86 to 99 of the 104 keys. In all 5 packs, press and release are the same recording cut exactly in half, so listen first and make release sounds if they don't sound right. |
| kbsim by Thomas Lai: 12 switches | MIT, confirmed for the whole repo | Include the license and credit. The license doesn't mention the recordings separately, so ask the author to confirm. | MP3 files: 5 normal key presses, plus one each for space, enter and backspace |
| Freesound: 7 switches | CC0, taken from another app's list and not yet confirmed | Nothing required, but credit them anyway | Not checked yet |

**If Pro ever comes:** all 24 switches stay free. The CC BY license also doesn't let us put a technical lock on someone else's recordings, so a CC BY sound can never go into Pro. This is our own reading of the license, so ask a lawyer before selling.

**Before using any recording:**

- [ ] Open its original page and confirm the license there. Don't trust another app's list.
- [ ] Save the link, author, license and date in `CREDITS.md`, and show the credits in the About window.
- [ ] Remove noise and extra silence, then set every switch to the same loudness.
- [ ] Check that it has release sounds. If not, make them with the Design code and say so.
- [ ] Listen to it next to the others, and leave it out if it sounds worse.

**Rules**

- Many other apps use the same free recordings, so switches alone won't make Klybbi special. Making and sharing your own sounds will.
- Never bundle Mechvibes community packs. Many are marked for personal use only.
- Show our own name first, with "recorded from Cherry MX Blue" as the description, and no brand logos.
- Load only the chosen switch and any switch used by an app rule, so changing apps never causes a delay. Store the rest as FLAC, so the download stays under 20 MB.
- People who want more can import Mechvibes packs they downloaded themselves.

**After launch:** add 3-5 switches with each update, plus sounds we record ourselves, which no other app has.

### How 3D sound works

- It uses measurements of how sound reaches each ear from different directions. The SADIE II database from the University of York has these under the Apache 2.0 license, which allows use in a sold app if we include its license and credit.
- The keyboard is divided into 12 zones: 4 across and 3 deep. Keys in the same zone share one direction, plus their own small left and right shift.
- The 3D versions are prepared when a switch loads, outside the audio thread. Typing adds no extra delay, and memory stays small.
- The 3D code lives in `core/`, so the app and the website sound the same.
- Keep the effect gentle. It should feel like a real desk, not a special effect, and the switch must still sound like itself.
- Everyone's ears are different, so 3D won't sound equally real to everyone. That is why it is a choice and not the default.

### Libraries

| Need | Choice |
|---|---|
| Key listening | `windows` crate (Raw Input) |
| Audio output | Windows' low-latency audio (`IAudioClient3`) directly, in `engine/src/output.rs`. `cpal` was too slow at milestone 2: about 37 ms by its own estimate. Our sound also skips the driver's effects, which added 52 ms on a Realtek laptop. Two extra streams let a key start in the middle of an audio step, even while other sounds play. |
| Sound pack WAV loading | `hound` |
| Importing MP3, OGG and FLAC | `symphonia` |
| Global shortcuts | `global-hotkey` |
| Microphone, password and front-app checks | `windows` crate |
| Queue to audio thread | `rtrb` |
| Catch allocation in audio thread | `assert_no_alloc` |
| Microphone recording | `cpal` input |
| 3D sound | Our own code in `core/`, with the `hrtf` crate as a starting point |
| Convert sample rates | `rubato` |
| Read and write profile zips | `zip` |
| Tray icon | `tray-icon` |
| Panel and key editor | `egui` with `eframe` |
| Settings | `serde` + `toml`, saved in `%APPDATA%\Klybbi` |
| Installer and updates | `velopack`, free and open source. Installs without admin rights. |

## 5. Web app design

| Need | Choice |
|---|---|
| Site | SvelteKit, TypeScript, Vite |
| Sound | Web Audio API, plus the sound design code from `core/` as WebAssembly |
| Tests | Vitest and Playwright |
| Hosting | Vercel |

- No server is needed for versions 1 and 2. Build it as a static SvelteKit site with `adapter-static`.
- Connect the web repo to Vercel. The production branch is `main`. `develop` and every other branch get a preview link that visitors don't see.
- Keep the installer on GitHub Releases, which is free, and link to it from the website.
- Beside the download button, show a picture of the Windows warning and explain it in two sentences (section 18).
- Start on Vercel's free Hobby plan, which is only for non-commercial use. A free app with no ads fits that. Donations are probably fine too: people in Vercel's forum quote its rules saying so, but the rules page we read on December 26, 2026 doesn't mention them. Ask Vercel before the Support button goes on the website. Before adding Pro or affiliate links, move to the paid plan or another host.
- Browsers block sound until the visitor interacts, so start with a "Click to try" button.
- The first thing on the page is a large keyboard that reacts as you type, with a switch picker and the tone dial beside it. Trying it comes before any marketing text.
- The Design sliders and **Copy link** from the test demo stay on the site. Anyone can make and share a sound for free, and using it in every app needs Klybbi.
- The on-screen keys can also be tapped on phones.
- A shared link opens the same page with that sound ready to play.
- Add a short FAQ: is it safe, does it work with Bluetooth, does it work in games, why it is silent in apps that run as administrator, is it really free, and how to remove it.
- Respect the visitor's reduced-motion setting, and include a mute button.
- Next to the button, show "Free. No account, no ads." Add the privacy rule and links to Privacy and Terms.
- Put Privacy and Terms links in the footer of every page.
- No analytics, ads or tracking cookies in version 1, so no cookie banner should be needed. Load fonts and sounds from our own site.

## 6. Shared profile format

One zip file that works in both apps. Locked at milestone 4, before building the web demo.

```text
thocky.zip
├── profile.toml
└── sounds/
    ├── key_down_1.wav
    ├── key_up_1.wav
    ├── space_down_1.wav
    └── ...
```

The exact rules are in `profile-spec/FORMAT.md` in the Windows repo: every field, key names, limits, error codes, and how the format may change later. Example `profile.toml`:

```toml
format_version = 1
name = "Thocky"
author = "Your name"
license = "Own recording"

[default]
down = ["key_down_1.wav", "key_down_2.wav"]
up = ["key_up_1.wav", "key_up_2.wav"]

[groups.arrows]
down = ["arrow_down_1.wav"]

# A single key overrides its group and the default
[keys.Space]
down = ["space_down_1.wav"]
up = ["space_up_1.wav"]

[variation]
pitch_percent = 3
volume_percent = 10
```

**WAV rules:** 48 kHz, 16-bit, mono, no silence at the start, matched volume. The Windows app converts imported WAVs to this format.

## 7. Milestones

### Test first: do people want this?

**Skipped, decided on December 26, 2026.** We start at milestone 0 instead. The steps below stay only as a record. The Design sliders and **Copy link** on the website are built at milestone 5, and people compare Stereo and 3D at milestone 11.

1. Write a rough version of the sound design code. If the trademark check isn't done yet, use a plain title such as "Design a keyboard sound".
2. Put it on one simple web page: a keyboard to type on, the Design sliders, a **Stereo / 3D** button and a **Copy link** button. No prices. The browser's built-in 3D sound is good enough for this test.
3. Watch 5 people use it without helping them.
4. Share it in a few keyboard and typing communities, following each community's rules, and read the replies.

| Result | What to do |
|---|---|
| At least 3 of 5 make a sound they want to keep, and at least 10 strangers ask for the app | Start milestone 0 |
| People play with it but don't want to keep a sound | Improve the sounds and sliders, then test again |
| Little interest after two tries | Stop or change the idea, before spending months on it |

These numbers are our own starting points, not a proven rule.

**3D test:** with headphones on, let the 5 people switch between Stereo and 3D without telling them which is which. If at least 3 prefer 3D, build it as planned. If not, adjust it and test again, or move it to 1.1.

### Free checks before milestone 0

These cost nothing and could change the whole plan, so do them first.

- [ ] Search the official trademark records for Klybbi and close names (section 13)
- [ ] Ask the kbsim author about the recordings, and open each Freesound page to confirm CC0

### Build order

| # | Build | Move on when |
|---|---|---|
| 0 | Windows app repo, checks, empty app | Checks pass on GitHub |
| 1 | Play one WAV from kbsim, with its license saved | Sound is clean |
| 2 | Trigger from any key | Works in a browser, a game and an admin app, or limits are noted, and the measured delay is under about 20 ms |
| 3 | Mixer, limiter, release sounds, variation, natural strength | Fast typing sounds natural, and pressing many keys at once is never too loud |
| 4 | Lock the profile format | Desktop app loads a profile from a zip |
| 5 | Web app repo, demo, product page, first Privacy and Terms pages | The same zip plays correctly in the browser, and both pages are linked in the footer |
| 6 | Tray icon and corner panel | A new user can change the switch and volume without help, both survive a restart, and the panel matches the design in section 17 |
| 7 | Key editor and custom sounds | Someone else can add their own sound to one key without help |
| 8 | Sound Maker: Design | A new user makes a sound they like in under 3 minutes |
| 9 | Sound Maker: Record | A recorded keyboard is recognizable, and the cuts are clean on two different microphones |
| 10 | Share by link | The same link sounds the same on the website and in the app, and broken links fail safely |
| 11 | Stereo and 3D sound, tone dial, night mode, Caps Lock sound, all 24 switches and the switch list | Every switch has a checked license and the same loudness, people can tell the 5 groups apart without looking, and on headphones can point to where a key was pressed |
| 12 | Smart mute, rules, output choice, shortcuts, streamer mode | Quiet within 1 second of a call starting, OBS recording doesn't mute it by mistake, browsers don't slow down, and each rule works in 5 common apps |
| 13 | Mascot and typing visualizer | It adds no sound delay and never shows which key was pressed |
| 14 | Reliability: every case in the test list below | All quality targets in section 1 are met |
| 15 | Installer, updates, first-run screen, start with Windows, final Terms and Privacy | Installs, updates and uninstalls cleanly on a PC without Rust, and the privacy checks in section 15 pass |
| 16 | Private beta with 10-20 people on different PCs, by private download link | No crash reports for one week, the main complaints are fixed, and we know how many people the Windows warning stopped |
| 17 | Launch: website and download go live | A stranger can install it from the website, and an update reaches them |

Milestone 2 is the riskiest. Do not polish sounds before it works.

**After milestone 6,** put a simple installer on 3-5 other people's PCs. Write down every warning Windows and the antivirus show, because it is better to learn this early. `installer/build.ps1` makes that installer. It has no updates and no start with Windows yet; both come with milestone 15.

### Suggested: a smaller 1.0

**Not decided yet.** Seventeen milestones is a lot for a first Rust app. Moving these to 1.1 removes milestones 9 and 13 and shortens 12:

| Move to 1.1 | Why |
|---|---|
| Record a keyboard | An app that hears every key and also uses the microphone is harder to trust. Without Record, version 1 never needs the microphone. |
| Typing visualizer | Nice to look at, but not why people would install it |
| Night mode, Caps Lock sound, quiet hours | Small extras that need testing time |

People can still create their own sound in 1.0 with **Design** and with their own files. Record then becomes a big reason to announce 1.1.

### Version 1.1

1. Mouse click and scroll sounds
2. Our own switch recordings, 3-5 new ones with each update
3. Typing stats: totals only, off by default, never which keys
4. Quiet background sounds, such as rain
5. More languages
6. Blend: mix two switches, such as 70% thocky and 30% clicky
7. A choice of delay. **Fastest** stays the default, and a safer setting helps PCs that crackle.

### Version 2

1. Web profile maker: upload sounds, map keys, preview, export
2. Community library, only if people are using the app
3. Guess the switch: a small listening game on the website

### Feature freeze

Version 1 has enough features. New ideas go to 1.1 or later unless they fix a real problem found in testing. Many free apps already have long feature lists, so quality matters more than one more feature.

### Left out on purpose

Other apps have these, but they don't help people enjoy typing sounds: screen recorder, laptop alarms, AI chimes, on-screen shortcut display, AI-generated sounds, decorative themes, and accounts.

## 8. Workflow for each task

1. **Define:** write one small task and how you will know it is done.
2. **Plan:** use Claude Code's plan mode and review the plan before any code.
3. **Build:** use one branch per task, started from `develop` (section 16).
4. **Check:** run the commands below.
5. **Listen:** type on it for a few minutes. Tests can't judge sound.
6. **Merge into `develop`:** only when it works, then start a fresh Claude session.

**Windows app repo:**

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo nextest run
cargo deny check
```

**Web app repo** (scripts to set up at milestone 5):

```bash
npm run check
npm run test
npm run test:e2e
npm run build
```

### Testing

| What | How |
|---|---|
| Mixer | Automated tests on generated audio |
| Profile format | Automated tests with good and broken zips |
| Custom sounds | Automated tests with odd sample rates, stereo, very long and broken WAVs |
| Sound Maker | Automated tests that cut sample recordings with known key times |
| Website | Vitest and Playwright |
| Delay | Record the physical key and speaker together on a phone, then measure the gap in Audacity |
| Stability | Leave it running for a full day and watch memory in Task Manager |
| 3D sound | Several headphones and earbuds, plus speakers, and with Windows Sonic turned on, which can add its own effect on top |
| Idle and sleep | First key after 30 minutes idle, after sleep, and after unlocking. Run `powercfg /requests` to confirm the PC can sleep. |
| Audio changes | Unplug headphones, connect Bluetooth, change the default output, start a call |
| Fast use | Hold keys, press many at once, switch keyboard language quickly, tap Caps Lock repeatedly |
| Heavy load | Type while gaming, streaming with OBS, and compiling code |
| Different PCs | Windows 10 22H2 and 11, several monitors, 100-200% display scaling, non-English keyboards, and an ARM laptop if one is available |
| Loudness | Press 10 keys at once, and import a file recorded at full volume |
| Windows warning | Download with Edge, Chrome and Firefox on a clean Windows 10 and Windows 11 PC, with Smart App Control on and off |
| Uninstall | Uninstall and install again. Sounds in Documents must still be there and load again. |

## 9. Tools

- **To build:** Rust (rustup), Visual Studio Build Tools with "Desktop development with C++", Node.js, Git
- **Editor:** VS Code with rust-analyzer, CodeLLDB and the Svelte extension
- **Rust helpers:** `cargo-nextest`, `cargo-deny`, `bacon`
- **Sound:** Audacity
- **Automation:** GitHub Actions, using a Windows runner for the desktop app
- **Web hosting:** Vercel
- **Installer:** Velopack
- **Test early:** make a simple installer at milestone 2, to confirm that key listening, start with Windows and `klybbi://` links work after a normal install

## 10. Claude Code setup

Each repo gets its own `CLAUDE.md` with its check commands and structure. The Windows one also holds the four "must not be broken" rules and the reliability rules from section 4. The web one says that the Windows repo owns the profile format. Both include the git rules from section 16.

### Skills we write ourselves

| Skill | Repo | What it does | Add at milestone |
|---|---|---|---|
| `check` | Both | Runs formatting, lint and tests, then fixes failures | 0 (Windows), 5 (web) |
| `audio-review` | Windows | Looks for anything unsafe in the audio callback | 1 |
| `add-profile` | Windows | Checks WAV format, trims silence, matches volume, maps keys | 4 |
| `profile-check` | Both | Confirms a sound pack follows the format and loads in that app | 5 |
| `design-check` | Both | Checks colors, spacing and readable text against section 17 | 5 |
| `privacy-check` | Both | Runs the privacy checks in section 15 | 5 |
| `release` | Windows | Prepares the version, changelog and release pull request | 15 |

### Ready-made skills and plugins

Read each one's `SKILL.md` and scripts before installing. The ones for milestone 5 are read and decided. The others haven't been tested for Klybbi yet. Added skills are copies of one exact version, so they never change by themselves. Section 17 wins over anything they say.

| Name | From | Use for | Add at milestone |
|---|---|---|---|
| BeautifulRust | Community | Writing and reviewing Rust | 0 |
| commit-commands | Anthropic | Commits, pull requests and branch cleanup | 0 |
| audio-guide | Community | Mixing sounds in the audio callback. Check that it suits Rust first. | 1 |
| svelte | Svelte team | Correct Svelte 5 code. Website: only its best-practices skill. Its tools download a package that isn't pinned, so they are left out. | 5 |
| frontend-design | Anthropic | A website and app panel that don't look like a template. Added to both repos. | 5 |
| webapp-testing | Anthropic | Testing the website in a real browser. Not added: the website has its own browser tests. | 5 |
| web-design-guidelines | Vercel | Accessibility, speed and usability review. Added to the website. | 5 |

## 11. What to learn first

1. Rust ownership, `Result` and modules
2. Threads and channels
3. Audio basics: samples, sample rate, buffers
4. Windows message loop, only what Raw Input needs
5. Web Audio basics, before milestone 5

## 12. Risks

| Risk | Response |
|---|---|
| Klybbi is silent while an app that runs as administrator is in front | Confirmed at milestone 2 with Notepad. Windows blocks it for every normal app, so say it in the FAQ. The sound comes back in the next normal window. |
| Windows shows "Windows protected your PC" | Accepted for now. Explain it beside the download button, and look at free signing for open source apps (section 18). |
| Smart App Control on some Windows 11 PCs blocks the app, with no "Run anyway" button | Say so on the download page, before people try. Count how often it happens in the beta. |
| Antivirus flags the app | No keyboard hook, scan every release on VirusTotal, and report wrong warnings to Microsoft and the antivirus maker for free |
| Free rivals such as Mechvibes | Win on Design, share by link, privacy and simplicity, not on feature count |
| The app earns nothing | Fine at first, because it costs almost nothing to run. Decide on Pro later, with real numbers. |
| People get upset if something free becomes paid | Promise from day one that everything in 1.0 stays free, and keep it |
| No time to look after a free app | Keep 1.0 small, fix problems first, and add new things slowly |
| Sound feels late | Trim silence first, because MP3 sources can start with a little of it. Then reduce the audio buffer, then switch to low-latency audio. |
| Bluetooth audio delay | Can't be fixed in the app, so let the user pick another output and explain why |
| Game anti-cheat complains | No keyboard hook, never touch the game, and offer to stop listening completely during games. Never promise it is safe for every game. |
| Version 1 takes too long | Milestones 0-8 already make a usable private build. Use it daily and share it early. |
| Sounds feel repetitive | Add recordings per key type and small pitch changes |
| The two repos drift apart | Same test zips in both, and `format_version` checked on load |
| Custom sounds are bad files | Check on import, limit length and size, show a clear message |
| Unfinished work reaches users | `main` holds only released versions, and only `main` goes live |
| Too many free rivals, some with 28 to 201 sounds | The early demo test was skipped, so share the private build around milestone 8 and listen to what people say |
| A recording's license turns out to be wrong | Check the original page, keep proof in `CREDITS.md`, and be able to remove a switch quickly |
| Too similar to existing apps | Easier design, better sound, share by link and a simple look. Other apps also have typing pets, so the mascot must be clearly our own. |
| 3D sound feels strange to some people | Stereo stays the default, and the effect is kept gentle |
| Designed sounds feel fake | Build them from short real recordings plus generated layers, and limit sliders to ranges that sound good |
| Uninstalling deletes people's own sounds | Save them in Documents, not in the app's settings folder |
| Bad microphones or noisy rooms | Level and noise check first, easy redo, and Design as the other option |
| Windows hides the tray icon | First-run tip, and starting the app again opens the panel |
| Privacy page promises something the app doesn't do | Run the privacy checks in section 15 before every release |
| Sound licensing | Record your own, or keep proof of each license |

## 13. Open decisions

- [x] App name: **Klybbi**, as long as the trademark check is clear
- [x] Sounds: **start with free-licensed recordings**, then add our own
- [x] Free or paid: **paid, one payment with a license key** (decided December 27, 2026, before that: free first)
- [ ] Price, trial and payment company (section 18)
- [ ] Smaller 1.0: move Record, the visualizer and small extras to 1.1 (section 7)
- [ ] The 24 cute switch names (section 4)
- [x] Where to get it: **our own website, without the Microsoft Store**
- [x] Signing certificate: **not now**, because there is no budget
- [x] Website host: **Vercel's free plan** while Klybbi is free
- [x] Support: **an optional button on the website and in the About window** (section 18)
- [ ] Open source or private code (section 18)
- [ ] Buy klybbi.com, or start with the free klybbi.vercel.app
- [ ] Mascot: Keeby already uses a keycap with a smile, so ours must change. Idea: a tiny round blob that sits on a key and gets squished as you type.
- [ ] Contact email for privacy and support questions
- [ ] Name on the Terms: your own name or a registered business

### The name: Klybbi

Say it "KLIB-ee". **Kl** is for "klick", and **yb** is the middle of "ke**yb**oard".

The name alone doesn't say what the app does, so always show it with a few plain words. On the website and in search results, use **Klybbi: Keyboard Sounds**.

| Checked on December 26, 2026 | Result |
|---|---|
| Web search | No app or company with this name |
| Microsoft Store search | Nothing with this name in the results |
| klybbi.com | Not registered |
| klybbi.vercel.app and github.com/klybbi | Not in use |
| npm, crates.io and PyPI | Not used |

Still to do:

- [ ] Search the official trademark records for software. Look first at **Klubby**, filed in the US in 2022 for a phone app.
- [ ] Register klybbi.com, once the trademark check is clear
- [ ] Take the GitHub and Vercel names

We dropped our first name, Clacklet, because [a free Windows keyboard app](https://github.com/buraktcam/clacklet) already uses it.

## 14. Competitor research (December 2026)

Based on public pages, not hands-on testing. "Not listed" means the page did not mention it, so the app may still have it.

### Windows apps compared

| | Mechvibes 3 | Keyboard Sounds Pro | ThiccThocc | Thockly | Klybbi 1.0 |
|---|---|---|---|---|---|
| Price | Free | Free, open source | $6.99 | $4.99 once | Free |
| Press and release sounds | Yes | Yes | Yes | Yes | Yes |
| Record a keyboard | Yes | Not listed | Yes | Not listed | Yes |
| Design a new sound with sliders | Not listed | Not listed | Shapes recorded boards | Tone tuning | Yes |
| Stereo by key position | Not listed | Pan effect | Yes | Yes | Yes |
| 3D sound for headphones | Not listed | Not listed | Not listed | Not listed | Yes |
| Built-in switches | 10 and 1,200+ to download | 13 | 3 | 12 | 24 |
| App rules | Not listed | Yes | Auto-pause | Not listed | Yes |
| Quiet in calls | Yes, off by default | Not listed | Not listed | Not listed | Yes, on by default |
| Quiet in password boxes | Not listed | Not listed | Not listed | Not listed | **Yes** |
| Choose which keyboards | Not listed | Not listed | Not listed | Not listed | **Yes** |
| Choose audio output | Yes | Not listed | Not listed | Not listed | Yes |
| Share a designed sound by link | Themes only | Not listed | Not listed | Not listed | **Yes** |
| Streamer mode | Not listed | Not listed | Yes | Not listed | Yes |
| Mouse sounds | Yes | Yes | Not listed | Yes | Version 1.1 |
| Community sound packs | 1,200+ | Share files | Steam Workshop | Not listed | Version 2 |

Quiet in password boxes exists on Mac, in Kachunk.

**Mechvibes is the one to watch.** Version 3 (October 2026) was rebuilt in Rust, is free, and gets new features quickly. The problems below from issues #62, #229, #435 and #458 were reported before version 3 and may be fixed. They are still good tests for Klybbi.

### More apps found in the second search

| App | Runs on | Price | Worth knowing |
|---|---|---|---|
| KhotKhot | Windows | Free, open source | 201 sounds, quiet in calls and while music plays, headphones-only mode, records keyboards |
| Clackwell | Windows | Free, tips | 28 switches and 16 original sounds, 3.9 MB, live demo on its website |
| TubbyKeys | Windows | Free, open source | 13 switches, stereo by key, tone pad |
| **Keeby** | Windows, Mac | $9 once on Windows, no trial. $4.99 on Mac. | The closest rival to our style. Stereo sound, visualizer and mouse clicks. Its mascot is a keycap with a smile. |
| Clacky (Microsoft Store) | Windows | 7-day trial, then one payment | 132 keyboard sounds, 22 mouse sounds, stereo sound |
| Clacket | Windows, Mac, Linux | Free, open source | Never goes online, any sound on any key |
| KeyVibes | Windows | Free, open source | Live "Switch Lab" tuning, 3D-style panning, app rules |
| Clacky (GitHub) | Not confirmed | Free, open source | Switch Designer with sliders, imports Mechvibes packs |
| keymesh | Windows, Mac, Linux | Free, open source | 24 switches grouped by sound, natural strength, no network code |
| Klakk | Windows, Mac | One payment after a 3-day trial | 14 switches |
| MechaKeys | Windows | Free, some paid packs | Typing rewards and leaderboards |
| Keyslam | Mac | $3.99 once | 16 packs, all from CC0 recordings |
| Haptyk | Mac | $8 once | Sound follows how hard you press, using a MacBook sensor |

**What this means**

- Many switches, working offline, stereo and quiet in calls are now normal. They won't make Klybbi stand out.
- Not found in any of these: sharing a designed sound by link, and choosing which keyboards make sound.
- People do pay for this kind of app, mostly on Mac. On Windows, many free ones exist, so earning money is hard. That is why we start free.

**Taken from them:** switch groups, favorites, previews, same loudness, natural strength, headphones-only mode, quiet while music plays, and Mechvibes pack import.

**Left out:** typing rewards, leaderboards, keys shown on screen, custom cursors, voices, and force sensing, which needs a MacBook sensor.

### Reported problems and our answer

| Reported problem | Where | Our answer |
|---|---|---|
| Sound comes 1-2 seconds late after a break | [Mechvibes #229](https://github.com/hainguyents13/mechvibes/issues/229) | Reliability rule 2 |
| Whole PC slows down | [Mechvibes #62](https://github.com/hainguyents13/mechvibes/issues/62) | Rule 1 |
| Crash when switching languages quickly | [Mechvibes #435](https://github.com/hainguyents13/mechvibes/issues/435) | Rule 4 |
| Caps Lock closes the app | [Mechvibes #458](https://github.com/hainguyents13/mechvibes/issues) | Rule 4 and the fast-use test |
| Sounds stop, then play in a burst while streaming | [MechaKeys](https://www.answeroverflow.com/m/1257524320151015518) | Rule 3 |
| Delay on Bluetooth headphones | [Klack reviews](https://apps.apple.com/us/app/klack/id6446206067) | Rule 7 |
| Function and modifier keys are silent | [Klack reviews](https://apps.apple.com/us/app/klack/id6446206067) | Rule 5 |
| Should stay off for an external keyboard | [Klack reviews](https://apps.apple.com/us/app/klack/id6446206067) | "Which keyboards" rule |
| No shortcut to mute | [Mechvibes #126](https://github.com/hainguyents13/mechvibes/issues) | Shortcuts |
| No volume control by mouse wheel | [Mechvibes #356](https://github.com/hainguyents13/mechvibes/issues) | Corner panel |
| Worry about game anti-cheat | [MechSounds](https://github.com/beef-yogurt/MechSounds) | Games rule |

### What people ask for

| Wish or worry | Where | In Klybbi |
|---|---|---|
| More switch sounds, the most common wish | 4 of 10 Klack reviews shown, Hacker News | 24 switches plus Design in version 1, more with each update |
| Proof that it isn't a keylogger | Hacker News | The part that hears keys has no internet code, plus privacy checks and the first-run screen |
| Quiet in calls | Hacker News, Mechvibes users | Smart mute, on by default |
| Try it properly before paying | Hacker News | Everything is free, plus the demo on the website |
| Own MP3 files and muting single sounds | Mechvibes users | Import, and volume per key |
| No burst of sounds when a language keyboard corrects a word | Mechvibes 3.5.8 | "Keys sent by software" rule |
| Sound for on-screen keyboards | Mechvibes 3.5.8 | Separate switch |
| Silent number pad | Hacker News | Every key has a sound |
| A clear FAQ | Klack review | FAQ on the website |
| One payment or tips, no subscription | Hacker News, reviews | Free, with an optional Support button. If Pro comes later, it is one payment. |

### Other sources

- [kbsim recordings, MIT](https://github.com/tplai/kbsim)
- [Mechvibes built-in packs, CC BY 4.0](https://github.com/hainguyents13/mechvibes)
- [Keyslam: list of CC0 keyboard recordings](https://keyslam.com/sounds/)
- [keymesh: how 24 switches are grouped and credited](https://github.com/Rfluid/keymesh)
- [KhotKhot](https://github.com/genway/khotkhot), [Clackwell](https://clackwell.vercel.app/), [TubbyKeys](https://github.com/jherobred/TubbyKeys), [Clacket](https://github.com/th3r-dev/clacket), [KeyVibes](https://github.com/Jayvirsinh270/mechvibe), [Clacky](https://github.com/achao12311-droid/clacky), [Klakk](https://tryklakk.com/en/), [Haptyk](https://www.haptyk.com/)
- [SADIE II database: license for 3D sound data](https://york.ac.uk/sadie-project/database.html)
- [Mechvibes changelog](https://mechvibes.com/changelog)
- [Hacker News discussion of Klack](https://news.ycombinator.com/item?id=37395370)
- [Mechvibes: unsafe sound pack import, fixed](https://github.com/hainguyents13/mechvibes-dx/pull/116)
- [Keeby](https://getkeeby.com/), [Keeby for Windows](https://getkeeby.com/windows) and [its updates](https://getkeeby.com/updates)
- [Clacky in the Microsoft Store](https://apps.microsoft.com/detail/9nw9rbq8t4j8)
- [Mechvibes](https://mechvibes.com/)
- [Keyboard Sounds Pro](https://keyboardsounds.pro/) and its [comparison table](https://keyboardsounds.net/)
- [ThiccThocc on Steam](https://store.steampowered.com/app/4548720)
- [Thockly](https://hunted.space/dashboard/thockly)
- [Kachunk](https://apps.apple.com/app/id6795505375), [Thlick](https://apps.apple.com/app/id6831892172), [KeyTone](https://peerlist.io/arpitchugh/project/keytone), [TapNoise](https://producthunt.com/products/tapnoise)
- [Microsoft: low-latency audio](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/low-latency-audio)
- [CC BY 4.0 legal text](https://creativecommons.org/licenses/by/4.0/legalcode.en)
- [Microsoft: keyboard hooks and Raw Input](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc)

## 15. Terms and Privacy

This is a plan, not legal advice. A lawyer check is best. If there is no budget for one yet, promise only what is true and tested, and get the check before selling anything.

### Where people see them

| Place | What is shown |
|---|---|
| Website | `/privacy` and `/terms`, linked in the footer and beside the download button |
| First run | One short screen in plain words, with links to the full text |
| About window | Links to both, plus the app version, sound credits, library licenses, **Support Klybbi**, and **Report a problem**, which opens an email the user can read before sending |
| Sound Maker, Record | One line before the microphone turns on |

**First-run screen:**

> **Klybbi listens for key presses so it can play sounds.**
> It never saves or sends what you type.
> The microphone is only used when you press Record.
>
> Typing sounds work offline. Klybbi goes online only to check for updates.
>
> Everything is free. No account needed.
>
> [ Start ]   Privacy · Terms

### What the Privacy page must cover

| Topic | What it says |
|---|---|
| **Key presses** | Used at that moment to play a sound. Never saved, logged or sent. |
| **Microphone** | Used only during Record. Sounds stay on the PC, and the full recording is deleted after cutting. |
| **Smart mute** | Checks which app is in front, whether the microphone is in use, and whether a password box is active. Checked on the PC, never saved or sent. |
| **Settings** | Stored in `%APPDATA%\Klybbi` and removed when the app is uninstalled |
| **Your own sounds** | Stored in `Documents\Klybbi Sounds` and kept after uninstalling. If Windows backs up Documents to OneDrive, they are copied there too. Explain how to delete them. |
| **Internet** | One use only: the panel asks GitHub for the newest version, at most once a day, and this can be turned off. Typing is never part of it. |
| **Crash reports** | Never sent automatically. The user can choose to attach a log, and the log never contains keys. |
| **Website** | Typing in the demo stays in the browser. Vercel, our host, receives visitor details such as IP addresses. |
| **Shared links** | The sound settings are inside the link itself. The website never receives them. |
| **Downloading** | GitHub sends the installer and updates under its own privacy rules. We only see how many downloads there were. |
| **Support** | The button opens our `/support` page. The person's bank or e-wallet, or Ko-fi and PayPal, handles the payment. We may see a name, an amount, an email and a message, never card numbers. |
| **Emails to us** | What we keep, why, and for how long |
| **Rights and contact** | Who runs Klybbi, how to contact us, and how to ask to see or delete personal data |
| **Changes** | Date of the last update and a list of older versions |

### What the Terms page must cover

| Topic | What it says |
|---|---|
| **Using the app** | Free for personal and work use, on as many of your own PCs as you like |
| **Your sounds** | Sounds people make belong to them. A copy of a built-in switch keeps its original license. |
| **Imported sounds** | Only import or share sounds you have the right to use |
| **Not allowed** | Changing Klybbi to spy on someone's typing, or reselling the app or sounds we recorded ourselves |
| **Games** | Some games may object to background apps. We can't promise it is allowed in every game. |
| **No guarantee** | Provided as is, with limits on our responsibility as far as the law allows |
| **Support** | A gift, always optional. It unlocks nothing and buys nothing. |
| **If Pro comes later** | Everything free in version 1.0 stays free |
| **Updates** | Free. We can't promise how long we will keep making them. |
| **Ownership** | The code, name, mascot and our own recordings belong to us. Other built-in sounds belong to the people who recorded them and keep their own licenses, listed in the credits. |
| **Which law applies** | The country where Klybbi is run from |
| **Changes** | How people are told about new terms |

The community library in version 2 needs extra terms: upload rules, copyright reports, and removing sound packs.

### Laws to check

- **Philippines, if Klybbi is run from there:** the Data Privacy Act of 2012 (RA 10173), which includes the right to be informed.
- **EU and UK visitors:** GDPR may apply. It treats IP addresses as personal data and lists what a privacy page must say.
- **Vercel:** makes the site owner responsible for telling visitors how their data is used.

### Privacy checks before every release

- [ ] Watch the app's network traffic for one hour of normal use. The engine must connect to nothing, and the panel only to the update page.
- [ ] Turn the internet off. Everything must still work. Only updating may need internet.
- [ ] Type a unique test sentence, then search the app's folder and logs for it. It must not be there.
- [ ] The Windows microphone indicator appears only during Record.
- [ ] After Record, the full recording is gone.
- [ ] Uninstalling removes the settings and leaves the user's own sounds in Documents.
- [ ] The website sets no tracking cookies and loads nothing from other companies.
- [ ] The Terms and Privacy text in the app matches the website.

### How to write them

- Use short sentences in plain words, with a three-line summary at the top of each page.
- The website holds the official text. The app ships a copy, so it can be read offline.
- Whenever a feature changes what the app reads, saves or sends, update the Privacy page in the same release.

### Sources

- [Vercel Privacy Notice](https://vercel.com/legal/privacy-notice)
- [Data Privacy Act of 2012](https://www.privacy.gov.ph/data-privacy-act/)
- [European Commission: what GDPR covers](https://commission.europa.eu/law/law-topic/data-protection/information-business-and-organisations/application-gdpr_en)
- [GDPR Article 13: what to tell people](https://gdpr-info.eu/art-13-gdpr/)

## 16. Git workflow

Both repos work the same way.

### Branches

| Branch | What it holds | Who sees it |
|---|---|---|
| `main` | Released versions only | Everyone |
| `develop` | Finished tasks waiting for the next release | You and testers |
| `feat/...`, `fix/...`, `chore/...`, `docs/...` | One task in progress | You |
| `hotfix/...` | An urgent fix for a released version | You, then everyone |

```text
feat/tone-dial --> develop --> main --> v1.0.0
                      |
                      +--> v1.0.0-beta.1 (testers only)
```

### Each task

1. Start a branch from `develop`.
2. Build it in small commits.
3. Open a pull request into `develop`. The checks run automatically.
4. Test it by typing on the app, or by opening the Vercel preview.
5. Squash and merge, then delete the branch.

Unfinished work stays on its own branch. `develop` should always start and run, even though it isn't released.

**Commit messages:** `feat:`, `fix:`, `chore:` or `docs:`, then a short description, such as `feat: add corner panel`.

### Each release

1. Open a pull request from `develop` into `main`, with the version number and changelog.
2. Run the test list, quality targets and privacy checks.
3. Merge with a normal **merge commit**, not a squash, so the two branches keep the same history.
4. Tag it, such as `v1.0.0`.

| Repo | What happens then |
|---|---|
| Windows app | The tag builds the installer. Test it, scan it, then publish it in `klybbi-releases`. |
| Website | Merging into `main` updates the live site |

**Betas:** tag `develop`, such as `v1.0.0-beta.1`, and send that installer to the testers by a private link.

### Urgent fixes

1. Start `hotfix/...` from `main`.
2. Merge it into `main` and tag it, such as `v1.0.1`.
3. Merge `main` back into `develop` right away, or the bug will return in the next release.

### Keeping both repos in step

- Change the sound pack format in `klybbi-desktop` first, then in `klybbi-web`.
- Release the Windows app before the website shows a new feature or changes the Privacy page for it.

### Safety rules

- No direct commits or force-pushes to `main` or `develop`.
- Claude never merges into `main`, tags or publishes a release without asking first.
- Never commit passwords, keys or `.env` files.
- Keep long raw recordings out of git. Commit only the finished WAV files.
- Set `develop` as the default branch on GitHub, so pull requests go there. In Vercel, confirm that the production branch is `main`.
- Both branches of `klybbi-desktop` are protected on GitHub: changes only through a pull request with passing checks, and no force-push or deletion. Set up and tested on December 26, 2026. Do the same for `klybbi-web`.

## 17. Design

Minimalist: black, white and gray, with one quiet color that comes from the chosen switch. Color always means sound.

| Role | Light | Dark |
|---|---|---|
| Background | `#F4F4F5` | `#111112` |
| Panel and keys | `#FFFFFF` | `#1B1B1D` |
| Text and main button | `#18181A` | `#F2F2F3` |
| Quiet text | `#65656B` | `#A0A0A7` |
| Thin lines | `#E3E3E6` | `#303034` |
| Creamy group, warm sand | `#8C6A2E` | `#DDBB7C` |
| Thocky group, soft violet | `#6E6A9E` | `#A9A4DA` |
| Clicky group, dusty blue | `#3A76A6` | `#86BCE6` |
| Clacky group, muted red | `#B8505A` | `#E79199` |
| Quiet and special group, gray | `#65656B` | `#A0A0A7` |

- Each of the 5 sound groups has one color, and switches in a group share it.
- Only one color shows at a time: on the chosen switch, pressed keys and the on/off button.
- People who make their own sound can pick its color.
- Always show the switch name too, so nobody has to rely on color.
- No gradients, shadows or decoration. Leave plenty of empty space.
- One font, two weights: regular and medium.
- Text contrast is at least 4.5:1.
- The app and website share these colors and follow the person's light or dark setting.
- The mascot is black in light mode and white in dark mode. Its shape is not decided (section 13).

## 18. Selling Klybbi

> **Changed on December 27, 2026:** Klybbi will be a paid app: one payment, no subscription, and a license key by email. Everything below was written for a free app and is rewritten once the price and the trial are decided. Until then, the parts that still count are "How it could work", the fees and "Before the first sale".

**Decided on December 26, 2026:** Klybbi 1.0 is completely free. No trial, no account, no ads and nothing locked. Pro may come later, only if many people use the app.

### Our promises

- Everything in version 1.0 is free and stays free.
- If Pro comes, it only has **new** things.
- Never: ads, selling user data, or subscriptions.

### Support Klybbi

An optional button for people who want to say thanks.

| Way | Fee | Good for | Catch |
|---|---|---|---|
| **MariBank QR code** (Philippines) | None that we know of for us. The sender's app may charge them. Check with a real test. | People with GCash, Maya or a Philippine bank app | People who scan it see your account details, such as your name |
| **Ko-fi** (other countries) | 0% on one-time tips, if we turn off Ko-fi's extra features. PayPal takes its own fee. | Anyone in the world | Needs a PayPal account. No GCash. |
| **GitHub Sponsors** (later) | 0% from personal accounts | Developers | Only if the code is open source |

**The MariBank QR code**

- Since July 2026, a personal code is called **InstaPay QR**. **QR Ph** is now for businesses. For gifts, use the personal one. If we ever sell Pro, we need a business way to be paid.
- Ask MariBank if a personal code can be shown on a public website for gifts.
- Use a code **without a fixed amount**, so people choose how much to give.
- People can only send money with it, not take money out. Still, keep only a small balance in that account.
- Add a **Save QR** button, because someone on a phone can't scan their own screen. They save the picture and open it in GCash or their bank app.
- Show the name people should see before they send, so they know it is really us.
- Keep the picture only on our `/support` page, not inside the app. Then it can be changed at any time without an app update.
- Keep `klybbi-web` private, because old versions of the picture stay in a public repo forever.
- After every website update, scan the code to check that it is still ours.

**Where it goes**

- One `/support` page on the website, with the QR code and the Ko-fi button.
- Links to it in the website's footer, on the page people see **after** clicking Download, and in the app's About window.
- Never as a pop-up, never in the corner panel, and never before the download.

**Rules**

- Say "Klybbi is free. If you like it, you can support it."
- A gift unlocks nothing. If people got something back, it would be a sale, with sales rules and taxes.
- Thank people by name only if they say yes.
- Write down every gift, and ask an accountant how to report it.
- Don't count on it for income. Most people never tip.

### What it costs to run

| Need | Choice | Cost |
|---|---|---|
| Website | Vercel's free Hobby plan | $0 |
| Web address | klybbi.vercel.app | $0. klybbi.com is a small yearly cost. |
| Download | GitHub Releases, in `klybbi-releases` | $0 |
| Installer and updates | Velopack | $0 |
| Signing certificate | None for now | $0 |

klybbi.com was not registered on December 26, 2026, but anyone can take it. Buy it first if you can spend a little.

### Without a signing certificate

Windows doesn't know us yet, so people will see one of these:

| What people see | What it means | What we do |
|---|---|---|
| **Windows protected your PC** | A warning. **More info**, then **Run anyway**, opens the app. | Show a picture and these two clicks beside the download button |
| **Smart App Control blocked an app** | On some Windows 11 PCs. There is no "Run anyway". | Say it before the download. **Never** tell people to turn off their protection. They can still use the website. |

- The warning can come back with each new installer, so don't release tiny updates too often.
- Updates inside the app should show it less. Test this in the beta.
- Show the installer's SHA-256 code and VirusTotal result on the download page, so careful people can check it.

### Open source or private code?

**Not decided yet.** Open source means anyone can read the code. SignPath Foundation signs open source Windows apps for free.

| | Open source | Private |
|---|---|---|
| Windows warnings | Can apply for free signing, which should stop the Smart App Control block and reduce the first warning | Stay, until we pay for a certificate |
| "Is it a keylogger?" | People can check the code themselves | They have to trust us |
| Copying | Anyone can copy the app under another name. Our name and mascot stay ours. | Harder to copy |
| Adding Pro later | Harder. SignPath doesn't accept apps that also have a paid license for the same code, so Pro would need to be separate, such as sound packs. | Easier |

- SignPath decides who gets in, and its name shows as the publisher, not ours.
- Code can go from private to public later. Going back doesn't work, because copies stay out there. So start **private**, and decide before the beta.

### From visitor to user

1. Tries the keyboard on the website, or opens a sound a friend shared.
2. Clicks **Download free**, sees how to pass the Windows warning, and installs it.
3. Picks a favorite switch and makes a sound.
4. Shares the sound by link, and a friend starts at step 1.

### Before launch

- [ ] Trademark check done
- [ ] Download page: picture of the Windows warning, SHA-256 code, VirusTotal result
- [ ] Product page: icon, screenshots, short video, privacy link
- [ ] Support email
- [ ] QR code tested with ₱1 to ₱20 from GCash, Maya and one bank, by scanning and by using the saved picture
- [ ] Ko-fi page ready, and one small test tip received
- [ ] Vercel confirms that a Support button is allowed on the free plan. If not, put the `/support` page on another free host that allows it.
- [ ] Terms and Privacy match what the app really does
- [ ] Someone who has never seen Klybbi installs it without help

### Numbers to watch, without tracking anyone

Use only what GitHub already shows us. The app itself reports nothing.

| Number | What to do |
|---|---|
| Downloads each week | Low: improve the website demo and product page |
| Emails about the Windows warning | Many: improve the download page, then look at free signing |
| Problem reports | Fix the most common one first |
| What people ask for | Write it down. It shows what Pro could be. |

Show only real reviews. Never write or buy them.

### When to think about Pro

Our own starting point, not a proven rule: about **1,000 downloads a month for 3 months**, and people asking for something worth paying for.

**What Pro could have:** special sound packs recorded by us, and big new tools made after 1.0. Never something that was already free.

**How it could work**

- One payment, no subscription. Draft price: **$4.99, and about ₱149 in the Philippines**.
- Dodo Payments takes the money, handles sales tax and emails a license key. It accepts individuals with a Philippine ID. Polar is the backup.
- The key is checked online once. After that Pro works offline, on up to 3 PCs.

| What we keep per sale, before income tax | Dodo Payments | Polar |
|---|---|---|
| Fee | 4% + $0.40, plus 1.5% outside the US | 5% + $0.50, plus 1.5% for cards outside the US |
| From $4.99, with sales tax added on top | about $4.32 | about $4.17 |
| From ₱149, with the 12% VAT inside the price | about ₱99 | about ₱91 |
| GCash | Yes, from ₱50 | Not confirmed |
| Sending money to our bank | $5 each time under $1,000, or $25 for an international dollar transfer | $2 a month, plus 0.25% + $0.25, plus 1% to change currency |
| Refund | $1 | Not checked |
| Dispute, when a buyer asks their bank for the money back | $30 | Not checked |

These use about ₱64 to the dollar. Check all of it again before starting, because fees change.

**Before the first sale**

- [ ] Website moved to Vercel's paid plan (about $20 a month) or a free host that allows selling
- [ ] Terms, Privacy and the first-run screen updated for payments and the license key
- [ ] Business registered with the BIR, with an accountant's advice
- [ ] A real payment, license key and refund each tested once, including GCash

### Sources

- [SignPath Foundation](https://signpath.org/) and [its conditions](https://signpath.org/terms)
- [Vercel Hobby plan](https://vercel.com/docs/plans/hobby) and [a Vercel forum answer about donations](https://community.vercel.com/t/regarding-fair-use/392.md)
- [Ko-fi fees](https://help.ko-fi.com/hc/en-us/articles/360002506494) and [ways to pay](https://help.ko-fi.com/hc/en-us/articles/115003980093-How-do-I-get-paid)
- [MariBank transfers](https://www.maribank.ph/product/transfers) and [the July 2026 change to QR Ph and InstaPay QR](https://gulfnews.com/your-money/500k-in-real-time-automatic-bills-easier-cash-ins-3-new-philippine-payment-services-explained-1.500626118)
- [GitHub Sponsors fees and countries](https://docs.github.com/en/sponsors/getting-started-with-github-sponsors/about-github-sponsors)
- [Velopack](https://github.com/velopack/velopack)
- [Microsoft: code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- [Smart App Control, tested](https://www.itechtics.com/smart-app-control/) and [Microsoft Q&A about it](https://learn.microsoft.com/en-in/answers/questions/6024396/windows-smart-app-control-broken)
- Dodo Payments: [seller countries](https://docs.dodopayments.com/miscellaneous/accepted-countries-and-territories), [fees](https://dodopayments.com/pricing), [payouts](https://docs.dodopayments.com/features/payouts/payout-structure), [GCash](https://docs.dodopayments.com/features/payment-methods/asia-pacific), [price per country](https://docs.dodopayments.com/features/localized-pricing) and [license keys](https://docs.dodopayments.com/api-reference/licenses/activate-license)
- [Polar fees](https://polar.sh/docs/merchant-of-record/fees)
