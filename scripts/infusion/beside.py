"""The target picture beside shots of the lab, all as tall, to compare by eye.

    uv run --no-project --with pillow python -I scripts/infusion/beside.py \
        OUT.jpg TARGET.png SHOT.png [SHOT.png ...] [--tall 1400] [--crop x0,y0,x1,y1]

--crop (shares of the shot, 0 to 1) cuts the shots, not the target. Below, each
in grey at 150 px: what is left of it at the game's distance.
"""
import argparse
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
p.add_argument("out", type=Path)
p.add_argument("target", type=Path)
p.add_argument("shots", type=Path, nargs="+")
p.add_argument("--tall", type=int, default=1400)
p.add_argument("--crop", default="0,0,1,1")
a = p.parse_args()
x0, y0, x1, y1 = map(float, a.crop.split(","))
font = ImageFont.load_default(24)
pages = []
for k, path in enumerate([a.target, *a.shots]):
    im = Image.open(path).convert("RGB")
    if k:
        im = im.crop((int(x0 * im.width), int(y0 * im.height), int(x1 * im.width), int(y1 * im.height)))
    pages.append((path.stem, im.resize((im.width * a.tall // im.height, a.tall), Image.LANCZOS)))
out = Image.new("RGB", (sum(im.width + 10 for _, im in pages) - 10, a.tall + 200), (16, 16, 18))
x = 0
for name, im in pages:
    out.paste(im, (x, 36))
    ImageDraw.Draw(out).text((x + 8, 4), name, fill="white", font=font)
    small = im.resize((im.width * 150 // im.height, 150), Image.LANCZOS).convert("L")
    out.paste(small, (x + (im.width - small.width) // 2, a.tall + 44))
    x += im.width + 10
a.out.parent.mkdir(parents=True, exist_ok=True)
out.save(a.out, quality=92)
print(a.out, out.size)
