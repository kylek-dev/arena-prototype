"""Make the black smoke that falls into Starless Maw's hole (ADR 0200) and put
it beside the crumbs starless_maw_paint.py drew.

    uv run --no-project --with pillow --with numpy --with scipy python -I \
        scripts/vfx/starless_maw_infall.py [PREVIEW.png]

Dye is stirred by a real two-dimensional flow until it is torn into sheets and
threads, then sheared and piled up in layers that shade each other. The picture
is laid in turns round the hole (across) and in the logarithm of the way to it
(down), 2 pi each, so it goes round both ways, and falling in is only sliding.

starless-maw-air.png  2048 x 1024. Left: as starless_maw_paint.py made it.
Right, inside a margin of 16 pixels that repeats the other side: R how much of
the light of the hole's ring reaches the smoke, G fine torn threads, B the
light of the sky on it, alpha how thick it is.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, map_coordinates

OUT = Path(__file__).resolve().parents[2] / "assets/textures/infusions/starless-maw-air.png"
N, INNER, MARGIN = 768, 992, 16
K = np.fft.fftfreq(N, 1 / N)
KX, KY = np.meshgrid(K[: N // 2 + 1], K)
KX = np.abs(KX)
K2 = KX**2 + KY**2
K2[0, 0] = 1


def band(rng, low, high):
    """Noise of between `low` and `high` waves across, deviation 1."""
    f = np.fft.rfft2(rng.normal(size=(N, N)))
    k = np.sqrt(K2)
    f *= np.exp(-((k / high) ** 4)) * (1 - np.exp(-((k / low) ** 4))) / k
    n = np.fft.irfft2(f, s=(N, N))
    return (n - n.mean()) / n.std()


def stirred(seed, steps=64):
    """Three dyes after a decaying turbulence has torn them."""
    rng = np.random.default_rng(seed)
    swirl = band(rng, 2, 7) + 0.5 * band(rng, 8, 22)
    dyes = [band(rng, 1, 4), band(rng, 2, 7), band(rng, 4, 14)]
    y, x = np.mgrid[0:N, 0:N].astype(np.float64)
    pull = lambda f, vx, vy, order: map_coordinates(f, [y - vy, x - vx], order=order, mode="grid-wrap")
    for _ in range(steps):
        psi = np.fft.rfft2(swirl) / K2
        vx, vy = np.fft.irfft2(1j * KY * psi, s=(N, N)), np.fft.irfft2(-1j * KX * psi, s=(N, N))
        fast = 2.6 / np.sqrt((vx**2 + vy**2).mean())
        vx, vy = vx * fast, vy * fast
        swirl = pull(swirl, vx, vy, 3)
        dyes = [pull(d, vx, vy, 3) for d in dyes]
    return [(d - d.mean()) / d.std() for d in dyes]


def sheared(f, turns, roll):
    """Leaned over: `turns` round for one way down; it still goes round."""
    y, x = np.mgrid[0:N, 0:N]
    return map_coordinates(f, [y + roll[0], x + turns * y + roll[1]], order=1, mode="grid-wrap")


def step(a, b, x):
    x = np.clip((x - a) / (b - a), 0, 1)
    return x * x * (3 - 2 * x)


def shade(thick, down, across, reach):
    """What light is left after the matter within `reach` on one side."""
    way = sum(np.roll(thick, (int(down * k), int(across * k)), (0, 1)) * np.exp(-k / reach) for k in range(2, 3 * reach, 3))
    return np.exp(-way * 0.16)


def main():
    rng = np.random.default_rng(3)
    dyes = stirred(1) + stirred(2)
    # Back to front: great dark masses first, torn threads last.
    glow, sky, clear = np.zeros((N, N)), np.zeros((N, N)), np.ones((N, N))
    plan = [(0, 1, 1, 0.4, 9), (3, 4, 1, 0.55, 6), (1, 0, 1, 0.75, 4.5), (3, 1, 1, 0.9, 3), (4, 2, 2, 1.3, 1.6)]
    for main_, fine, lean, over, blur in plan:
        roll = rng.integers(0, N, 2)
        body = sheared(dyes[main_], lean, roll)
        rags = sheared(dyes[fine], lean, rng.integers(0, N, 2))
        thick = step(over - 0.5, over + 2.0, body + (0.3 if blur > 4 else 0.5) * rags + 0.10 * band(rng, 10, 40))
        soft = gaussian_filter(thick, blur, mode="wrap")
        cover = 1 - np.exp(-2.4 * soft)
        # The ring's light comes from the hole: from above in this picture.
        near = shade(soft, 1, 0, 34) * (0.35 + 0.65 * step(0.9, 0.1, soft))
        top = shade(soft, 0.75, 0.65, 36) * (0.55 + 0.45 * step(1.0, 0.2, soft))
        glow = glow * (1 - cover) + near * cover
        sky = sky * (1 - cover) + top * cover
        clear *= 1 - cover
    cover = 1 - clear
    glow, sky = glow / np.maximum(cover, 0.02), sky / np.maximum(cover, 0.02)
    # Threads: where the finest dye folds upon itself.
    fold = np.abs(sheared(dyes[5], 2, (0, 0))) + 0.4 * np.abs(sheared(dyes[2], 2, (90, 300)))
    thread = np.exp(-((fold / 0.16) ** 1.3)) * step(-0.4, 1.2, sheared(dyes[1], 2, (40, 500)))
    print("cover", cover.mean(), "glow", glow.mean(), "sky", sky.mean(), "threads", thread.mean())
    right = np.dstack([glow, thread, sky, cover]).clip(0, 1)
    y, x = np.mgrid[0:1024, 0:1024]
    at = [(y - MARGIN) * N / INNER, (x - MARGIN) * N / INNER]
    right = np.dstack([map_coordinates(right[..., k], at, order=1, mode="grid-wrap") for k in range(4)])
    color = right[..., :3]
    right[..., :3] = np.where(color <= 0.0031308, color * 12.92, 1.055 * color ** (1 / 2.4) - 0.055)
    left = np.asarray(Image.open(OUT).convert("RGBA"))[:, :1024]
    right = (right * 255 + 0.5).astype(np.uint8)
    Image.fromarray(np.hstack([left, right])).save(OUT, optimize=True)
    if len(sys.argv) > 1:
        Image.fromarray(np.vstack([np.hstack([right[..., 0], right[..., 1]]), np.hstack([right[..., 2], right[..., 3]])])).save(sys.argv[1])


main()
