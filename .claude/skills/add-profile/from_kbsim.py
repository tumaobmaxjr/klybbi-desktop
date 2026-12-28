"""Makes a switch from the kbsim recordings: five normal presses, and one each for the big keys.

    python from_kbsim.py <recordings> <profiles/name> "<our name>" "<recorded from>" <category> [leave out ...]

Needs numpy, and ffmpeg in the PATH. The recordings are press/*.mp3 and release/*.mp3, from
https://github.com/tplai/kbsim/tree/master/src/assets/audio
Leave out bad releases, such as release/ENTER. Those keys use the normal release.
"""
import pathlib, shutil, sys
import numpy as np
from sounds import BIG, LOUDNESS, LOWEST, RATE, cut, heard, ms, read, write

source, out, name, real, category = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), *sys.argv[3:6]
left_out = sys.argv[6:]
NORMAL = [f"GENERIC_R{number}" for number in range(5)]
KEYS = {"Space": "SPACE", "Enter": "ENTER", "Backspace": "BACKSPACE"}
LONGEST_MS = {"down": 120, "up": 90}


def without_rumble(x, below=90):
    """Takes out what is deeper than any switch, such as a desk or the traffic outside."""
    keep = np.exp(-2 * np.pi * below / RATE)
    for _ in range(2):
        y, last, before = np.empty_like(x), 0.0, x[0]
        for at, sample in enumerate(x):
            last = keep * (last + sample - before)
            y[at], before = last, sample
        x = y
    return x


def without_hiss(x):
    """Ends where only the noise of the room is left. It would become loud too."""
    level = 20 * np.log10(np.sqrt(np.convolve(x * x, np.ones(ms(3)) / ms(3), "same")) + 1e-9)
    noise = np.median(level[-len(x) // 5 :])
    above = np.flatnonzero(level > max(noise + 4, level.max() - 45))
    x = x[: max(above[-1] + ms(6), ms(25))].copy()
    end = len(x) // 2
    x[-end:] *= np.linspace(1, 0, end) ** 1.5
    return x


def shorter(x, wanted):
    """Lets a soft and long sound fade sooner, until it isn't too loud with the lowest peak."""
    fade = np.exp(-np.arange(len(x)) / ms(60))
    while LOWEST / np.abs(x).max() * heard(x) > 10 ** ((wanted + 0.5) / 20):
        x = x * fade
    return x


def make(recording, file, motion, louder=0.0):
    clicky = category == "clicky" and motion == "down"
    x = cut(without_rumble(read(source / f"{recording}.mp3")), LONGEST_MS[motion], clicky)
    wanted = 20 * np.log10(LOUDNESS[motion]) + louder
    write(out / "sounds" / file, shorter(without_hiss(x), wanted), wanted)


def main():
    shutil.rmtree(out / "sounds", ignore_errors=True)
    (out / "sounds").mkdir(parents=True)
    down = [f"key_down_{number}.wav" for number in range(1, 6)]
    for recording, file in zip(NORMAL, down):
        make(f"press/{recording}", file, "down")
    make("release/GENERIC", "key_up_1.wav", "up")
    keys = []
    for key, recording in KEYS.items():
        file = key.lower()
        lines = [f'down = ["{file}_down_1.wav"]']
        make(f"press/{recording}", f"{file}_down_1.wav", "down", BIG[key])
        if f"release/{recording}" not in left_out:
            make(f"release/{recording}", f"{file}_up_1.wav", "up", BIG[key])
            lines.append(f'up = ["{file}_up_1.wav"]')
        for same in (key, "NumpadEnter") if key == "Enter" else (key,):
            keys.append("\n".join([f"[keys.{same}]", *lines]))

    (out / "profile.toml").write_text(f'''format_version = 1
name = "{name}"
author = "Thomas Lai"
license = "MIT"
description = "Recorded from {real}."
credits = """
Recordings by Thomas Lai for kbsim: https://github.com/tplai/kbsim
Trimmed, balanced and converted to WAV for Klybbi. License text: LICENSE-kbsim.md
"""
category = "{category}"

[default]
down = [{", ".join(f'"{file}"' for file in down)}]
up = ["key_up_1.wav"]

{(chr(10) * 2).join(keys)}

[variation]
pitch_percent = 3
volume_percent = 10
''', "utf-8", newline="\n")


main()
