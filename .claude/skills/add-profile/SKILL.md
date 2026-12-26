---
name: add-profile
description: Add a switch to profiles/ in klybbi-desktop, from recordings to a finished sound pack. Use when adding or changing a built-in switch or its sounds.
---

# Add a profile

`profile-spec/FORMAT.md` is the format. `profiles/custard` is a finished example.

1. **License first.** Read it on the original page. Stop and ask if it is unclear, or if it doesn't allow use in an app that may be sold later. Save the license text in the profile folder.
2. **Listen and choose.** Leave out recordings that are noisy, cut off or much quieter than the others.
3. **Convert** to WAV, 48 kHz, 16-bit, mono.
4. **Trim** everything before the click. It must reach half of its loudest level within 1 ms, because a quiet start is heard as delay. Fade both ends so nothing pops.
5. **Match the volume.** Compare how loud the sounds are, not only their peaks. Keep the peaks between 0.25 and 0.75 of the maximum. Space and Enter may be a bit louder than normal keys, and releases softer.
6. **Write `profile.toml`.** Use one of our own switch names. Give Space, Enter and Backspace their own sounds if there are any, and `NumpadEnter` the same as `Enter`.
7. **Add it to `CREDITS.md`** in the same commit: source link, commit or date, files used, license, date checked and what was changed.
8. **Build it in:** add it to `engine/build.rs` and `engine/src/builtin.rs`, so the tests there check it too.
9. Run the `check` skill, then ask the user to type on it. Tests can't judge sound.
