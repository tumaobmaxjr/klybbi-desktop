"""Draws everything with the mascot that is not drawn by the app itself.

    python installer/pictures.py

- klybbi.svg: the logo, for the website and posts
- klybbi.ico: the icon of the programs, the same picture
- splash.gif: what people see while Klybbi is installed. The mascot types the name.

Needs Pillow. The colors and the keys are those of the panel. The app draws the same mascot
in `engine/src/tray.rs` and `panel/src/widgets.rs`, so change it there too.
"""

from math import cos, pi, sin
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

FOLDER = Path(__file__).parent
FONT = FOLDER.parent / "panel" / "fonts" / "Figtree-Medium.ttf"

BACKGROUND, KEY, TEXT = (0x11, 0x11, 0x12), (0x1B, 0x1B, 0x1D), (0xF2, 0xF2, 0xF3)
QUIET, LINE, SAND = (0xA0, 0xA0, 0xA7), (0x30, 0x30, 0x34), (0xDD, 0xBB, 0x7C)
BLACK = (0x18, 0x18, 0x1A)

# The mascot: left, top, right, bottom, how round it is above and how round it is below.
# It stands on the middle of its bottom, at 0, 0.
BODY = (-27, -43, 27, 0, 27, 9)
EYES = [(x - 3, -25.5, x + 3, -14.5, 3, 3) for x in (-9.5, 9.5)]

# The icon is 64 x 64: the mascot on a square with round corners.
ICON_ROUND, ICON_MASCOT = 15, 0.76
# In the smallest icons, a bigger mascot is easier to see.
ICON_SMALL, ICON_SMALL_MASCOT = 24, 0.92
ICON_SIZES = [16, 20, 24, 32, 40, 48, 64, 256]

SPLASH = (400, 200)
WORD = "KLYBBI"
KEY_SIZE, GAP, TOP, ROUND, TRAVEL = 44, 8, 94, 9, 3
MASCOT = 0.68

# Velopack shows every frame equally long.
FRAME_MS = 40
# The mascot stands on a key, jumps to the next one, and at the end back to the first.
STAND, JUMP, JUMP_BACK = 3, 5, 9
FRAMES = len(WORD) * (STAND + JUMP) - JUMP + JUMP_BACK

# Drawn this much larger and then made smaller, so the edges are smooth.
FINE = 8


def mix(start, end, part):
    return tuple(round(a + (b - a) * part) for a, b in zip(start, end))


def outline(left, top, right, bottom, above, below):
    corners = [
        (left + above, top + above, above, pi),
        (right - above, top + above, above, 1.5 * pi),
        (right - below, bottom - below, below, 0),
        (left + below, bottom - below, below, 0.5 * pi),
    ]
    for x, y, radius, start in corners:
        for step in range(25):
            angle = start + step / 24 * pi / 2
            yield x + radius * cos(angle), y + radius * sin(angle)


def mascot(pen, x, y, size, color, eyes, squish=0.0):
    """Stands at x, y. `squish` goes from 0 to 1."""
    wide, high = size * (1 + 0.12 * squish), size * (1 - 0.26 * squish)
    for part, paint in [(BODY, color), *((eye, eyes) for eye in EYES)]:
        pen.polygon([((x + a * wide) * FINE, (y + b * high) * FINE) for a, b in outline(*part)], paint)


def stand(size):
    """Where a mascot of this size stands, to be in the middle of the icon."""
    return round(32 - BODY[1] * size / 2, 2)


def icon(size):
    big = ICON_SMALL_MASCOT if size <= ICON_SMALL else ICON_MASCOT
    image = Image.new("RGBA", (64 * FINE, 64 * FINE), (*SAND, 0))
    pen = ImageDraw.Draw(image)
    pen.rounded_rectangle([0, 0, 64 * FINE - 1, 64 * FINE - 1], ICON_ROUND * FINE, SAND)
    mascot(pen, 32, stand(big), big, BLACK, SAND)
    return image.resize((size, size), Image.Resampling.LANCZOS)


def svg():
    def path(part):
        left, top, right, bottom, above, below = part
        return (
            f"M{left} {top + above}A{above} {above} 0 0 1 {left + above} {top}"
            f"H{right - above}A{above} {above} 0 0 1 {right} {top + above}"
            f"V{bottom - below}A{below} {below} 0 0 1 {right - below} {bottom}"
            f"H{left + below}A{below} {below} 0 0 1 {left} {bottom - below}Z"
        )

    black, sand = ("#" + bytes(color).hex() for color in (BLACK, SAND))
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <!-- Made by pictures.py. -->
  <rect width="64" height="64" rx="{ICON_ROUND}" fill="{sand}"/>
  <g transform="translate(32 {stand(ICON_MASCOT)}) scale({ICON_MASCOT})">
    <path fill="{black}" d="{path(BODY)}"/>
    <path fill="{sand}" d="{''.join(map(path, EYES))}"/>
  </g>
</svg>
"""


def splash(frame):
    image = Image.new("RGB", [side * FINE for side in SPLASH], BACKGROUND)
    pen = ImageDraw.Draw(image)

    def box(left, top, right, bottom, radius, color):
        place = [value * FINE for value in (left, top, right, bottom)]
        pen.rounded_rectangle([place[0], place[1], place[2] - 1, place[3] - 1], radius * FINE, color)

    def write(x, y, size, text, color):
        font = ImageFont.truetype(str(FONT), size * FINE)
        pen.text((x * FINE, y * FINE), text, color, font, anchor="mm")

    left = (SPLASH[0] - len(WORD) * KEY_SIZE - (len(WORD) - 1) * GAP) / 2
    for place, letter in enumerate(WORD):
        x = left + place * (KEY_SIZE + GAP)
        since = (frame - place * (STAND + JUMP)) % FRAMES
        down = since < STAND
        # The color stays a moment after the key is up again.
        glow = 1 if down else max(0, 1 - (since - STAND + 1) / 6)
        face, edge = mix(KEY, SAND, glow), mix(LINE, SAND, glow)
        bottom = TOP + KEY_SIZE
        if down:
            box(x, TOP + TRAVEL, x + KEY_SIZE, bottom, ROUND, face)
            middle = (TOP + TRAVEL + bottom) / 2
        else:
            # The thicker line below is the side of the key.
            box(x, TOP, x + KEY_SIZE, bottom, ROUND, edge)
            box(x + 1, TOP + 1, x + KEY_SIZE - 1, bottom - TRAVEL - 1, ROUND - 1, face)
            middle = (TOP + bottom - TRAVEL) / 2
        write(x + KEY_SIZE / 2, middle, 18, letter, mix(TEXT, KEY, glow))
    write(SPLASH[0] / 2, 168, 14, "Installing…", QUIET)

    place, since = divmod(frame, STAND + JUMP)
    place = min(place, len(WORD) - 1)
    since = frame - place * (STAND + JUMP)
    middle = left + place * (KEY_SIZE + GAP) + KEY_SIZE / 2
    if since < STAND:
        mascot(pen, middle, TOP + TRAVEL, MASCOT, TEXT, BACKGROUND, [0.7, 1, 0.5][since])
    else:
        back = place == len(WORD) - 1
        part = (since - STAND + 1) / ((JUMP_BACK if back else JUMP) + 1)
        far = -place if back else 1
        height = (44 if back else 20) * 4 * part * (1 - part)
        # Stretched on the way up and down.
        mascot(pen, middle + far * part * (KEY_SIZE + GAP), TOP - height, MASCOT, TEXT, BACKGROUND, -0.3)

    image = image.resize(SPLASH, Image.Resampling.LANCZOS)
    pen = ImageDraw.Draw(image)
    pen.rectangle([0, 0, SPLASH[0] - 1, SPLASH[1] - 1], outline=LINE)
    # Pillow joins equal frames into one long one. A pixel that nobody can see keeps them apart.
    image.putpixel((0, 0), mix(LINE, BACKGROUND, frame % 2 / 8))
    return image


def save_splash(file):
    frames = [splash(frame) for frame in range(FRAMES)]
    everything = Image.new("RGB", (SPLASH[0], SPLASH[1] * FRAMES))
    for number, frame in enumerate(frames):
        everything.paste(frame, (0, number * SPLASH[1]))
    palette = everything.quantize(256, dither=Image.Dither.NONE)
    first, *others = [f.quantize(palette=palette, dither=Image.Dither.NONE) for f in frames]
    first.save(file, save_all=True, append_images=others, duration=FRAME_MS, loop=0, optimize=False)
    with Image.open(file) as saved:
        assert saved.n_frames == FRAMES, "Pillow left frames out, so the speed would be wrong"


def main():
    (FOLDER / "klybbi.svg").write_text(svg(), encoding="utf-8", newline="\n")
    *smaller, largest = [icon(size) for size in ICON_SIZES]
    sizes = [(size, size) for size in ICON_SIZES]
    largest.save(FOLDER / "klybbi.ico", append_images=smaller, sizes=sizes)
    save_splash(FOLDER / "splash.gif")


if __name__ == "__main__":
    main()
