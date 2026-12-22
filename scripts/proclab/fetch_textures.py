#!/usr/bin/env python3
"""Download the procedural lab's CC0 texture sets and sky from Poly Haven.

Research tooling for docs/research/procedural-environments.md; nothing here is
shipped. Files go to the gitignored assets/proclab/, checked against the MD5
that Poly Haven's API publishes, and the exact URLs are recorded in
assets/proclab/sources.json. Poly Haven assets are CC0
(https://polyhaven.com/license). Standard library only.
"""

from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import sys
import urllib.request

ROOT = Path(__file__).resolve().parent.parent.parent
OUTPUT = ROOT / 'assets/proclab'
API = 'https://api.polyhaven.com/files/'
AGENT = {'User-Agent': 'arena-proclab-fetch'}
RESOLUTION = '2k'
# Poly Haven map name -> the file name the lab loads.
MAPS = {'Diffuse': 'diff', 'nor_gl': 'nor', 'arm': 'arm', 'Displacement': 'disp'}
TEXTURES = (
    'medieval_blocks_03',      # wall field: large ashlar blocks
    'sandstone_blocks_05',     # wall field, lighter alternative
    'rock_08',                 # plain dressed stone for modelled blocks
    'sandstone_cracks',        # plain stone, warmer alternative
    'cobblestone_floor_08',    # avenue cobbles
    'cobblestone_color',       # plaza pavers
    'stone_tiles_02',          # plaza flagstones, alternative
    'clay_roof_tiles_02',      # roof tiles
    'roof_slates_03',          # slate roof, alternative
    'white_plaster_02',        # house plaster
    'painted_plaster_wall',    # house plaster, alternative
    'rough_wood',              # timber beams
    'weathered_brown_planks',  # doors, shutters, crates
    'brown_planks_03',         # planks, darker alternative
    'rust_coarse_01',          # iron bands and hinges
)
SKY = 'kloofendal_48d_partly_cloudy_puresky'


def get(url):
    request = urllib.request.Request(url, headers=AGENT)
    with urllib.request.urlopen(request, timeout=300) as response:
        return response.read()


def fetch(job):
    path, url, md5 = job
    if path.is_file() and hashlib.md5(path.read_bytes()).hexdigest() == md5:
        return f'kept {path.relative_to(OUTPUT)}'
    data = get(url)
    if hashlib.md5(data).hexdigest() != md5:
        raise SystemExit(f'{url}: download does not match the published MD5')
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    return f'fetched {path.relative_to(OUTPUT)} ({len(data) // 1024} KiB)'


def main():
    jobs, sources = [], {}
    for asset in TEXTURES:
        files = json.loads(get(API + asset))
        for name, short in MAPS.items():
            entry = files[name][RESOLUTION]['jpg']
            jobs.append((OUTPUT / 'textures' / asset / f'{short}.jpg', entry['url'], entry['md5']))
            sources[f'textures/{asset}/{short}.jpg'] = {'url': entry['url'], 'md5': entry['md5']}
    entry = json.loads(get(API + SKY))['hdri'][RESOLUTION]['hdr']
    jobs.append((OUTPUT / 'sky' / 'sky.hdr', entry['url'], entry['md5']))
    sources['sky/sky.hdr'] = {'url': entry['url'], 'md5': entry['md5']}
    with ThreadPoolExecutor(8) as pool:
        for line in pool.map(fetch, jobs):
            print(line)
    OUTPUT.mkdir(parents=True, exist_ok=True)
    (OUTPUT / 'sources.json').write_text(json.dumps(
        {'license': 'CC0 1.0, https://polyhaven.com/license', 'files': sources}, indent=2) + '\n')


if __name__ == '__main__':
    sys.exit(main())
