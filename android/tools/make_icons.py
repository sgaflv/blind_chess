"""Draws the launcher icon and the Android TV banner into res/.

Run from android/:  python3 tools/make_icons.py
Needs Pillow. Uses the game's own font (DejaVu Sans), which has chess glyphs.
"""
from PIL import Image, ImageDraw, ImageFont

FONT = "../assets/DejaVuSans.ttf"
BG = (41, 44, 49)
LIGHT = (240, 217, 181)
DARK = (181, 136, 99)
SHADOW = (77, 77, 87)


def board(draw, x, y, cell, n):
    for r in range(n):
        for f in range(n):
            color = LIGHT if (r + f) % 2 == 0 else DARK
            draw.rectangle([x + f * cell, y + r * cell, x + (f + 1) * cell - 1, y + (r + 1) * cell - 1], fill=color)


def knight(draw, cx, cy, size, fill):
    font = ImageFont.truetype(FONT, size)
    draw.text((cx, cy), "♞", font=font, fill=fill, anchor="mm")


# Launcher icon, 144x144 (xxhdpi): a 4x4 board, a white knight and a shadow.
icon = Image.new("RGB", (144, 144), BG)
d = ImageDraw.Draw(icon)
board(d, 8, 8, 32, 4)
knight(d, 56, 76, 84, SHADOW)
knight(d, 72, 72, 96, (250, 250, 250))
icon.save("res/mipmap-xxhdpi/ic_launcher.png")

# TV banner, 320x180 (xhdpi): the icon's board on the left, the name on the right.
banner = Image.new("RGB", (320, 180), BG)
d = ImageDraw.Draw(banner)
board(d, 20, 30, 30, 4)
knight(d, 80, 92, 100, (250, 250, 250))
title = ImageFont.truetype(FONT, 30)
d.text((150, 70), "Blind", font=title, fill=(235, 235, 235))
d.text((150, 105), "Chess", font=title, fill=(235, 235, 235))
banner.save("res/drawable-xhdpi/banner.png")
print("icons written")
