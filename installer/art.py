"""Draws the installer's pictures from the brand mark and the design tokens.

The panel of the first and last pages is a channel strip of a mixing desk, the same idea as the
app: the lights are the sound of a game, the fader is the player's volume, and the yellow lights
above it are what Stapes takes. The small picture on the other pages is the app icon.

Every picture is drawn at the size of each screen scale (100% to 250%), never shrunk from a larger
one, so its lines stay sharp. Inno Setup picks the closest.

Usage: python installer/art.py   (needs Pillow; writes installer/images)
"""

import json
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "installer" / "images"
TOKENS = json.loads((ROOT / "packages/design-tokens/src/tokens.json").read_text(encoding="utf-8"))
NIGHT = {token["name"]: token["value"]["dark"] for token in TOKENS["color"]["tokens"]}

# What Inno Setup asks for at each scale (WizardImageFile and WizardSmallImageFile).
PANELS = [(202, 386), (269, 515), (336, 643), (403, 772), (430, 824), (498, 953), (534, 1022)]
ICONS = [58, 77, 97, 116, 124, 143, 159]
# Drawn this many times larger and reduced once, for smooth curves.
FINER = 8

# The panel, in pixels at 100%.
LIGHT = {"width": 30, "height": 5, "gap": 3}
COLUMNS = [32, 66]
TOP, LIGHTS = 108, 31
YOUR_VOLUME = 14
LOUD = [25, 23]
FADER = {"x": 146, "width": 48, "height": 27, "lip": 3, "groove": 4}


def mark(draw, left, top, size, stirrup, plate):
    """The Stapes mark (`design/brand/svg`): a dot, a stirrup and the plate."""
    unit = size / 64

    def box(x0, y0, x1, y1):
        return [left + x0 * unit, top + y0 * unit, left + x1 * unit, top + y1 * unit]

    draw.ellipse(box(6.3, 28.8, 12.7, 35.2), fill=stirrup)
    # The stirrup is the band between two half circles that go on as straight arms.
    draw.arc(box(16, 13, 54, 51), 90, 270, fill=stirrup, width=round(11 * unit))
    draw.rectangle(box(34.9, 13, 47, 24), fill=stirrup)
    draw.rectangle(box(34.9, 40, 47, 51), fill=stirrup)
    draw.rounded_rectangle(box(50, 8, 58, 56), radius=4 * unit, fill=plate)


def panel(width, height):
    image = Image.new("RGB", (width * FINER, height * FINER), NIGHT["ground"])
    draw = ImageDraw.Draw(image)
    unit = width * FINER / PANELS[0][0]

    def box(x, y, w, h):
        return [x * unit, y * unit, (x + w) * unit, (y + h) * unit]

    mark(draw, 26 * unit, 34 * unit, 52 * unit, NIGHT["ink"], NIGHT["muff"])

    pitch = LIGHT["height"] + LIGHT["gap"]
    bottom = TOP + LIGHTS * pitch
    for x, loud in zip(COLUMNS, LOUD, strict=True):
        for index in range(LIGHTS):
            color = "ink" if index < YOUR_VOLUME else "muff" if index < loud else "meter-off"
            y = bottom - (index + 1) * pitch
            draw.rounded_rectangle(box(x, y, LIGHT["width"], LIGHT["height"]), radius=unit, fill=NIGHT[color])

    groove = FADER["groove"]
    draw.rounded_rectangle(
        box(FADER["x"] - groove / 2, TOP, groove, LIGHTS * pitch - LIGHT["gap"]), radius=groove / 2 * unit, fill="#0a0c0e"
    )
    # The cap sits where the yellow begins.
    level = bottom - YOUR_VOLUME * pitch - LIGHT["gap"] / 2
    x, y = FADER["x"] - FADER["width"] / 2, level - FADER["height"] / 2
    radius = 4 * unit
    draw.rounded_rectangle(box(x, y + FADER["lip"], FADER["width"], FADER["height"]), radius=radius, fill="#aaa598")
    draw.rounded_rectangle(box(x, y, FADER["width"], FADER["height"]), radius=radius, fill=NIGHT["ink"])
    draw.rounded_rectangle(box(x + 9, level - 1.5, FADER["width"] - 18, 3), radius=1.5 * unit, fill=NIGHT["muff"])
    return image.resize((width, height), Image.Resampling.LANCZOS)


def icon(size):
    large = size * FINER
    image = Image.new("RGBA", (large, large))
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle([0, 0, large - 1, large - 1], radius=large * 14 / 64, fill=NIGHT["muff"])
    ink = "#15171a"
    mark(draw, large * 0.19, large * 0.19, large * 0.62, ink, ink)
    return image.resize((size, size), Image.Resampling.LANCZOS)


def main():
    OUTPUT.mkdir(exist_ok=True)
    for width, height in PANELS:
        panel(width, height).save(OUTPUT / f"painel-{width}x{height}.png", optimize=True)
    for size in ICONS:
        icon(size).save(OUTPUT / f"icone-{size}.png", optimize=True)


if __name__ == "__main__":
    main()
