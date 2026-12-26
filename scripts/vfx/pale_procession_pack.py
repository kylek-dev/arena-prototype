"""Make Pale Procession's paintings (ADR 0200): old bone, dead fire, walkers.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/pale_procession_pack.py BONE.png TARGET.png

BONE.png is a flat slab of weathered bone on pale gray; TARGET.png is the
infusion's own target picture, from which the hooded shapes of mist are.

pale-procession-color.png   the bone, sRGB, darker and grayer than painted
pale-procession-data.png    linear: R height, G the dead light deep in its
                            cracks, B how near such a crack is
pale-procession-fringe.png  noise that goes round both ways, for the fire's
                            shader: R large, G small (sRGB, as all fringes)
pale-procession-air.png     R four walkers side by side, their heads on top;
                            G noise that goes round both ways
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, label

sys.path.insert(0, str(Path(__file__).resolve().parent))
from scrivened_steel_pack import OUT, SIZE, join, noise  # noqa: E402

WRAP = ("wrap", "nearest")
# The two walkers in TARGET.png that nothing stands before: left, top, right,
# bottom, and whether turned about.
WALKERS = [(140, 322, 252, 838, 0), (640, 296, 756, 830, 0), (640, 296, 756, 830, 1), (140, 322, 252, 838, 1)]


def save(page, part):
    Image.fromarray((page.clip(0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / f"pale-procession-{part}.png", optimize=True)


def bone(path):
    """The slab going round: as it is, turned left for right, upside down.
    Three lengths of it are the strip's true scale on the blade."""
    c = np.asarray(Image.open(path).convert("RGB"), np.float32) / 255
    h, w = c.shape[:2]
    c = c[int(0.05 * h) :, int(0.112 * w) : int(0.88 * w)]
    whole = join(join(join(c, c[:, ::-1]), c[::-1, ::-1]), c)
    half = c.shape[0] // 2
    page = Image.fromarray((whole[half : whole.shape[0] - (c.shape[0] - half)].clip(0, 1) * 255 + 0.5).astype(np.uint8))
    return np.asarray(page.resize(SIZE, Image.LANCZOS), np.float32) / 255


def around(shape, sizes, seed):
    """Noise that goes round both ways, even from 0 to 1."""
    raw = np.random.default_rng(seed)
    page = sum(a * (n := gaussian_filter(raw.standard_normal(shape), s, mode="wrap")) / n.std() for s, a in sizes)
    rank = np.argsort(np.argsort(page.ravel())).reshape(shape)
    return (rank / rank.size).astype(np.float32)


def main():
    c = bone(sys.argv[1])
    light = c.mean(2)
    # The dead light: in the long fractures, a little in the pores.
    broad = gaussian_filter(light, 16, mode=WRAP)
    dark = np.clip((broad - light - 0.1) / 0.16, 0, 1) * np.clip((0.42 - light) / 0.16, 0, 1)
    parts, n = label(dark > 0.4)
    size = np.bincount(parts.ravel())
    long = gaussian_filter(((size > 330)[parts] & (parts > 0)).astype(np.float32), 1.2)
    some = np.clip(0.5 + 0.8 * noise(light.shape, (90, 60), 9), 0, 1)
    deep = gaussian_filter(dark * np.maximum(long, 0.28 * some), (1.2, 0.8), mode=WRAP)
    near = sum(gaussian_filter(deep, s, mode=WRAP) * a for s, a in [(5, 1.2), (14, 1.6), (34, 1.8)])
    fine = light - gaussian_filter(light, 9, mode=WRAP)
    height = 0.55 + 1.0 * np.clip(fine, -0.35, 0.3) - 0.2 * deep
    # Stained: dirt lies in what is low and in broad blots.
    blot = np.clip(0.55 + 0.3 * noise(light.shape, (32, 62), 3) + 0.14 * noise(light.shape, (6, 12), 4), 0, 1)
    color = c ** 1.8 * (0.62 + 0.4 * blot[..., None]) * np.array([0.88, 0.91, 0.86])
    save(color, "color")
    save(np.dstack([height, deep, near]), "data")
    save(np.dstack([around((256, 2048), [(22, 1), (10, 0.35)], 5), around((256, 2048), [(10, 1), (5, 0.4)], 6), np.zeros((256, 2048))]), "fringe")

    art = np.asarray(Image.open(sys.argv[2]).convert("RGB"), np.float32) / 255
    page = np.zeros((1024, 1024, 3), np.float32)
    y, x = np.mgrid[0:1024, 0:256].astype(np.float32)
    for k, (a, b, c_, d, turned) in enumerate(WALKERS):
        cut = art[b:d, a:c_, 1]
        cut = cut[:, ::-1] if turned else cut
        cut = cut - np.percentile(cut, 12, axis=1, keepdims=True).clip(0, 0.25)
        cut = np.asarray(Image.fromarray(np.clip(cut * 255 * 1.4, 0, 255).astype(np.uint8)).resize((224, 940), Image.BICUBIC), np.float32) / 255
        body = np.zeros((1024, 256), np.float32)
        body[40:980, 16:240] = cut
        # Faint: only the outline of a hood and a cloak is left of it, and what
        # was in the hood fills with mist.
        soft = gaussian_filter(body, 5)
        wide = gaussian_filter(body, (18, 15))
        body = np.maximum(soft * 0.72, wide * 1.05) + 0.15 * (body - soft)
        body *= 0.88 + 0.2 * around((1024, 256), [(26, 1), (9, 0.5)], 20 + k)
        body *= np.clip((np.minimum(x, 255 - x)) / 30, 0, 1) * np.clip(y / 30, 0, 1) * np.clip((1010 - y) / 160, 0, 1)
        page[:, k * 256 : (k + 1) * 256, 0] = body / max(np.percentile(body, 99.5), 0.05)
    page[..., 1] = around((1024, 1024), [(34, 1), (13, 0.6), (5, 0.25)], 30)
    save(page, "air")
    print("light", float(deep.mean()), "near", float(near.mean()))


main()
