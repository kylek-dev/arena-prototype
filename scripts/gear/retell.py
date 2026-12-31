"""Writes anew what a set's head pieces tell the game (`TELLS`: the band and the hair it takes under it), in the shipped files.
Mesh, joints and textures stay as they are.

    python scripts/gear/retell.py SET MODULE        (numpy, scipy), e.g. sunwarden brow"""
import importlib
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def retell(path, tells):
    raw = open(path, "rb").read()
    size = struct.unpack_from("<I", raw, 12)[0]
    doc, rest = json.loads(raw[20:20 + size]), raw[20 + size:]
    root = next(n for n in doc["nodes"] if "hides" in n.get("extras", {}))
    root["extras"] = {"hides": root["extras"]["hides"], **tells}
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    with open(path, "wb") as f:
        f.write(struct.pack("<4sII", b"glTF", 2, 20 + len(text) + len(rest)) + struct.pack("<I4s", len(text), b"JSON") + text + rest)


if __name__ == "__main__":
    of, module = sys.argv[1:]
    sys.path[:0] = [os.path.join(HERE, of), HERE]
    tells = importlib.import_module(module).TELLS
    for body in ("human-female", "human-male"):
        path = os.path.join(HERE, "../../assets/gear", of, f"meshy-{body}", "head.glb")
        retell(path, tells(body))
        print(os.path.normpath(path), os.path.getsize(path))
