"""film.sh's pictures as one film, two scenes side by side, and a strip."""
import json
import subprocess
import sys
from pathlib import Path

import imageio_ffmpeg
from PIL import Image, ImageDraw, ImageFont

work, out = Path(sys.argv[1]), Path(sys.argv[2])
job = json.loads((work / "job.json").read_text())
scenes, frames = job["scenes"], job["frames"]
W, H, TOP = 640, 776, 56
font = ImageFont.load_default(26)


def picture(path):
    """The stage alone: the live capture has the lab's panel at its left."""
    page = Image.open(path)
    w, h = page.size
    return page.crop((round(w * 300 / 1100), round(h * 0.03), w, h))


joined = work / "joined"
joined.mkdir()
n = 0
for first in range(0, len(scenes), 2):
    pair = list(enumerate(scenes))[first : first + 2]
    for k in range(frames):
        page = Image.new("RGB", (2 * W + 16, H + TOP), (16, 16, 18))
        for x, (s, scene) in zip((0, W + 16), pair):
            page.paste(picture(work / f"s{s}/f{k:04d}.jpg").resize((W, H), Image.LANCZOS), (x, TOP))
            ImageDraw.Draw(page).text((x + 12, 12), scene["label"], fill="white", font=font)
        page.save(joined / f"{n:05d}.png")
        n += 1
subprocess.run(
    [imageio_ffmpeg.get_ffmpeg_exe(), "-v", "error", "-y", "-framerate", "30", "-i", str(joined / "%05d.png"),
     "-c:v", "libx264", "-crf", "17", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(out)],
    check=True,
)
strip = Image.new("RGB", (8 * 256, len(scenes) * 310))
for s in range(len(scenes)):
    for k in range(8):
        at = k * (frames - 1) // 7
        strip.paste(picture(work / f"s{s}/f{at:04d}.jpg").resize((256, 310), Image.LANCZOS), (k * 256, s * 310))
strip.save(out.with_name(out.stem + "-strip.jpg"), quality=92)
print(out, out.stat().st_size, "bytes;", out.with_name(out.stem + "-strip.jpg"))
