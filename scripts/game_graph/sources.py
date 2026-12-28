"""Which files feed the game graph, and whether any changed since the last build.

A build records, for every source, its modification time, size and SHA-256.
The freshness check stats every source (a few milliseconds); only a file
whose time or size moved is hashed again, and only a changed hash, an added
or a removed source triggers a rebuild. Folders whose listing matters (the
painted icons, the hub models) count as sources too, by their sorted names.
"""
from __future__ import annotations

import hashlib
import os
from pathlib import Path

from . import parse

# Files read by the parsers, relative to the repository root.
SOURCE_GLOBS = [
    "assets/data/*.toml",
    "assets/data/visuals/**/*.toml",
    "assets/data/classes/*.toml",
    "assets/data/bots/*.toml",
    "assets/icons/manifest.json",
    "assets/characters/kits/*/kit.json",
    "assets/hub/models/models.json",
    "assets/README.md",
    "assets/provenance/*.md",
    "docs/palette.json",
    "docs/decisions/*.md",
    "docs/classes/*.md",
    *(folder + "/*.md" for folder in parse.TASK_DIRS),
    "crates/*/Cargo.toml",
]
# Folders whose file names (not contents) the graph depends on.
LISTED_DIRS = ["assets/icons/spells", "assets/hub/models", "assets/weapons", "assets/characters/kits"]
HERE = Path(__file__).resolve().parent


def source_files(root: Path) -> list[str]:
    root = Path(root)
    found: set[str] = set()
    for pattern in SOURCE_GLOBS:
        for p in root.glob(pattern):
            if p.is_file():
                found.add(p.relative_to(root).as_posix())
    for p in parse.code_files(root):  # scanned for data file references
        found.add(p.relative_to(root).as_posix())
    for d in LISTED_DIRS:
        if (root / d).is_dir():
            found.add(d + "/")
    return sorted(found)


def generator_files() -> list[Path]:
    return sorted(p for p in HERE.glob("*.py"))


def stat_of(root: Path, rel: str) -> tuple[int, int]:
    st = os.stat(root / rel)
    if rel.endswith("/"):
        return st.st_mtime_ns, len(os.listdir(root / rel))
    return st.st_mtime_ns, st.st_size


def digest(root: Path, rel: str) -> str:
    h = hashlib.sha256()
    if rel.endswith("/"):
        for name in sorted(os.listdir(root / rel)):
            h.update(name.encode() + b"\n")
    else:
        with open(root / rel, "rb") as f:
            for chunk in iter(lambda: f.read(1 << 20), b""):
                h.update(chunk)
    return h.hexdigest()


def generator_digest() -> str:
    h = hashlib.sha256()
    for p in generator_files():
        h.update(p.name.encode() + p.read_bytes())
    return h.hexdigest()


def snapshot(root: Path) -> dict[str, list]:
    """{path: [mtime_ns, size, sha256]} for every source now."""
    root = Path(root)
    return {rel: [*stat_of(root, rel), digest(root, rel)] for rel in source_files(root)}


def changes(root: Path, recorded: dict[str, list]) -> tuple[list[str], dict[str, list]]:
    """Sources that differ from the recorded snapshot, and the refreshed snapshot.

    Only files whose time or size moved are hashed; a touched but unchanged
    file updates its recorded time without counting as a change."""
    root = Path(root)
    now = source_files(root)
    changed: list[str] = []
    fresh: dict[str, list] = {}
    for rel in now:
        try:
            mtime, size = stat_of(root, rel)
        except FileNotFoundError:
            changed.append(rel)
            continue
        old = recorded.get(rel)
        if old and old[0] == mtime and old[1] == size:
            fresh[rel] = old
            continue
        sha = digest(root, rel)
        fresh[rel] = [mtime, size, sha]
        if not old or old[2] != sha:
            changed.append(rel)
    changed += [rel for rel in recorded if rel not in fresh]
    return sorted(set(changed)), fresh
