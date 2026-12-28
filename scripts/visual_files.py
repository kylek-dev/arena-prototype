"""The files of assets/data/visuals/, the spells' looks (ADR 0213), for scripts.

The engine reads them as one: their texts one after the other
(crates/arena-client/src/spell_vfx/visual_files/join.rs).
"""
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FOLDER = 'assets/data/visuals'


def files(folder=ROOT / FOLDER):
    """Every file of the looks, in the engine's order."""
    folder = Path(folder)
    found = [p for p in folder.rglob('*.toml') if not any(part.startswith('.') for part in p.relative_to(folder).parts)]
    return sorted(found, key=lambda p: p.relative_to(folder).as_posix())


def load(folder=ROOT / FOLDER):
    """All the looks as one value."""
    return tomllib.loads('\n'.join(p.read_text(encoding='utf-8') for p in files(folder)))
