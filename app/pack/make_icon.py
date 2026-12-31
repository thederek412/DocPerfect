#!/usr/bin/env python3
"""Draw the DocPerfect app icon and write it out as a 1024px master PNG.

The icon is generated from code rather than stored as art, so it can be
reproduced or retuned without an image editor:

    python3 pack/make_icon.py            # writes assets/icon/icon_1024.png

It shows the printed page standing in front of the classic VGA blue screen.
"""

import os
import sys

from PIL import Image, ImageDraw, ImageFilter

SIZE = 1024
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "icon", "icon_1024.png")
OUT_ICO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "icon", "icon.ico")

# The screen behind, the paper in front, and the ink on the paper.
BLUE_TOP = (28, 28, 200)
BLUE_BOTTOM = (0, 0, 150)
PAPER = (255, 255, 251)
INK = (42, 42, 62)
ACCENT = (0, 0, 170)

# Rounded-square artwork, centred on the canvas with room for the shadow.
TILE = (100, 100, 924, 924)
TILE_RADIUS = 185
PAGE = (272, 208, 752, 832)
PAGE_RADIUS = 16


def rounded_tile():
    """The blue screen: a vertical gradient inside a rounded square."""
    mask = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(mask).rounded_rectangle(TILE, TILE_RADIUS, fill=255)

    top, bottom = BLUE_TOP, BLUE_BOTTOM
    column = Image.new("RGB", (1, SIZE))
    for y in range(SIZE):
        t = y / (SIZE - 1)
        column.putpixel((0, y), tuple(int(a + (b - a) * t) for a, b in zip(top, bottom)))
    gradient = column.resize((SIZE, SIZE))

    img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    img.paste(gradient, (0, 0), mask)

    # A hairline highlight along the edge, so the tile reads on a dark desktop.
    ImageDraw.Draw(img).rounded_rectangle(TILE, TILE_RADIUS, outline=(255, 255, 255, 46), width=5)
    return img


def page_shadow():
    """A soft drop shadow under the sheet."""
    shadow = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(shadow).rounded_rectangle(PAGE, PAGE_RADIUS, fill=150)
    shadow = shadow.filter(ImageFilter.GaussianBlur(22))
    layer = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    layer.paste((0, 0, 40, 255), (6, 16), shadow)
    return layer


def page():
    x0, y0, x1, y1 = PAGE
    img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle(PAGE, PAGE_RADIUS, fill=PAPER)

    # The heading, in the same blue as the screen behind it.
    d.rectangle((x0 + 40, y0 + 52, x0 + 40 + 236, y0 + 80), fill=ACCENT)

    # Six justified lines of text: every wrapped line flush to both margins.
    left, right = x0 + 40, x1 - 40
    y = y0 + 132
    for i in range(6):
        last = i == 5
        d.rectangle((left, y, right if not last else left + 250, y + 13), fill=INK)
        # The word gaps on a justified line, as thin paper-coloured cuts.
        if not last:
            for gap in range(1, 5):
                gx = left + int((right - left) * gap / 5)
                d.rectangle((gx, y, gx + 9, y + 13), fill=PAPER)
        y += 62

    # The block cursor waiting on the empty line below.
    d.rectangle((left, y + 6, left + 26, y + 40), fill=ACCENT)
    return img


def main():
    icon = rounded_tile()
    icon = Image.alpha_composite(icon, page_shadow())
    icon = Image.alpha_composite(icon, page())
    icon = icon.resize((SIZE, SIZE), Image.LANCZOS)

    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    icon.save(OUT)
    ico_sizes = [(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    icon.save(OUT_ICO, format="ICO", sizes=ico_sizes)

    # Self-checks: the corners stay clear and the paper is where it should be.
    alpha = icon.getchannel("A")
    box = alpha.getbbox()
    centre = icon.getpixel((SIZE // 2, PAGE[1] + 20))
    print(f"wrote {os.path.relpath(OUT, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))}")
    print(f"wrote {os.path.relpath(OUT_ICO, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))}")
    print(f"  opaque bounds {box}  (canvas {SIZE}x{SIZE})")
    print(f"  corner alpha {alpha.getpixel((8, 8))}, paper sample {centre[:3]}")
    # The rounded outline sits a pixel outside the tile box.
    want = (TILE[0], TILE[1], TILE[2] + 1, TILE[3] + 1)
    if box != want:
        print("  warning: artwork does not fill the rounded tile", file=sys.stderr)
    if centre[:3] != PAPER[:3]:
        print("  warning: paper colour missing at the top of the sheet", file=sys.stderr)


if __name__ == "__main__":
    main()
