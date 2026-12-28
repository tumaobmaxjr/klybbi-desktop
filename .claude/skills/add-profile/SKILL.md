---
name: add-profile
description: Add a switch to profiles/ in klybbi-desktop, from recordings to a finished sound pack. Use when adding or changing a built-in switch or its sounds.
---

# Add a profile

`profile-spec/FORMAT.md` is the format. `profiles/custard` is a finished example.

1. **License first.** Read it on the original page. Stop and ask if it is unclear, or if it doesn't allow commercial use, because the Support button can bring in money. Save the license text in the profile folder.
   For a Mechvibes pack with a recording for each key, `from_mechvibes.py` does steps 3 to 6. `from_kbsim.py` does it for kbsim.
2. **Listen and choose.** Leave out recordings that are noisy, cut off or much quieter than the others.
3. **Convert** to WAV, 48 kHz, 16-bit, mono.
4. **Trim** everything before the click. It must reach half of its loudest level within 1 ms, because a quiet start is heard as delay. Fade both ends so nothing pops.
5. **Match the volume.** Compare how loud the sounds are, not only their peaks. Keep the peaks between 0.25 and 0.75 of the maximum. Space and Enter may be a bit louder than normal keys, and releases softer.
6. **Write `profile.toml`.** Use one of our own switch names. Give Space, Enter and Backspace their own sounds if there are any, and `NumpadEnter` the same as `Enter`.
7. **Add it to `CREDITS.md`** in the same commit: source link, commit or date, files used, license, date checked and what was changed.
8. **Build it in:** every folder in `profiles/` is built in by itself. Add the name to the first test in `engine/src/builtin.rs`. The tests there check it.
9. Run the `check` skill, then ask the user to type on it: `klybbi-engine.exe <name>`. Tests can't judge sound.
10. After the merge, tell the website session. It copies the folder that `cargo run --release -p klybbi-engine --example export_switches -- <folder>` writes.
