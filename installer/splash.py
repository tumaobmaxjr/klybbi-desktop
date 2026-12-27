"""Draws splash.gif, what people see while Klybbi is installed: its name, typed on small keys.

    python installer/splash.py

Needs Pillow. The colors and the look of the keys are those of the panel.
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

FOLDER = Path(__file__).parent
FONT = FOLDER.parent / "panel" / "fonts" / "Figtree-Medium.ttf"

SIZE = (400, 200)
BACKGROUND, KEY, TEXT = (0x11, 0x11, 0x12), (0x1B, 0x1B, 0x1D), (0xF2, 0xF2, 0xF3)
QUIET, LINE, SAND = (0xA0, 0xA0, 0xA7), (0x30, 0x30, 0x34), (0xDD, 0xBB, 0x7C)

WORD = "KLYBBI"
KEY_SIZE, GAP, TOP, ROUND, TRAVEL = 44, 8, 58, 9, 3

# Velopack shows every frame equally long.
FRAME_MS = 40
FRAMES_PER_KEY, FRAMES_DOWN, FRAMES = 5, 4, 48

# Drawn this much larger and then made smaller, so the edges are smooth.
FINE = 4


def mix(start, end, part):
    return tuple(round(a + (b - a) * part) for a, b in zip(start, end))


def draw(frame):
    image = Image.new("RGB", [side * FINE for side in SIZE], BACKGROUND)
    pen = ImageDraw.Draw(image)

    def box(left, top, right, bottom, radius, color):
        place = [value * FINE for value in (left, top, right, bottom)]
        pen.rounded_rectangle([place[0], place[1], place[2] - 1, place[3] - 1], radius * FINE, color)

    def write(x, y, size, text, color):
        font = ImageFont.truetype(str(FONT), size * FINE)
        pen.text((x * FINE, y * FINE), text, color, font, anchor="mm")

    left = (SIZE[0] - len(WORD) * KEY_SIZE - (len(WORD) - 1) * GAP) / 2
    for place, letter in enumerate(WORD):
        x = left + place * (KEY_SIZE + GAP)
        since = frame - place * FRAMES_PER_KEY
        down = 0 <= since < FRAMES_DOWN
        # The color stays a moment after the key is up again.
        glow = 1 if down else max(0, 1 - (since - FRAMES_DOWN + 1) / 5) if since > 0 else 0
        face, edge = mix(KEY, SAND, glow), mix(LINE, SAND, glow)
        bottom = TOP + KEY_SIZE
        if down:
            box(x, TOP + TRAVEL, x + KEY_SIZE, bottom, ROUND, face)
            middle = (TOP + TRAVEL + bottom) / 2
        else:
            # The thicker line below is the side of the key.
            box(x, TOP, x + KEY_SIZE, bottom, ROUND, edge if glow < 1 else LINE)
            box(x + 1, TOP + 1, x + KEY_SIZE - 1, bottom - TRAVEL - 1, ROUND - 1, face)
            middle = (TOP + bottom - TRAVEL) / 2
        write(x + KEY_SIZE / 2, middle, 18, letter, mix(TEXT, KEY, glow))
    write(SIZE[0] / 2, 140, 14, "Installing…", QUIET)

    image = image.resize(SIZE, Image.Resampling.LANCZOS)
    pen = ImageDraw.Draw(image)
    pen.rectangle([0, 0, SIZE[0] - 1, SIZE[1] - 1], outline=LINE)
    # Pillow joins equal frames into one long one. A pixel that nobody can see keeps them apart.
    image.putpixel((0, 0), mix(LINE, BACKGROUND, frame % 2 / 8))
    return image


def main():
    frames = [draw(frame) for frame in range(FRAMES)]
    everything = Image.new("RGB", (SIZE[0], SIZE[1] * FRAMES))
    for number, frame in enumerate(frames):
        everything.paste(frame, (0, number * SIZE[1]))
    palette = everything.quantize(256, dither=Image.Dither.NONE)
    first, *others = [f.quantize(palette=palette, dither=Image.Dither.NONE) for f in frames]
    file = FOLDER / "splash.gif"
    first.save(file, save_all=True, append_images=others, duration=FRAME_MS, loop=0, optimize=False)
    with Image.open(file) as saved:
        assert saved.n_frames == FRAMES, "Pillow left frames out, so the speed would be wrong"


if __name__ == "__main__":
    main()
