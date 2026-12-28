"""How tall each hub collision block stands, measured from its model.

A model's collision plan (`assets/hub/models/models.json`) gives its blocks
as ground rectangles `[min x, min z, max x, max z]` in the model's own space,
without heights. The rules let a body stand on a block it can jump onto
(ADR 0141), so each block needs its top: the highest point of the model's
geometry over the rectangle that reaches down into the space a body moves
through. Geometry entirely above head height (a ceiling, a roof, a lintel
over a counter) is not part of the obstacle, as `build_town_plan.py` already
treats solids. A block over no such geometry (the plan's margin beside a
prop) is given the model's full height, so a top is never guessed low.

Reads binary glTF with the standard library only: uncompressed float
positions, node transforms through the hierarchy, triangle lists.
"""

from __future__ import annotations

import json
import math
import struct
from pathlib import Path

# Geometry starting at or above this height is above heads, not an obstacle:
# `build_town_plan.HEADROOM` (the designs' HEADROOM).
HEADROOM = 2.4

Matrix = list[float]  # column-major 4x4, as glTF


def _identity() -> Matrix:
    return [1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0]


def _multiply(a: Matrix, b: Matrix) -> Matrix:
    out = [0.0] * 16
    for col in range(4):
        for row in range(4):
            out[col * 4 + row] = sum(a[k * 4 + row] * b[col * 4 + k] for k in range(4))
    return out


def _local(node: dict) -> Matrix:
    if "matrix" in node:
        return [float(v) for v in node["matrix"]]
    tx, ty, tz = node.get("translation", [0.0, 0.0, 0.0])
    qx, qy, qz, qw = node.get("rotation", [0.0, 0.0, 0.0, 1.0])
    sx, sy, sz = node.get("scale", [1.0, 1.0, 1.0])
    rot = [
        1 - 2 * (qy * qy + qz * qz), 2 * (qx * qy + qz * qw), 2 * (qx * qz - qy * qw),
        2 * (qx * qy - qz * qw), 1 - 2 * (qx * qx + qz * qz), 2 * (qy * qz + qx * qw),
        2 * (qx * qz + qy * qw), 2 * (qy * qz - qx * qw), 1 - 2 * (qx * qx + qy * qy),
    ]
    return [
        rot[0] * sx, rot[1] * sx, rot[2] * sx, 0.0,
        rot[3] * sy, rot[4] * sy, rot[5] * sy, 0.0,
        rot[6] * sz, rot[7] * sz, rot[8] * sz, 0.0,
        tx, ty, tz, 1.0,
    ]


def _read(gltf: dict, binary: bytes, index: int) -> list[tuple]:
    accessor = gltf["accessors"][index]
    view = gltf["bufferViews"][accessor["bufferView"]]
    width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[accessor["type"]]
    fmt, size = {5120: ("b", 1), 5121: ("B", 1), 5122: ("h", 2), 5123: ("H", 2),
                 5125: ("I", 4), 5126: ("f", 4)}[accessor["componentType"]]
    if accessor.get("normalized") or "sparse" in accessor:
        raise ValueError("normalized or sparse accessors are not read")
    stride = view.get("byteStride") or width * size
    start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    item = struct.Struct("<" + fmt * width)
    return [item.unpack_from(binary, start + i * stride) for i in range(accessor["count"])]


def triangles(path: Path) -> list[tuple[tuple[float, float, float], ...]]:
    """Every triangle of the default scene, in model space (y up)."""
    data = path.read_bytes()
    if data[:4] != b"glTF":
        raise ValueError(f"{path} is not binary glTF")
    length = struct.unpack_from("<I", data, 12)[0]
    gltf = json.loads(data[20:20 + length])
    rest = 20 + length
    binary = data[rest + 8:rest + 8 + struct.unpack_from("<I", data, rest)[0]] if rest < len(data) else b""
    if gltf.get("extensionsRequired"):
        raise ValueError(f"{path} requires {gltf['extensionsRequired']}")
    out = []

    def visit(index: int, parent: Matrix) -> None:
        node = gltf["nodes"][index]
        world = _multiply(parent, _local(node))
        if "mesh" in node:
            for primitive in gltf["meshes"][node["mesh"]]["primitives"]:
                if primitive.get("mode", 4) != 4:
                    continue
                points = [
                    (world[0] * x + world[4] * y + world[8] * z + world[12],
                     world[1] * x + world[5] * y + world[9] * z + world[13],
                     world[2] * x + world[6] * y + world[10] * z + world[14])
                    for x, y, z in _read(gltf, binary, primitive["attributes"]["POSITION"])
                ]
                if "indices" in primitive:
                    order = [i[0] for i in _read(gltf, binary, primitive["indices"])]
                else:
                    order = list(range(len(points)))
                for k in range(0, len(order) - 2, 3):
                    out.append((points[order[k]], points[order[k + 1]], points[order[k + 2]]))
        for child in node.get("children", []):
            visit(child, world)

    scene = gltf["scenes"][gltf.get("scene", 0)]
    for root in scene["nodes"]:
        visit(root, _identity())
    return out


def _overlaps(triangle, rect) -> bool:
    """Whether a triangle's ground shadow (x, z) meets `rect` (separating axes)."""
    x0, z0, x1, z1 = rect
    pts = [(p[0], p[2]) for p in triangle]
    if max(p[0] for p in pts) < x0 or min(p[0] for p in pts) > x1:
        return False
    if max(p[1] for p in pts) < z0 or min(p[1] for p in pts) > z1:
        return False
    corners = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
    for i in range(3):
        (ax, az), (bx, bz) = pts[i], pts[(i + 1) % 3]
        nx, nz = bz - az, ax - bx
        if nx == 0 and nz == 0:
            continue
        tri = [nx * px + nz * pz for px, pz in pts]
        box = [nx * cx + nz * cz for cx, cz in corners]
        if max(tri) < min(box) or min(tri) > max(box):
            return False
    return True


def top(tris, rect, fallback: float) -> float:
    """The block's top (metres): the highest point of any triangle over
    `rect` that starts below head height; `fallback` when there is none."""
    best = -math.inf
    x0, z0, x1, z1 = rect
    for triangle in tris:
        (ax, a, az), (bx, b, bz), (cx, c, cz) = triangle
        # Written out, for there are millions: over heads, no higher than
        # what was found, or past one side of the ground rectangle.
        if a >= HEADROOM and b >= HEADROOM and c >= HEADROOM or a <= best and b <= best and c <= best:
            continue
        if (ax < x0 and bx < x0 and cx < x0 or ax > x1 and bx > x1 and cx > x1
                or az < z0 and bz < z0 and cz < z0 or az > z1 and bz > z1 and cz > z1):
            continue
        high = max(a, b, c)
        if _overlaps(triangle, rect):
            best = high
    return fallback if best == -math.inf else best


# Pieces a low block is measured in, at most this wide (metres): a bench's
# seat and its back stand at their own heights.
CELL = 0.2
# Tops are rounded up to this (metres), so a surface's pieces of nearly
# one height merge again.
STEP = 0.05


def surfaces(tris, rect, level=0.0) -> list[tuple[list[float], float]]:
    """`rect` cut into pieces of at most `CELL` a side, each measured on its
    own (rounded up to `STEP`), pieces over no geometry dropped, and
    neighbours of one height merged back into rectangles: `(rect, top)`.
    Heights within `level` below a higher one stand at that one."""
    x0, z0, x1, z1 = rect
    nx = max(1, math.ceil(round((x1 - x0) / CELL, 6)))
    nz = max(1, math.ceil(round((z1 - z0) / CELL, 6)))
    xs = [x0 + (x1 - x0) * i / nx for i in range(nx + 1)]
    zs = [z0 + (z1 - z0) * j / nz for j in range(nz + 1)]
    # A millimetre inside each piece, so a face on its edge belongs to one side.
    inset = 0.001
    grid = [[None] * nx for _ in range(nz)]
    # Each cell measures only the triangles whose bounds reach it: the same
    # answer as measuring them all, in a fraction of the time.
    near = [[[] for _ in range(nx)] for _ in range(nz)]
    wide, deep = (x1 - x0) / nx, (z1 - z0) / nz
    # Farther than this no cell's bounds reach.
    left, right, front, back = x0 - 2 * wide, x1 + 2 * wide, z0 - 2 * deep, z1 + 2 * deep
    for triangle in tris:
        (ax, a, az), (bx, b, bz), (cx, c, cz) = triangle
        if (a >= HEADROOM and b >= HEADROOM and c >= HEADROOM
                or ax < left and bx < left and cx < left or ax > right and bx > right and cx > right
                or az < front and bz < front and cz < front or az > back and bz > back and cz > back):
            continue
        px, pz = (ax, bx, cx), (az, bz, cz)
        # One cell more on each side than the bounds touch, for rounding.
        i0 = max(0, math.floor((min(px) - x0) / wide) - 1)
        i1 = min(nx - 1, math.floor((max(px) - x0) / wide) + 1)
        j0 = max(0, math.floor((min(pz) - z0) / deep) - 1)
        j1 = min(nz - 1, math.floor((max(pz) - z0) / deep) + 1)
        for j in range(j0, j1 + 1):
            for i in range(i0, i1 + 1):
                near[j][i].append(triangle)
    for j in range(nz):
        for i in range(nx):
            cell = [xs[i] + inset, zs[j] + inset, xs[i + 1] - inset, zs[j + 1] - inset]
            measured = top(near[j][i], cell, None)
            if measured is not None:
                grid[j][i] = math.ceil(round(measured / STEP, 6)) * STEP
    levelled = {}
    highest = math.inf
    for height in sorted({h for row in grid for h in row if h is not None}, reverse=True):
        if highest - height > level + 1e-6:
            highest = height
        levelled[height] = highest
    grid = [[levelled.get(h) for h in row] for row in grid]
    # Runs along x in each row, then equal runs stacked along z.
    runs = {}
    for j in range(nz):
        i = 0
        while i < nx:
            height = grid[j][i]
            k = i
            while k + 1 < nx and grid[j][k + 1] == height:
                k += 1
            if height is not None:
                runs[(j, i, k)] = height
            i = k + 1
    out = []
    used = set()
    for (j, i, k), height in sorted(runs.items()):
        if (j, i, k) in used:
            continue
        last = j
        while (last + 1, i, k) in runs and runs[(last + 1, i, k)] == height:
            last += 1
            used.add((last, i, k))
        out.append(([xs[i], zs[j], xs[k + 1], zs[last + 1]], round(height, 6)))
    return out


# The highest feet a jump lifts (metres): `arena::JUMP_SPEED`, ADR 0141, 0175.
JUMP = 1.56
# Leaves, flowers and straw are uneven: parts of a prop within this much of
# each other (metres) stand as one surface, so nobody trips on a petal.
LEVEL = 0.2


def prop_surfaces(tris, rect) -> list[tuple[list[float], float]]:
    """A small prop without a collision plan (a flower box, a hedge, hay),
    as `(rect, top)`: one block of its height if that is above a jump, else
    its `surfaces` with nearly equal heights levelled up to the highest."""
    whole = top(tris, rect, None)
    if whole is None:
        return []
    if whole > JUMP:
        return [(list(rect), whole)]
    return surfaces(tris, rect, LEVEL)


def main() -> None:
    """Prints each model's plan blocks with their measured tops, and checks
    the measurement against the solids, whose heights the plan does give."""
    root = Path(__file__).resolve().parents[2] / "assets/hub/models"
    models = json.loads((root / "models.json").read_text())
    for name, model in sorted(models.items()):
        plan = model.get("plan") or {}
        if not plan.get("blocks") and not plan.get("solids"):
            continue
        tris = triangles(root / f"{name}.glb")
        for s in plan.get("solids", []):
            measured = top(tris, [s[0], s[2], s[3], s[5]], model["size"][1])
            print(f"{name:28} solid {s} measured {measured:.2f}")
        for rect in plan.get("blocks", []):
            print(f"{name:28} block {rect} top {top(tris, rect, model['size'][1]):.2f}")


if __name__ == "__main__":
    main()
