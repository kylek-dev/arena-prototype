#!/usr/bin/env python3
"""Check complete-build files and HTTP MIME/path wiring, not a rendered browser."""

from functools import partial
from html.parser import HTMLParser
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
from urllib.request import Request, urlopen
import json
import os


ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / 'dist'


class References(HTMLParser):
    def __init__(self):
        super().__init__()
        self.urls = []

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        key = 'src' if tag == 'script' else 'href' if tag == 'link' else None
        value = attrs.get(key, '')
        if value and not value.startswith('data:'):
            assert value.startswith('./'), f'Non-relative build URL: {value}'
            self.urls.append(value)


class QuietHandler(SimpleHTTPRequestHandler):
    def log_message(self, *_args):
        pass


# A quick build (scripts/build-quick.sh) is for trying a change on this machine.
if (DIST / 'pkg/QUICK').exists() and os.environ.get('ARENA_WEB_PROFILE', 'web') == 'web':
    raise SystemExit('dist/ holds a quick engine build, which is never shipped: run scripts/build-web.sh')
# Packed engines are sent in place of the plain ones (ADR 0217): the shipped
# build has them all, and a quick one none, which would be of an older engine.
for name in ('arena_client_bg.wasm', 'arena_client_webgpu_bg.wasm'):
    for packed in (DIST / f'pkg/{name}.zst', DIST / f'pkg/{name}.br'):
        if (DIST / 'pkg/QUICK').exists():
            assert not packed.exists(), f'{packed.name} is left from another build'
        elif os.environ.get('ARENA_WEB_PROFILE', 'web') == 'web':
            assert packed.is_file(), f'{packed.name} is missing: run scripts/build-web.sh'
# So are the models (ADR 0222).
for model in (DIST / 'assets').rglob('*.glb'):
    packed = model.with_name(f'{model.name}.zst')
    if (DIST / 'pkg/QUICK').exists():
        assert not packed.exists(), f'{packed} is left from another build'
    elif os.environ.get('ARENA_WEB_PROFILE', 'web') == 'web':
        assert packed.is_file(), f'{packed} is missing: run scripts/build-web.sh'
# A large texture comes in two parts (ADR 0223), and the first one alone would
# stay blurred for good. `pack-build.mjs --check` compares what is in them.
for half in (DIST / 'assets').rglob('*.ktx2'):
    with half.open('rb') as file:
        file.seek(40)
        file.seek(80 + 24 * int.from_bytes(file.read(4), 'little'))
        parted = file.read(8) == b'PITBTOP1'
    assert parted == half.with_name(f'{half.name}.top').is_file(), f'{half} and its .top do not belong together'
# The engine's lines to saved data files (ADR 0210) and changed code (ADR 0216,
# whose feature brings the first along) are for development alone.
if os.environ.get('ARENA_WEB_PROFILE', 'web') == 'web':
    engine = [path for path in (DIST / 'pkg').rglob('*.js') if 'live_data_' in path.read_text()]
    assert not engine, f'The shipped engine was built with `live-data`: {engine}'
    engine = [path for path in (DIST / 'pkg').rglob('*.js') if 'live_code_' in path.read_text()]
    assert not engine, f'The shipped engine takes changed code, see scripts/live-code.sh: {engine}'
    page = [path for path in DIST.rglob('*.js') if '__live-code' in path.read_text() or '__live-data' in path.read_text()]
    assert not page, f'The shipped page has a development module: {page}'

parser = References()
parser.feed((DIST / 'index.html').read_text())
assert parser.urls, 'No built frontend references'
manifest = json.loads((DIST / 'assets/character.json').read_text())
# Kit-built players ship one GLB per kit plus every variant texture they name.
characters = ([f"assets/{kit['path']}" for kit in manifest.get('kits', [])] +
              sorted({f"assets/{v['texture']}" for kit in manifest.get('kits', [])
                      for m in kit['materials'].values() for v in m.get('variants', [])
                      if v['texture']}))
if manifest['available'] and not characters:
    characters = [f"assets/characters/{manifest.get('model')}.glb"]
for character in characters:
    assert (DIST / character).is_file(), character
# Kits ship their images as files beside them (character_kits.ship_glb).
kit_images = []
for kit in [f"assets/{kit['path']}" for kit in manifest.get('kits', [])]:
    data = (DIST / kit).read_bytes()
    document = json.loads(data[20:20 + int.from_bytes(data[12:16], 'little')])
    for image in document.get('images', []):
        assert 'uri' in image, f'{kit} embeds an image: decoded in one long task'
        kit_images.append(str(Path(kit).parent / image['uri']))
characters.extend(sorted(set(kit_images)))
# Each has its compressed copy, plain and packed (ADR 0176).
for image in kit_images:
    for end in ('.ktx2', '.ktx2.zst'):
        assert (DIST / f'{image}{end}').is_file(), f'{image}{end} is missing: run scripts/build-web.sh'

# The spell effects' stacks, cut into the layers the browser takes (ADR 0222).
effect_layers = []
for stack in ('effects', 'sheets'):
    header = (DIST / f'assets/vfx/{stack}.png').read_bytes()[16:24]
    side, height = (int.from_bytes(header[at:at + 4], 'big') for at in (0, 4))
    effect_layers += [f'assets/vfx/{stack}-{layer:02}.rgba{end}' for layer in range(height // side)
                      for end in ('', '.zst')]

paths = ['index.html', 'pkg/arena_client.js', 'pkg/arena_client_bg.wasm',
         'pkg/arena_client_webgpu.js', 'pkg/arena_client_webgpu_bg.wasm', 'pkg/sizes.json',
         'assets/licenses/universal-strafes-MIT.txt',
         *[f"assets/licenses/font-{name.split('/')[1]}-OFL.txt" for name in json.loads(
             (ROOT / 'package.json').read_text())['dependencies'] if name.startswith('@fontsource')],
         'assets/character.json',
         'assets/weapons/gladiator-greatsword.glb',
         'assets/weapons/moonlit-voidblade.glb',
         'assets/weapons/sunwarden-hammer.glb',
         *[f'assets/weapons/{name}.glb' for name in (
             'bloodbinder-needle', 'necromancer-scythe', 'plaguedoctor-vial-cane', 'riftcaller-split-staff',
             'tidesinger-bell-staff', 'wildkeeper-crook')],
         'assets/textures/stone-floor.png',
         'assets/textures/stone-bricks.png', 'assets/textures/stone-wall.png',
         'assets/textures/stone-granite.png',
         'assets/textures/wood-planks.png', 'assets/textures/metal-grate.png',
         'assets/textures/metal-panels.png', 'assets/textures/sky.png',
         'assets/textures/sky-dusk.png',
         *sorted({f"assets/{json.loads(scene.read_text())['sky']}"
                  for scene in (ROOT / 'assets/arenas').glob('*/scene.json')}),
         # What each arena map's scene places, and every texture beside it.
         *sorted({f"assets/arenas/{scene.parent.name}/models/{placed['file']}.glb"
                  for scene in (ROOT / 'assets/arenas').glob('*/scene.json')
                  for placed in json.loads(scene.read_text())['models']}),
         *sorted(str(texture.relative_to(ROOT))
                 for texture in (ROOT / 'assets/arenas').glob('*/models/textures/*')),
         'assets/textures/ground-sand.png', 'assets/textures/ground-snow.png',
         'assets/textures/ground-grass.png', 'assets/maps/colosseum.json',
         'assets/maps/index.json', 'assets/props/catalog.json',
         'assets/props/Barrel.gltf', 'assets/props/Barrel.bin',
         'assets/props/T_Trim_Furniture_BaseColor.png',
         *[f'assets/hub/models/{name}.glb' for name in json.loads(
             (ROOT / 'assets/hub/models/models.json').read_text())],
         # The hub models' shared textures (scripts/hub/share_textures.py).
         *[f'assets/hub/models/textures/{texture.name}'
           for texture in sorted((ROOT / 'assets/hub/models/textures').iterdir())],
         *[f'assets/hub/peaks/{file.name}' for file in sorted((ROOT / 'assets/hub/peaks').iterdir())
           if file.suffix in ('.jpg', '.png', '.glb')],
         *parser.urls]
if (DIST / 'pkg/QUICK').exists():
    # It may hold one renderer's engine; the page needs at least that one.
    built = [name for name in ('arena_client', 'arena_client_webgpu') if (DIST / f'pkg/{name}_bg.wasm').exists()]
    assert built, 'No engine in dist/pkg'
    paths = [path for path in paths if not path.startswith('pkg/arena_client')]
    paths += [f'pkg/{name}{end}' for name in built for end in ('.js', '_bg.wasm')]
paths.extend(characters)
paths.extend(effect_layers)
# The sound index is always there; its bundle only with the private sounds
# (ADR 0135).
paths.append('assets/audio/index.json')
bundle = json.loads((DIST / 'assets/audio/index.json').read_text())['bundle']
if bundle:
    paths.append(f'assets/audio/{bundle}')
server = ThreadingHTTPServer(('127.0.0.1', 0), partial(QuietHandler, directory=str(ROOT)))
thread = Thread(target=server.serve_forever, daemon=True)
thread.start()
try:
    for path in paths:
        # Serving ROOT makes /dist/ a real non-root hosting prefix.
        url = f'http://127.0.0.1:{server.server_port}/dist/{path}'
        with urlopen(Request(url, method='HEAD')) as response:
            assert response.status == 200, path
            assert int(response.headers['Content-Length']) > 0, path
            if path.endswith('.wasm'):
                assert response.headers.get_content_type() == 'application/wasm'
    print(f'PASS: {len(paths)} static resources under /dist/; WASM MIME correct. No browser used.')
finally:
    server.shutdown()
    server.server_close()
    thread.join()
