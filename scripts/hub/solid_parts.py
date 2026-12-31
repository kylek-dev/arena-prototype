#!/usr/bin/env python3
"""Which parts of the hub's code-built models are solids, so that nobody ever
sees one of their faces from behind. The client draws those one-sided (ADR 0229).

    python3 scripts/hub/solid_parts.py          # is models.json up to date?
    python3 scripts/hub/solid_parts.py --write  # after a model was rebuilt

A part is one material of a model. It is solid when every piece of stone it
has a face of is closed and turned outward: each edge is walked once each way,
and the piece's volume is positive. Pieces are followed across materials, as a
band of plain stone may be closed by its carved side. Writes `oneSided`
into assets/hub/models/models.json: the materials that are drawn one-sided.
Reads binary glTF with the standard library only."""

from __future__ import annotations

import json
import struct
import sys
from array import array
from collections import defaultdict
from pathlib import Path

MODELS = Path(__file__).resolve().parents[2] / "assets/hub/models"
WELD = 2000  # corners closer than 1/2000 m are one
# Bands whose open edges lie against the wall they run round. Of 1.1 million
# rays from behind their faces three got out of the building, as few as of
# parts that are closed (2026-12-31); look again when the minster is rebuilt.
COVERED = {"black-minster-dressed", "black-minster-trim"}
KINDS = {5126: "f", 5125: "I", 5123: "H", 5121: "B"}


def parts(path: Path):
    """Each material with its corners' positions and its triangles."""
    data = path.read_bytes()
    length = struct.unpack("<I", data[12:16])[0]
    gltf, blob = json.loads(data[20 : 20 + length]), data[28 + length :]

    def read(index: int, width: int) -> list[tuple]:
        accessor = gltf["accessors"][index]
        view = gltf["bufferViews"][accessor["bufferView"]]
        kind = KINDS[accessor["componentType"]]
        row = array(kind).itemsize * width
        stride = view.get("byteStride") or row
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        flat = array(kind)
        for at in range(start, start + stride * accessor["count"], stride):
            flat.frombytes(blob[at : at + row])
        return [tuple(flat[i : i + width]) for i in range(0, len(flat), width)]

    for mesh in gltf["meshes"]:
        for primitive in mesh["primitives"]:
            corners = [i for (i,) in read(primitive["indices"], 1)]
            triangles = [corners[i : i + 3] for i in range(0, len(corners), 3)]
            material = gltf["materials"][primitive["material"]]
            yield material, read(primitive["attributes"]["POSITION"], 3), triangles


def solid(path: Path) -> list[str]:
    welded: dict[tuple, int] = {}
    places: list[tuple] = []
    faces: list[tuple[int, int, int]] = []
    owners: list[str] = []
    for material, points, triangles in parts(path):
        # What is cut out or seen through shows its back.
        if material.get("alphaMode", "OPAQUE") != "OPAQUE":
            continue
        ids = []
        for point in points:
            key = tuple(round(c * WELD) for c in point)
            if key not in welded:
                welded[key] = len(places)
                places.append(point)
            ids.append(welded[key])
        for a, b, c in triangles:
            face = (ids[a], ids[b], ids[c])
            if len(set(face)) == 3:
                faces.append(face)
                owners.append(material["name"])

    above = list(range(len(places)))

    def piece(i: int) -> int:
        while above[i] != i:
            above[i] = above[above[i]]
            i = above[i]
        return i

    walked: dict[tuple[int, int], int] = defaultdict(int)
    for a, b, c in faces:
        above[piece(a)] = piece(b)
        above[piece(b)] = piece(c)
        for one, two in ((a, b), (b, c), (c, a)):
            walked[min(one, two), max(one, two)] += 1 if one < two else -1
    open_pieces = {piece(edge[0]) for edge, times in walked.items() if times}
    volume: dict[int, float] = defaultdict(float)
    for a, b, c in faces:
        (ax, ay, az), (bx, by, bz), (cx, cy, cz) = places[a], places[b], places[c]
        volume[piece(a)] += ax * (by * cz - bz * cy) - ay * (bx * cz - bz * cx) + az * (bx * cy - by * cx)
    open_pieces |= {at for at, size in volume.items() if size <= 0}
    seen = {owner for owner, face in zip(owners, faces) if piece(face[0]) in open_pieces}
    return sorted(set(owners) - (seen - COVERED))


def main() -> None:
    file = MODELS / "models.json"
    before = file.read_text()
    models = json.loads(before)
    for name, model in models.items():
        if "procedural" in model:
            model["oneSided"] = solid(MODELS / f"{name}.glb")
    after = json.dumps(models, indent=2) + "\n"
    if "--write" in sys.argv:
        file.write_text(after)
        for name, model in models.items():
            print(name, *model.get("oneSided", []))
    elif after != before:
        sys.exit("models.json is behind the models: run scripts/hub/solid_parts.py --write")


if __name__ == "__main__":
    main()
