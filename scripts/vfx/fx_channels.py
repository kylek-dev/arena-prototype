"""Turns simulated pictures into the game's effect channels (ADR 0130):
red heat, green erosion map, blue lit shading, alpha coverage. NumPy only, for
both the flipbooks and the single sprites.
"""
from __future__ import annotations

import numpy as np


def smoothstep(e0: float, e1: float, x: np.ndarray) -> np.ndarray:
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)


def blur(x: np.ndarray, sigma: float, wrap: str = "") -> np.ndarray:
    """A Gaussian blur of the last two axes; `wrap` names those that tile."""
    for axis, name in ((-1, "x"), (-2, "y")):
        n = x.shape[axis]
        pad = 0 if name in wrap else min(n, int(4 * sigma) + 1)
        f = np.fft.rfftfreq(n + pad)
        shape = [1] * x.ndim
        shape[axis] = -1
        fall = np.exp(-2 * (np.pi * sigma * f) ** 2).reshape(shape)
        y = np.fft.irfft(np.fft.rfft(x, n + pad, axis=axis) * fall, n + pad, axis=axis)
        x = np.take(y, range(n), axis=axis)
    return np.maximum(x, 0).astype(np.float32)


def ranked(x: np.ndarray, mask: np.ndarray) -> np.ndarray:
    """`x` spread evenly over 0 to 1 by rank among the `mask` pixels, so a
    threshold of t takes the share t of them away."""
    if not mask.any():
        return np.zeros_like(x)
    order = np.sort(x[mask][:: max(1, int(mask.sum()) // 200_000)])
    return np.interp(x, order, np.linspace(0, 1, len(order))).astype(np.float32)


def window(size: int, clear: int, soft: float) -> np.ndarray:
    """1 inside, 0 within `clear` pixels of the edge."""
    edge = np.minimum(np.arange(size), np.arange(size)[::-1]).astype(np.float32)
    t = smoothstep(clear, clear + soft, edge)
    return t[:, None] * t[None, :]


def fire(raw: np.ndarray, strength: float, gas: float = 1.0, wrap: str = "",
         edge: np.ndarray | None = None, flash: np.ndarray | None = None) -> np.ndarray:
    """Channels of burning or magical stuff from [..., y, x, 4] pictures: gas
    coverage and heat, thread light and warmth.

    Coverage is the solid, torn outline of the body, so it can hide what is
    behind it; heat is the threads inside, white only where they crowd."""
    cover, value, much, warm = (raw[..., i].astype(np.float32) for i in range(4))
    size = much.shape[-1]
    much = much * strength
    close, wide = blur(much, size / 256, wrap), blur(much, size / 42, wrap)
    # A thread against the light about it: the gaps between stay dark.
    stand = np.clip(1.7 * much / (much + 0.75 * wide + 0.05), 0, 1)
    crowd = 1 - np.exp(-(0.55 * much + 0.45 * close + 0.5 * wide))
    threads = smoothstep(0.02, 0.42, 1 - np.exp(-(0.6 * close + 0.4 * much)))
    body = smoothstep(0.12, 0.75, cover) * np.clip((value - 0.2) / 0.5, 0, 1) * gas
    body = body * (0.45 + 0.55 * (1 - np.exp(-2.5 * wide)))  # gas with no threads in it is thin
    alpha = 1 - (1 - threads * (0.62 + 0.38 * stand)) * (1 - 0.85 * body)
    heat = crowd ** 1.15 * (0.22 + 0.78 * stand) * (0.45 + 0.7 * warm)
    heat = np.maximum(heat, 0.42 * body * value**1.5)
    if flash is not None:  # [frames]: how much of the gas burns white
        burn = flash[:, None, None] * smoothstep(0.25, 0.95, cover) * np.clip(value, 0, 1)
        heat = np.maximum(heat, burn)
        alpha = np.maximum(alpha, smoothstep(0, 0.5, burn) * smoothstep(0.05, 0.6, cover))
    if edge is not None:
        alpha = alpha * edge
    alpha = np.clip((alpha - 0.015) / 0.985, 0, 1)
    heat = np.clip(heat * 1.1, 0, 1)
    mask = alpha > 0.03
    erode = ranked(0.5 * stand + 0.5 * crowd + 0.35 * alpha, mask)
    return np.stack([heat, erode, np.ones_like(heat), alpha], -1)


def smoke(cover: np.ndarray, value: np.ndarray, edge: np.ndarray,
          glints: np.ndarray | None = None) -> np.ndarray:
    """Channels of smoke from its coverage and the light on it."""
    size = cover.shape[-1]
    alpha = np.clip((cover - 0.01) / 0.99, 0, 1) * edge
    thick = cover > 0.15
    lo, hi = np.percentile(value[thick], [3, 98.5])
    lit = np.clip((value - lo) / (hi - lo), 0, 1)
    detail = cover - blur(cover, size / 40) + 0.7 * (lit - blur(lit, size / 40))
    mask = alpha > 0.02
    erode = ranked(np.clip(detail, -0.4, 0.4) * 1.1 + alpha * 0.6, mask)
    heat = np.zeros_like(alpha) if glints is None else glints * edge
    alpha = np.maximum(alpha, heat)
    return np.stack([heat, np.maximum(erode, heat), np.maximum(lit, heat), alpha], -1)
