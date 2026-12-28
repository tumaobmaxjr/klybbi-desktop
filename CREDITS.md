# Credits

Every built-in recording, and the font, is listed here with proof of its license.

## Custard

- **Recorded from:** NovelKeys Cream
- **Source:** kbsim by Thomas Lai, https://github.com/tplai/kbsim
- **Files used:** in `src/assets/audio/cream/`, all of `press/` and all of `release/` except `ENTER.mp3`, at commit `ba103f3b0afa9dab80447aa2e7e2ed80b6bd80e4`
- **License:** MIT, full text in `profiles/custard/LICENSE-kbsim.md`
- **License checked:** December 26, 2026, in the repo's `LICENSE.md`
- **Changes:** converted from 44.1 kHz MP3 to 48 kHz 16-bit mono WAV, trimmed the quiet part before each click (1 to 30 ms), short fades at both ends, and changed the volume of each file so they fit together. The Enter release was left out because it was recorded much quieter than the others.
- **Still to do:** the license doesn't mention the recordings separately, so ask the author to confirm it covers them

## Bamboo

- **Recorded from:** Holy Panda
- **Source:** kbsim by Thomas Lai, https://github.com/tplai/kbsim
- **Files used:** in `src/assets/audio/holypanda/`, all of `press/`, and `BACKSPACE.mp3` and `GENERIC.mp3` from `release/`, at commit `ba103f3b0afa9dab80447aa2e7e2ed80b6bd80e4`
- **License:** MIT, full text in `profiles/bamboo/LICENSE-kbsim.md`
- **License checked:** December 26, 2026, in the repo's `LICENSE.md`
- **Changes:** converted from 44.1 kHz MP3 to 48 kHz 16-bit mono WAV, trimmed the quiet part before each sound (1 to 28 ms, for Space also a soft first touch), cut the rumble after the normal release and the hiss after Space, short fades at both ends, and changed the volume of each file so they fit together. The Space and Enter releases were left out because the recordings are cut off.
- **Still to do:** the same question to the author as for Custard

## Pepper

- **Recorded from:** Cherry MX Black
- **Source:** kbsim by Thomas Lai, https://github.com/tplai/kbsim
- **Files used:** in `src/assets/audio/mxblack/`, all of `press/` and all of `release/` except `ENTER.mp3`, at commit `ba103f3b0afa9dab80447aa2e7e2ed80b6bd80e4`
- **License:** MIT, full text in `profiles/pepper/LICENSE-kbsim.md`
- **License checked:** December 26, 2026, in the repo's `LICENSE.md`
- **Changes:** converted from 44.1 kHz MP3 to 48 kHz 16-bit mono WAV, trimmed the quiet part before each sound (3 to 26 ms) and a second knock at the end of the Space release, short fades at both ends, and changed the volume of each file so they fit together. The Enter release was left out because it is mostly hiss.
- **Still to do:** the same question to the author as for Custard

## Thunder

- **Recorded from:** Kailh Box Navy
- **Source:** kbsim by Thomas Lai, https://github.com/tplai/kbsim
- **Files used:** in `src/assets/audio/boxnavy/`, all of `press/` and `release/`, at commit `ba103f3b0afa9dab80447aa2e7e2ed80b6bd80e4`
- **License:** MIT, full text in `profiles/thunder/LICENSE-kbsim.md`
- **License checked:** December 26, 2026, in the repo's `LICENSE.md`
- **Changes:** converted from 44.1 kHz MP3 to 48 kHz 16-bit mono WAV, trimmed the quiet part before each sound (1 to 36 ms), short fades at both ends, and changed the volume of each file so they fit together. In the Space press, the click is 8 dB louder and 14 ms of near silence between the click and the landing was cut out.
- **Still to do:** the same question to the author as for Custard

## Plum

- **Recorded from:** Topre Purple Hybrid
- **Source:** Keyboard sounds from Mechvibes (https://mechvibes.com), recorded by Hai Nguyen, https://github.com/hainguyents13/mechvibes
- **Files used:** `sound.ogg` and `config.json` in `soundpacks/keyboard/topre-purple-hybrid-pbt/`, at commit `a39e0b8a224cdcd7b66979fcd3fe12c76222bfe2`
- **License:** CC BY 4.0, full text in `profiles/plum/LICENSE-mechvibes.txt`
- **License checked:** December 28, 2026, in the repo's `soundpacks/LICENSE`, which says that these recordings are the maintainer's own
- **Changes:** cut into one press and one release for each key by `.claude/skills/add-profile/from_mechvibes.py`, without the quiet part before each sound, converted to 48 kHz 16-bit mono WAV, short fades at both ends, and changed the volume so that keys fit together but keep a part of their difference.

## Onyx

- **Recorded from:** Cherry MX Black
- **Source:** Keyboard sounds from Mechvibes (https://mechvibes.com), recorded by Hai Nguyen, https://github.com/hainguyents13/mechvibes
- **Files used:** `sound.ogg` and `config.json` in `soundpacks/keyboard/cherrymx-black-abs/`, at commit `a39e0b8a224cdcd7b66979fcd3fe12c76222bfe2`
- **License:** CC BY 4.0, full text in `profiles/onyx/LICENSE-mechvibes.txt`
- **License checked:** December 28, 2026, in the repo's `soundpacks/LICENSE`, which says that these recordings are the maintainer's own
- **Changes:** cut into one press and one release for each key by `.claude/skills/add-profile/from_mechvibes.py`, without the quiet part before each sound, converted to 48 kHz 16-bit mono WAV, short fades at both ends, and changed the volume so that keys fit together but keep a part of their difference.

## Cocoa

- **Recorded from:** Cherry MX Brown
- **Source:** Keyboard sounds from Mechvibes (https://mechvibes.com), recorded by Hai Nguyen, https://github.com/hainguyents13/mechvibes
- **Files used:** `sound.ogg` and `config.json` in `soundpacks/keyboard/cherrymx-brown-pbt/`, at commit `a39e0b8a224cdcd7b66979fcd3fe12c76222bfe2`
- **License:** CC BY 4.0, full text in `profiles/cocoa/LICENSE-mechvibes.txt`
- **License checked:** December 28, 2026, in the repo's `soundpacks/LICENSE`, which says that these recordings are the maintainer's own
- **Changes:** cut into one press and one release for each key by `.claude/skills/add-profile/from_mechvibes.py`, without the quiet part before each sound, converted to 48 kHz 16-bit mono WAV, short fades at both ends, and changed the volume so that keys fit together but keep a part of their difference.

## Bluebird

- **Recorded from:** Cherry MX Blue
- **Source:** Keyboard sounds from Mechvibes (https://mechvibes.com), recorded by Hai Nguyen, https://github.com/hainguyents13/mechvibes
- **Files used:** `sound.ogg` and `config.json` in `soundpacks/keyboard/cherrymx-blue-pbt/`, at commit `a39e0b8a224cdcd7b66979fcd3fe12c76222bfe2`
- **License:** CC BY 4.0, full text in `profiles/bluebird/LICENSE-mechvibes.txt`
- **License checked:** December 28, 2026, in the repo's `soundpacks/LICENSE`, which says that these recordings are the maintainer's own
- **Changes:** cut into one press and one release for each key by `.claude/skills/add-profile/from_mechvibes.py`, without the quiet part before each sound, converted to 48 kHz 16-bit mono WAV, short fades at both ends, and changed the volume so that keys fit together but keep a part of their difference.

## Figtree, the font of the panel

- **Source:** Figtree by Erik Kennedy, https://github.com/erikdkennedy/figtree
- **Files used:** `Figtree-Regular.ttf` and `Figtree-Medium.ttf`, at commit `032dfa7fe219ef3a02890d6d3add84eacc9aebfe`
- **License:** SIL Open Font License 1.1, full text in `panel/fonts/OFL.txt`
- **License checked:** December 27, 2026, in the repo's `OFL.txt`
- **Changes:** none
