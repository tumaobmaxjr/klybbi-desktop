"""Makes a switch from a Mechvibes pack that has a recording for each key.

    python from_mechvibes.py <pack folder> <profiles/name> "<our name>" "<recorded from>" <category>

Needs numpy, and ffmpeg in the PATH. The pack folder has config.json and sound.ogg, from
https://github.com/hainguyents13/mechvibes/tree/main/soundpacks/keyboard
"""
import json, pathlib, shutil, subprocess, sys, wave
import numpy as np

RATE = 48_000
pack, out, name, real, category = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), *sys.argv[3:6]
# The usual sounds, for keys without a recording, such as media keys.
USUAL = ["KeyF", "KeyJ", "KeyD", "KeyK", "KeyG"]
BIG = {"Space": 1.0, "Enter": 1.0, "NumpadEnter": 1.0, "Backspace": 0.5}
# What `heard` in engine/src/builtin.rs wants for a normal press, and a softer release.
LOUDNESS = {"down": 2.05, "up": 1.35}
LONGEST_MS = {"down": 85, "up": 70}
# A release goes on after its marked end, and then there is silence.
TAIL_MS = 60


def ms(time):
    return int(time * RATE / 1000)


def heard(x):
    """The same as in engine/src/builtin.rs: deep tones count less."""
    smoothing, low, total = 1 - np.exp(-2 * np.pi * 700 / RATE), 0.0, 0.0
    for sample in x:
        low += smoothing * (sample - low)
        total += (sample - low) ** 2
    return total**0.5


def cut(x, motion):
    """From the start of the loudest part. Before it, a finger only touches the key, or an
    earlier sound fades out, and both would be heard as delay."""
    level = np.sqrt(np.convolve(x * x, np.ones(ms(1)) / ms(1), "same"))
    top = int(level.argmax())
    # A click can come a little before the landing.
    first = max(top - ms(25 if category == "clicky" and motion == "down" else 7), 0)
    loud = np.abs(x[first:])
    start = first + int(np.argmax(loud > loud.max() * 0.5))
    x = x[max(start - 36, 0) :][: ms(LONGEST_MS[motion])].copy()
    x[:20] *= np.linspace(0, 1, 20)
    end = min(ms(12), len(x) // 3)
    x[-end:] *= np.linspace(1, 0, end) ** 2
    return x


def main():
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", pack / "sound.ogg", "-ac", "1", "-ar", str(RATE), "-f", "s16le", "-"],
        check=True, capture_output=True).stdout
    whole = np.frombuffer(raw, "<i2") / 32768
    keys = json.loads((pack / "config.json").read_text("utf-8"))["definitions"]
    sounds, same, files = {"down": {}, "up": {}}, {}, {}
    for key, parts in sorted(keys.items(), key=lambda item: (item[0] not in USUAL, item[0])):
        parts = [tuple(part) for part in parts["timing"]]
        # Some keys share a recording.
        files[key] = same.setdefault(parts[0], key)
        if files[key] == key:
            (start, middle), (_, end) = parts
            sounds["down"][key] = cut(whole[ms(start) : ms(middle)], "down")
            sounds["up"][key] = cut(whole[ms(middle) : ms(end + TAIL_MS)], "up")

    shutil.rmtree(out / "sounds", ignore_errors=True)
    (out / "sounds").mkdir(parents=True)
    for motion, all_keys in sounds.items():
        level = {key: 20 * np.log10(heard(x)) for key, x in all_keys.items()}
        middle = np.median(list(level.values()))
        for key, x in all_keys.items():
            # Keeps a part of the real difference between keys.
            natural = 0.0 if key in USUAL else 0.6 * np.clip(level[key] - middle, -3, 3)
            wanted = 20 * np.log10(LOUDNESS[motion]) + natural + BIG.get(key, 0.0)
            x = x * 10 ** ((wanted - level[key]) / 20)
            peak = np.abs(x).max()
            if not 0.26 <= peak <= 0.74:
                print(f"{motion} {key}: peak {peak:.2f} was changed")
                x = x * np.clip(peak, 0.26, 0.74) / peak
            with wave.open(str(out / "sounds" / f"{key}_{motion}.wav"), "wb") as file:
                file.setparams((1, 2, RATE, 0, "NONE", ""))
                file.writeframes((x * 32767).round().astype("<i2").tobytes())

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
down = [{names(USUAL, "down")}]
up = [{names(USUAL, "up")}]

[keys]
{chr(10).join(lines)}

# Small, because every key already has its own sound.
[variation]
pitch_percent = 1.5
volume_percent = 5
''', "utf-8", newline="\n")
    print(f"{name}: {len(files)} keys, {len(same)} different recordings")


main()
