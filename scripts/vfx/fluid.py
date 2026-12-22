"""A small 3D fluid solver and volume renderer for the effect flipbooks.

Made for `make_flipbooks.py` (ADR 0130): smoke and fire in a box, on the GPU
with PyTorch (the CPU works too, slowly). Incompressible flow on one grid
(no staggering), MacCormack advection, an exact pressure solve by FFT, so the
box wraps round on every side: a sponge calms the sides that should be open,
and a side left without one tiles.

Tensors are [z, y, x] like the pictures they become: x to the right, y DOWN,
z away from the viewer. Lengths are cells, time is frames.
"""
from __future__ import annotations

import math

import torch
import torch.nn.functional as F


def device() -> torch.device:
    if torch.cuda.is_available():
        # The desktop and other work share the card: never take much of it.
        torch.cuda.set_per_process_memory_fraction(0.4)
        return torch.device("cuda")
    return torch.device("cpu")


def smoothstep(e0: float, e1: float, x: torch.Tensor) -> torch.Tensor:
    t = ((x - e0) / (e1 - e0)).clamp(0, 1)
    return t * t * (3 - 2 * t)


class Fluid:
    def __init__(self, nx: int, ny: int, nz: int, dev: torch.device, seed: int = 1,
                 wrap_x: bool = False):
        self.n = (nz, ny, nx)
        self.dev = dev
        self.wrap_x = wrap_x
        self.rng = torch.Generator(device="cpu").manual_seed(seed)
        self.v = [torch.zeros(self.n, device=dev) for _ in range(3)]  # x, y, z
        self.fields: dict[str, torch.Tensor] = {}
        z = torch.arange(nz, device=dev, dtype=torch.float32)
        y = torch.arange(ny, device=dev, dtype=torch.float32)
        x = torch.arange(nx, device=dev, dtype=torch.float32)
        self.z, self.y, self.x = z[:, None, None], y[None, :, None], x[None, None, :]
        kz = torch.fft.fftfreq(nz, device=dev)[:, None, None] * 2 * math.pi
        ky = torch.fft.fftfreq(ny, device=dev)[None, :, None] * 2 * math.pi
        kx = torch.fft.rfftfreq(nx, device=dev)[None, None, :] * 2 * math.pi
        self.k = (kx, ky, kz)
        self.k2 = kx**2 + ky**2 + kz**2
        self.k2[0, 0, 0] = 1.0

    # ---- noise -----------------------------------------------------------

    def noise(self, scale: float, octaves: int = 1, gain: float = 0.5) -> torch.Tensor:
        """Smooth noise about 0 (deviation 1) with features of `scale` cells."""
        total = torch.zeros(self.n, device=self.dev)
        amp = 1.0
        for _ in range(octaves):
            white = torch.randn(self.n, generator=self.rng).to(self.dev)
            spectrum = torch.fft.rfftn(white)
            k0 = 2 * math.pi / max(scale, 2.0)
            spectrum *= torch.exp(-0.5 * (torch.sqrt(self.k2) - k0) ** 2 / (0.45 * k0) ** 2)
            band = torch.fft.irfftn(spectrum, s=self.n)
            total += band / band.std() * amp
            amp *= gain
            scale /= 2
        return total / total.std()

    # ---- steps -----------------------------------------------------------

    def _sample(self, f: torch.Tensor, grid: torch.Tensor) -> torch.Tensor:
        if self.wrap_x:  # one more column, the first again, closes the ring
            f = torch.cat([f, f[..., :1]], dim=-1)
        return F.grid_sample(f[None, None], grid, mode="bilinear",
                             padding_mode="border", align_corners=True)[0, 0]

    def _trace(self, dt: float, drift=None) -> torch.Tensor:
        nz, ny, nx = self.n
        v = self.v if drift is None else [a + b for a, b in zip(self.v, drift)]
        px = self.x - v[0] * dt
        if self.wrap_x:
            px = px.remainder(float(nx))
        gx = px / (nx if self.wrap_x else nx - 1) * 2 - 1
        gy = (self.y - v[1] * dt) / (ny - 1) * 2 - 1
        gz = (self.z - v[2] * dt) / (nz - 1) * 2 - 1
        return torch.stack([gx, gy, gz], dim=-1)[None]

    def advect(self, dt: float, drift=None) -> None:
        """Carries everything along; `drift` is a push of the whole scene (the
        spreading of a blast) that the flow itself need not balance."""
        back = self._trace(dt, drift)
        ahead = self._trace(-dt, drift)

        def move(f: torch.Tensor) -> torch.Tensor:
            fwd = self._sample(f, back)
            again = self._sample(fwd, ahead)
            out = fwd + 0.5 * (f - again)
            # Keep the corrected value within what the cell could have seen.
            lo = -F.max_pool3d(-fwd[None, None], 3, 1, 1)[0, 0]
            hi = F.max_pool3d(fwd[None, None], 3, 1, 1)[0, 0]
            return torch.maximum(torch.minimum(out, hi), lo)

        for name in list(self.fields):
            self.fields[name] = move(self.fields[name])
        self.v = [move(c) for c in self.v]

    def project(self, divergence: torch.Tensor | None = None) -> None:
        """Make the flow free of divergence (or give it the one asked for)."""
        kx, ky, kz = self.k
        hat = [torch.fft.rfftn(c) for c in self.v]
        dot = hat[0] * kx + hat[1] * ky + hat[2] * kz
        if divergence is not None:
            dot = dot + 1j * torch.fft.rfftn(divergence)
        dot = dot / self.k2
        keep = torch.exp(-((torch.sqrt(self.k2) / (0.92 * math.pi)) ** 8))
        self.v = [torch.fft.irfftn((h - dot * k) * keep, s=self.n)
                  for h, k in zip(hat, (kx, ky, kz))]

    def confine(self, strength: float, dt: float, mask: torch.Tensor | None = None) -> None:
        """Vorticity confinement: give the small curls their spin back."""
        def d(f, axis):
            return (torch.roll(f, -1, axis) - torch.roll(f, 1, axis)) * 0.5
        u, v, w = self.v
        cx = d(w, 1) - d(v, 0)
        cy = d(u, 0) - d(w, 2)
        cz = d(v, 2) - d(u, 1)
        mag = torch.sqrt(cx**2 + cy**2 + cz**2)
        gx, gy, gz = d(mag, 2), d(mag, 1), d(mag, 0)
        inv = strength * dt / torch.sqrt(gx**2 + gy**2 + gz**2 + 1e-6)
        if mask is not None:
            inv = inv * mask
        self.v[0] += (gy * cz - gz * cy) * inv
        self.v[1] += (gz * cx - gx * cz) * inv
        self.v[2] += (gx * cy - gy * cx) * inv

    def stir(self, scale: float, strength: float, mask: torch.Tensor | None = None) -> None:
        for i in range(3):
            push = self.noise(scale) * strength
            self.v[i] += push if mask is None else push * mask

    def sponge(self, width: int = 10, sides: str = "xyz") -> torch.Tensor:
        """1 inside, falling to 0 at the open sides."""
        out = torch.ones(self.n, device=self.dev)
        for name, c, n in (("x", self.x, self.n[2]), ("y", self.y, self.n[1]), ("z", self.z, self.n[0])):
            if name in sides:
                out = out * smoothstep(0, width, c) * smoothstep(0, width, n - 1 - c)
        return out


class Strands:
    """Fine threads carried by the flow.

    Each is a mote that remembers where it has been: drawn, it is the last
    stretch of its path, thin at both ends, so the threads lie along the
    motion and bundle, part and tear as the fluid does. Motes born close
    together make a ribbon of threads; the space between bundles stays dark.
    """

    def __init__(self, sim: Fluid, at: torch.Tensor, born: torch.Tensor, life: torch.Tensor,
                 weight: torch.Tensor, keep: int = 400):
        self.sim, self.born, self.life, self.weight = sim, born, life, weight
        self.at = at
        self.keep = keep
        self.past = [at.clone()]
        self.times = [0.0]

    def _flow(self, at: torch.Tensor, drift=None) -> torch.Tensor:
        nz, ny, nx = self.sim.n
        x = at[:, 0].remainder(nx - 1.0) if self.sim.wrap_x else at[:, 0]
        grid = torch.stack([x / (nx - 1) * 2 - 1, at[:, 1] / (ny - 1) * 2 - 1,
                            at[:, 2] / (nz - 1) * 2 - 1], -1)[None, None, None]
        v = self.sim.v if drift is None else [a + b for a, b in zip(self.sim.v, drift)]
        return torch.stack([F.grid_sample(c[None, None], grid, align_corners=True,
                                          padding_mode="border")[0, 0, 0, 0] for c in v], -1)

    def step(self, dt: float, age: float, drift=None) -> None:
        """Moves the living motes from `age` to `age + dt`."""
        alive = ((age >= self.born) & (age < self.born + self.life))[:, None]
        half = self.at + self._flow(self.at, drift) * (dt * 0.5)
        self.at = torch.where(alive, self.at + self._flow(half, drift) * dt, self.at)
        self.past.append(self.at)
        self.times.append(age + dt)
        if len(self.past) > self.keep:
            self.past.pop(0)
            self.times.pop(0)

    def renew(self, which: torch.Tensor, at: torch.Tensor) -> None:
        """Motes whose time is over start again elsewhere."""
        if not bool(which.any()):
            return
        self.at = torch.where(which[:, None], at, self.at)
        self.past = [torch.where(which[:, None], at, p) for p in self.past]
        self.born = torch.where(which, self.born + self.life, self.born)

    def draw(self, age: float, tail: float, shape: tuple[int, int], scale: float,
             samples: int = 260) -> tuple[torch.Tensor, torch.Tensor]:
        """The threads as light on a [height, width] picture, `scale` pixels a
        cell: (how much, how hot on average)."""
        h, w = shape
        out = torch.zeros(2, h * w, device=self.at.device)
        times = torch.tensor(self.times, device=self.at.device, dtype=torch.float32)
        spent = (age - self.born) / self.life
        live = torch.nonzero((spent > 0) & (spent < 1) & (self.weight > 0))[:, 0]
        u = (torch.arange(samples, device=self.at.device) + 0.5) / samples
        taper = torch.sin(math.pi * u.sqrt()) ** 1.3  # fuller near the head
        for part in live.split(max(1, 900_000 // samples)):
            past = torch.stack([p[part] for p in self.past])
            reach = torch.minimum(torch.full_like(self.born[part], tail), age - self.born[part])
            when = age - u[:, None] * reach[None]
            hi = torch.searchsorted(times, when.contiguous()).clamp(1, len(self.times) - 1)
            lo = hi - 1
            f = ((when - times[lo]) / (times[hi] - times[lo])).clamp(0, 1)[..., None]
            pick = lambda i: torch.gather(past, 0, i[..., None].expand(-1, -1, 3))
            at = (pick(lo) * (1 - f) + pick(hi) * f)[..., :2] * scale
            run = torch.zeros_like(at[..., 0])
            run[1:] = (at[1:] - at[:-1]).norm(dim=-1)
            run[0] = run[1]
            s = spent[part]
            glow = smoothstep(0, 0.06, s) * (1 - smoothstep(0.45, 1.0, s))
            light = (run + 0.02) * taper[:, None] * (glow * self.weight[part])[None]
            # Oldest part of a thread coolest, and all of it cools with age.
            warmth = ((1 - 0.75 * s ** 0.8)[None] * (1 - 0.45 * u[:, None])).expand_as(light)
            x, y = at[..., 0].flatten() - 0.5, at[..., 1].flatten() - 0.5
            light, warmth = light.flatten(), warmth.flatten()
            x0, y0 = x.floor(), y.floor()
            for ox in (0, 1):
                for oy in (0, 1):
                    xi, yi = (x0 + ox).long(), (y0 + oy).long()
                    share = (1 - (x - xi).abs()) * (1 - (y - yi).abs()) * light
                    if self.sim.wrap_x:
                        xi = xi.remainder(w)
                    ok = (xi >= 0) & (xi < w) & (yi >= 0) & (yi < h)
                    spot = yi[ok] * w + xi[ok]
                    out[0].index_add_(0, spot, share[ok])
                    out[1].index_add_(0, spot, (share * warmth)[ok])
        much = out[0].view(h, w)
        return much, (out[1].view(h, w) / much.clamp_min(1e-6)).clamp(0, 1)


# ---- pictures ------------------------------------------------------------


def composite(alpha: torch.Tensor, value: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor]:
    """Looks through the box front to back: (coverage, the coverage-weighted
    `value` seen). `alpha` is each cell's opacity, 0 to 1."""
    through = torch.cumprod(1 - alpha, dim=0)
    before = torch.cat([torch.ones_like(through[:1]), through[:-1]])
    weight = before * alpha
    coverage = weight.sum(0)
    return coverage, (weight * value).sum(0) / coverage.clamp_min(1e-4)


def light(density: torch.Tensor, towards: tuple[float, float, float], absorb: float,
          reduce: int = 2, steps: int = 40, stride: float = 1.5) -> torch.Tensor:
    """How much of a distant light reaches each cell, 0 to 1. `towards` is the
    way to the light (x, y, z)."""
    low = F.avg_pool3d(density[None, None], reduce)
    _, _, nz, ny, nx = low.shape
    length = math.sqrt(sum(c * c for c in towards))
    d = [c / length * stride for c in towards]
    z, y, x = torch.meshgrid(
        *(torch.arange(n, device=density.device, dtype=torch.float32) for n in (nz, ny, nx)),
        indexing="ij")
    depth = torch.zeros((nz, ny, nx), device=density.device)
    for i in range(1, steps + 1):
        grid = torch.stack([(x + d[0] * i) / (nx - 1) * 2 - 1,
                            (y + d[1] * i) / (ny - 1) * 2 - 1,
                            (z + d[2] * i) / (nz - 1) * 2 - 1], -1)[None]
        depth += F.grid_sample(low, grid, align_corners=True, padding_mode="zeros")[0, 0]
    seen = torch.exp(-depth * stride * reduce * absorb)
    return F.interpolate(seen[None, None], size=density.shape, mode="trilinear",
                         align_corners=False)[0, 0]


def picture(image: torch.Tensor, size: int) -> torch.Tensor:
    """Scales a [y, x] picture to `size` square."""
    if image.shape[-1] == size:
        return image
    bigger = size > image.shape[-1]
    return F.interpolate(image[None, None], size=(size, size),
                         mode="bicubic" if bigger else "area",
                         **({"align_corners": False} if bigger else {}))[0, 0]
