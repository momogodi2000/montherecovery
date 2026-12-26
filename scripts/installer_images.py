# SPDX-License-Identifier: GPL-3.0-or-later
"""Builds the installer wizard images from the brand kit. usage: installer_images.py <output folder>"""
import os, sys
from PIL import Image

kit = os.path.join(os.path.dirname(__file__), "..", "logo", "Monthe-Recovery-Kit")
out = sys.argv[1]
os.makedirs(out, exist_ok=True)


def place(size, background, logo, share, name):
    canvas = Image.new("RGB", size, background)
    mark = Image.open(os.path.join(kit, logo)).convert("RGBA")
    width = round(size[0] * share)
    mark = mark.resize((width, round(width * mark.height / mark.width)), Image.LANCZOS)
    canvas.paste(mark, ((size[0] - width) // 2, (size[1] - mark.height) // 2), mark)
    canvas.save(os.path.join(out, name))


for scale, suffix in ((1, ""), (3, "@3x")):
    place((164 * scale, 314 * scale), "#052651", "Symbole-Blanc.png", 0.62, f"wizard{suffix}.bmp")
    place((55 * scale, 55 * scale), "#FFFFFF", "Symbole-Couleur.png", 0.9, f"small{suffix}.bmp")
