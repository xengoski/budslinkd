#!/usr/bin/env python3
import glob
import os
import sys
from PIL import Image

ext_dir = sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser(
    "~/.local/share/gnome-shell/extensions/Bluetooth-Battery-Meter@maniacx.github.com"
)
icon_dir = os.path.join(ext_dir, "icons", "hicolor", "scalable", "actions")
files = sorted(glob.glob(os.path.join(icon_dir, "bbm-art-*.png")))

for path in files:
    im = Image.open(path).convert("RGBA")
    px = im.load()
    w, h = im.size
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if a == 0:
                continue
            m = max(r, g, b)
            if m <= 4:
                px[x, y] = (0, 0, 0, 0)
            else:
                new_a = min(a, m)
                scale = 255.0 / m
                px[x, y] = (
                    min(255, int(round(r * scale))),
                    min(255, int(round(g * scale))),
                    min(255, int(round(b * scale))),
                    new_a,
                )
    im.save(path, "PNG", optimize=True)

print(f"stripped {len(files)} icons")
