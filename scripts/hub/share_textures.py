#!/usr/bin/env python3
"""Share the hub models' textures instead of embedding a copy in each GLB.

    python3 scripts/hub/share_textures.py [GLB ...]   # default: every hub model
    python3 scripts/hub/share_textures.py --check

Each building embeds the texture sets it wears, and most sets are the same
library images, so thirty buildings carried 504 images of which 126 were
distinct: 2.2 GB on the GPU once decoded, where 0.74 GB would do. This moves
every embedded image into `assets/hub/models/textures/<hash>.<ext>` (named by
its content, so equal images become one file) and points the GLB at it by
URI. The game loads a path once, so a texture shared by twenty buildings
is decoded and uploaded once.

`build_procedural_building.py` runs it on each model it exports; both delete
textures no model uses any more. `--check`
fails if any hub GLB still embeds an image, refers to a missing texture, or
if a texture is no longer referenced.
"""

import hashlib
import json
import struct
import sys
from pathlib import Path

MODELS = Path(__file__).resolve().parents[2] / "assets/hub/models"
FOLDER = "textures"
GLB_MAGIC, JSON_CHUNK, BIN_CHUNK = 0x46546C67, 0x4E4F534A, 0x004E4942
EXTENSIONS = {"image/jpeg": "jpg", "image/png": "png"}


def read_glb(data):
    magic, version, _ = struct.unpack_from("<III", data, 0)
    if magic != GLB_MAGIC or version != 2:
        raise ValueError("not a glTF 2 binary")
    offset, doc, binary = 12, None, b""
    while offset < len(data):
        length, kind = struct.unpack_from("<II", data, offset)
        chunk = data[offset + 8:offset + 8 + length]
        if kind == JSON_CHUNK:
            doc = json.loads(chunk)
        elif kind == BIN_CHUNK:
            binary = chunk
        offset += 8 + length
    return doc, binary


def write_glb(doc, binary):
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    binary += b"\0" * (-len(binary) % 4)
    chunks = struct.pack("<II", len(text), JSON_CHUNK) + text
    if binary:
        chunks += struct.pack("<II", len(binary), BIN_CHUNK) + binary
    return struct.pack("<III", GLB_MAGIC, 2, 12 + len(chunks)) + chunks


def externalize(doc, binary, folder, uri_folder=FOLDER):
    """Moves each image held in the binary chunk to `folder` (a Path; one
    file per distinct content) and drops its bytes, re-packing the buffer
    views that remain. The GLB refers to each as `<uri_folder>/<name>`.
    Returns the new (doc, binary) and the files' names."""
    images = doc.get("images", [])
    moved = {}
    for image in images:
        if "bufferView" not in image:
            continue
        view = doc["bufferViews"][image["bufferView"]]
        start = view.get("byteOffset", 0)
        blob = binary[start:start + view["byteLength"]]
        name = f"{hashlib.sha256(blob).hexdigest()[:20]}.{EXTENSIONS[image['mimeType']]}"
        path = folder / name
        if not path.exists():
            folder.mkdir(parents=True, exist_ok=True)
            path.write_bytes(blob)
        moved[image["bufferView"]] = name
        image.pop("bufferView")
        image.pop("mimeType")
        image["uri"] = f"{uri_folder}/{name}"
    if not moved:
        return doc, binary, []
    # Keep the other views, 4-byte aligned, and renumber what points at them.
    keep = [k for k in range(len(doc["bufferViews"])) if k not in moved]
    renumber, packed, views = {}, bytearray(), []
    for new, old in enumerate(keep):
        view = dict(doc["bufferViews"][old])
        start = view.get("byteOffset", 0)
        packed += b"\0" * (-len(packed) % 4)
        view["byteOffset"] = len(packed)
        packed += binary[start:start + view["byteLength"]]
        views.append(view)
        renumber[old] = new
    doc["bufferViews"] = views
    for accessor in doc.get("accessors", []):
        if "bufferView" in accessor:
            accessor["bufferView"] = renumber[accessor["bufferView"]]
        sparse = accessor.get("sparse")
        if sparse:
            for part in ("indices", "values"):
                sparse[part]["bufferView"] = renumber[sparse[part]["bufferView"]]
    packed += b"\0" * (-len(packed) % 4)
    if packed:
        doc["buffers"] = [{"byteLength": len(packed)}]
    else:
        doc.pop("buffers", None)
    return doc, bytes(packed), sorted(set(moved.values()))


def share(path):
    doc, binary = read_glb(path.read_bytes())
    doc, binary, names = externalize(doc, binary, path.parent / FOLDER)
    if names:
        path.write_bytes(write_glb(doc, binary))
    return names


def referenced(path):
    doc, _ = read_glb(path.read_bytes())
    embedded = [image.get("name", "?") for image in doc.get("images", []) if "bufferView" in image]
    uris = [image["uri"] for image in doc.get("images", []) if "uri" in image]
    return embedded, uris


def prune():
    """Deletes shared textures no hub model refers to any more (a rebuilt
    model's old occlusion and grime bakes)."""
    used = {uri for glb in MODELS.glob("*.glb") for uri in referenced(glb)[1]}
    gone = [t for t in (MODELS / FOLDER).glob("*") if f"{FOLDER}/{t.name}" not in used]
    for texture in gone:
        texture.unlink()
    return len(gone)


def check():
    problems, used = [], set()
    for glb in sorted(MODELS.glob("*.glb")):
        embedded, uris = referenced(glb)
        if embedded:
            problems.append(f"{glb.name} embeds {len(embedded)} images: run scripts/hub/share_textures.py")
        for uri in uris:
            used.add(uri)
            if not (MODELS / uri).is_file():
                problems.append(f"{glb.name} refers to missing {uri}")
    for texture in sorted((MODELS / FOLDER).glob("*")):
        if f"{FOLDER}/{texture.name}" not in used:
            problems.append(f"{FOLDER}/{texture.name} is no longer used: delete it")
    if problems:
        raise SystemExit("\n".join(problems))
    print(f"hub textures shared: {len(used)} files")


def main():
    if "--check" in sys.argv:
        check()
        return
    paths = [Path(a) for a in sys.argv[1:]] or sorted(MODELS.glob("*.glb"))
    for path in paths:
        names = share(path)
        if names:
            print(f"{path.name}: {len(names)} textures shared")
    if gone := prune():
        print(f"deleted {gone} unused textures")


if __name__ == "__main__":
    main()
