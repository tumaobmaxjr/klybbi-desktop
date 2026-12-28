"""What from_mechvibes.py and from_kbsim.py share. Needs numpy, and ffmpeg in the PATH."""
import subprocess, wave
import numpy as np

RATE = 48_000
# What `heard` in engine/src/builtin.rs wants for a normal press, and a softer release.
LOUDNESS = {"down": 2.05, "up": 1.35}
# The peaks that are allowed there, with a little room.
LOWEST, HIGHEST = 0.26, 0.74
# How many dB louder than other keys.
BIG = {"Space": 1.0, "Enter": 1.0, "NumpadEnter": 1.0, "Backspace": 0.5}


def read(path):
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-ac", "1", "-ar", str(RATE), "-f", "s16le", "-"],
        check=True, capture_output=True).stdout
    return np.frombuffer(raw, "<i2") / 32768


def ms(time):
    return int(time * RATE / 1000)


def heard(x):
    """The same as in engine/src/builtin.rs: deep tones count less."""
    smoothing, low, total = 1 - np.exp(-2 * np.pi * 700 / RATE), 0.0, 0.0
    for sample in x:
        low += smoothing * (sample - low)
        total += (sample - low) ** 2
    return total**0.5


def cut(x, longest, clicky=False):
    """From the start of the loudest part. Before it, a finger only touches the key, or an
    earlier sound fades out, and both would be heard as delay."""
    level = np.sqrt(np.convolve(x * x, np.ones(ms(1)) / ms(1), "same"))
    top = int(level.argmax())
    # A click can come a little before the landing.
    first = max(top - ms(25 if clicky else 7), 0)
    loud = np.abs(x[first:])
    start = first + int(np.argmax(loud > loud.max() * 0.5))
    x = x[max(start - 36, 0) :][: ms(longest)].copy()
    x[:20] *= np.linspace(0, 1, 20)
    end = min(ms(12), len(x) // 3)
    x[-end:] *= np.linspace(1, 0, end) ** 2
    return x


def fits(x, wanted):
    """Whether it can be as loud as wanted, in dB of `heard`, with a peak that is allowed."""
    peak = np.abs(x).max() * 10 ** (wanted / 20) / heard(x)
    return LOWEST <= peak <= HIGHEST


def write(path, x, wanted):
    """Makes it as loud as wanted, in dB of `heard`."""
    x = x * 10 ** ((wanted - 20 * np.log10(heard(x))) / 20)
    peak = np.abs(x).max()
    if not LOWEST <= peak <= HIGHEST:
        print(f"{path.name}: peak {peak:.2f} was changed")
        x = x * np.clip(peak, LOWEST, HIGHEST) / peak
    with wave.open(str(path), "wb") as file:
        file.setparams((1, 2, RATE, 0, "NONE", ""))
        file.writeframes((x * 32767).round().astype("<i2").tobytes())
