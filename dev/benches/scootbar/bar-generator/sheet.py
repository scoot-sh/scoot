#!/usr/bin/env python3
# The bar band (top 62 rows) of every lab-seed-*.png in a directory, stacked
# and labelled, as bars-contact-sheet.png. Usage: python3 sheet.py DIR
import glob, os, sys
from PIL import Image, ImageDraw

d = sys.argv[1]
rows = []
for f in sorted(glob.glob(os.path.join(d, "lab-seed-*.png"))):
    im = Image.open(f).convert("RGB")
    band = im.crop((0, 0, im.size[0], 62))
    label = Image.new("RGB", (im.size[0], 22), (30, 30, 30))
    ImageDraw.Draw(label).text((8, 5), os.path.basename(f)[:-4], fill=(230, 230, 230))
    rows += [label, band]
sheet = Image.new("RGB", (max(r.size[0] for r in rows), sum(r.size[1] for r in rows)))
y = 0
for r in rows:
    sheet.paste(r, (0, y))
    y += r.size[1]
sheet.save(os.path.join(d, "bars-contact-sheet.png"), optimize=True)
print(sheet.size)
