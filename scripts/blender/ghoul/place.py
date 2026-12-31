"""Puts the Ghoul into the assets, its textures beside it: `place.py GHOUL.glb`."""

import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'scripts/hub'))
import share_textures  # noqa: E402

to = ROOT / 'assets/characters/units'
shutil.rmtree(to / 'textures', ignore_errors=True)
to.mkdir(parents=True, exist_ok=True)
doc, data = share_textures.read_glb(Path(sys.argv[1]).read_bytes())
doc, data = share_textures.externalize(doc, data, to / 'textures')[:2]
(to / 'ghoul.glb').write_bytes(share_textures.write_glb(doc, data))
for mesh in doc['meshes']:
    count = sum(doc['accessors'][part['indices']]['count'] // 3 for part in mesh['primitives'])
    print(mesh['name'], count, 'triangles;', ', '.join(clip['name'] for clip in doc['animations']))
