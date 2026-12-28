"""Makes a switch from a Mechvibes pack that has a recording for each key.

    python from_mechvibes.py <pack folder> <profiles/name> "<our name>" "<recorded from>" <category>

Needs numpy, and ffmpeg in the PATH. The pack folder has config.json and its sound file, from
https://github.com/hainguyents13/mechvibes/tree/main/soundpacks/keyboard
"""
import json, pathlib, shutil, sys
import numpy as np
from sounds import BIG, LOUDNESS, cut, fits, heard, ms, read, write

pack, out, name, real, category = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), *sys.argv[3:6]
# The usual sounds, for keys without a recording, such as media keys: the first five that can
# be as loud as those of other switches.
USUAL = ["KeyF", "KeyJ", "KeyD", "KeyK", "KeyG", "KeyH", "KeyS", "KeyL"]
LONGEST_MS = {"down": 85, "up": 70}
# A release goes on after its marked end, and then there is silence.
TAIL_MS = 60


def main():
    config = json.loads((pack / "config.json").read_text("utf-8"))
    whole, keys = read(pack / config["audio_file"]), config["definitions"]
    sounds, same, files = {"down": {}, "up": {}}, {}, {}
    for key, parts in sorted(keys.items(), key=lambda item: (item[0] not in USUAL, item[0])):
        parts = [tuple(part) for part in parts["timing"]]
        # Some keys share a recording.
        files[key] = same.setdefault(parts[0], key)
        if files[key] == key:
            (start, middle), (_, end) = parts
            sounds["down"][key] = cut(whole[ms(start) : ms(middle)], LONGEST_MS["down"], category == "clicky")
            sounds["up"][key] = cut(whole[ms(middle) : ms(end + TAIL_MS)], LONGEST_MS["up"])

    usual = [key for key in USUAL if fits(sounds["down"][key], 20 * np.log10(LOUDNESS["down"]))][:5]
    shutil.rmtree(out / "sounds", ignore_errors=True)
    (out / "sounds").mkdir(parents=True)
    for motion, all_keys in sounds.items():
        level = {key: 20 * np.log10(heard(x)) for key, x in all_keys.items()}
        middle = np.median(list(level.values()))
        for key, x in all_keys.items():
            # Keeps a part of the real difference between keys.
            natural = 0.0 if key in usual else 0.6 * np.clip(level[key] - middle, -3, 3)
            wanted = 20 * np.log10(LOUDNESS[motion]) + natural + BIG.get(key, 0.0)
            write(out / "sounds" / f"{key}_{motion}.wav", x, wanted)

    names = lambda keys, motion: ", ".join(f'"{files[key]}_{motion}.wav"' for key in keys)
    lines = [f'{key} = {{ down = [{names([key], "down")}], up = [{names([key], "up")}] }}' for key in sorted(files)]
    (out / "profile.toml").write_text(f'''format_version = 1
name = "{name}"
author = "Hai Nguyen"
license = "CC BY 4.0"
description = "Recorded from {real}."
credits = """
Keyboard sounds from Mechvibes (https://mechvibes.com)
Recorded by Hai Nguyen: https://github.com/hainguyents13/mechvibes
Cut, balanced and converted to WAV for Klybbi. License text: LICENSE-mechvibes.txt
"""
category = "{category}"

# For keys without their own recording.
[default]
down = [{names(usual, "down")}]
up = [{names(usual, "up")}]

[keys]
{chr(10).join(lines)}

# Small, because every key already has its own sound.
[variation]
pitch_percent = 1.5
volume_percent = 5
''', "utf-8", newline="\n")
    print(f"{name}: {len(files)} keys, {len(same)} different recordings")


main()
