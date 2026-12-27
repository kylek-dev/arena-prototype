#!/usr/bin/env python3
"""Make the hub's ambience and steps, and an arena's weather and bell (ADR 0199),
from private recordings.

    R="uv run --no-project --with numpy==2.2.6 --with soundfile==0.14.0 python"
    $R scripts/audio/ambience_sounds.py measure
    $R scripts/audio/ambience_sounds.py apply [NAME...]
    $R scripts/audio/ambience_sounds.py page listen.html

The recipes are in ambience-recipes.toml. The recordings are in
`~/dev/pitborn-gen/audio/ambience` (or $PITBORN_AMBIENCE): `lib/` copies from
the licensed Sonniss library, with the name each has there in `sources.json`,
and `gen/` ElevenLabs takes, with their prompts in `credits.jsonl`. Library
recordings are never given to a generator. `apply` writes the ones in use (or
only those named) to the private assets' `audio/ambience/`, all equally loud,
with a record of what each was made from. Nothing it reads or writes belongs in this repository.
"""
import base64
import html
import io
import json
import os
import sys
import tomllib
from pathlib import Path

import numpy as np
import soundfile as sf

from pack_sounds import private_folder
from prepare_sounds import RATE, digest

HERE = Path(__file__).resolve().parent
FOLDER = Path(os.environ.get('PITBORN_AMBIENCE', '~/dev/pitborn-gen/audio/ambience')).expanduser()
RECIPES = tomllib.loads((HERE / 'ambience-recipes.toml').read_text())
DATA = tomllib.loads((HERE.parents[1] / 'assets/data/ambience.toml').read_text())
STORED = DATA['stored_db']
PAD = round(DATA['loop_pad_ms'] / 1000 * RATE)
STEP_SECONDS = 0.35
# Quiet noise under everything else: packed harder than the spells (0.2).
COMPRESSION = 0.7


def source(part):
    if 'partials' in part:
        return HERE / 'ambience-recipes.toml'
    if 'library' in part:
        return FOLDER / f"lib/{part['library']}.wav"
    return FOLDER / f"gen/{part['take']}.mp3"


def read(part, start=0.0, seconds=None):
    """Two channels at RATE."""
    path = source(part)
    rate = sf.info(path).samplerate
    x, _ = sf.read(path, start=int(start * rate), always_2d=True,
                   frames=-1 if seconds is None else int(seconds * rate))
    x = x[:, :2] if x.shape[1] > 1 else np.repeat(x, 2, axis=1)
    if rate != RATE:
        n = int(len(x) * RATE / rate)
        spectrum = np.fft.rfft(x, axis=0)[:n // 2 + 1]
        x = np.fft.irfft(spectrum, n, axis=0) * n / len(x)
    return x


def cut(x, low, high):
    """Without what lies below `low` and above `high` Hz, 12 dB an octave."""
    n = len(x) + RATE // 2
    f = np.fft.rfftfreq(n, 1 / RATE)
    keep = 1 / np.sqrt(1 + (low / np.maximum(f, 1)) ** 4) / np.sqrt(1 + (f / high) ** 4)
    return np.fft.irfft(np.fft.rfft(x, n, axis=0) * keep[:, None], n, axis=0)[:len(x)]


def levels(x):
    """The loudness of each 400 ms (dB), weighted as sound_taste.loudness."""
    n = len(x) + RATE // 2
    f = np.fft.rfftfreq(n, 1 / RATE)
    weight = (f / 60) ** 2 / (1 + (f / 60) ** 2)
    weight = weight * (1 + 0.585 * (f / 1650) ** 2 / (1 + (f / 1650) ** 2))
    y = np.fft.irfft(np.fft.rfft(x, n, axis=0) * weight[:, None], n, axis=0)
    power = np.r_[0, np.cumsum((y ** 2).mean(axis=1))]
    k = int(0.4 * RATE)
    return 10 * np.log10((power[k:] - power[:-k]) / k + 1e-12)


def even(x, share):
    """Less of its slow swells: `share` of them gone (over two seconds)."""
    k = 2 * RATE
    power = np.pad((x ** 2).mean(axis=1), k // 2, mode='reflect')
    total = np.r_[0, np.cumsum(power)]
    swell = np.sqrt((total[k:] - total[:-k]) / k)[:len(x)] + 1e-9
    return x * ((np.median(swell) / swell) ** share)[:, None]


def tamed(x):
    """The rare snap above 0.6 bent under full scale; the rest untouched."""
    over = np.maximum(np.abs(x) - 0.6, 0)
    return np.where(over > 0, np.sign(x) * (0.6 + 0.3 * np.tanh(over / 0.3)), x)


def pieces(x, n, size, random):
    """A ring of `n` samples laid with pieces of `x`, each crossing into the
    next at equal power; no piece begins where a recent one did."""
    count = round(n / (size * RATE * 0.6))
    hop = n / count
    size = int(size * RATE)
    window = np.sin(np.linspace(0, np.pi, size, endpoint=False))
    ring, power, recent = np.zeros((n, 2)), np.zeros(n), []
    room = len(x) - size
    for i in range(count):
        starts = random.integers(0, room, 40)
        best = max(starts, key=lambda s: min([abs(s - r) for r in recent[-3:]] or [0]))
        recent.append(best)
        piece = x[best:best + size]
        if i % 2:
            piece = piece[:, ::-1]
        at = (int(i * hop) + np.arange(size)) % n
        ring[at] += piece * window[:, None]
        power[at] += window ** 2
    return ring / np.sqrt(power)[:, None]


def pops(ring, count, random):
    """Single snaps of the campfire, soft and seldom, over `ring`."""
    fire = cut(read({'library': 'pine-campfire'}, 30, 60), 500, 5000)
    loud = np.abs(fire).max(axis=1)
    size = int(0.12 * RATE)
    snaps = []
    while len(snaps) < count:
        top = int(loud.argmax())
        loud[max(0, top - RATE):top + RATE] = 0
        if RATE < top < len(fire) - RATE:
            snap = fire[top - 200:top - 200 + size]
            snaps.append(snap / np.abs(snap).max() * np.linspace(1, 0, size)[:, None] ** 2)
    bed = np.sqrt((ring ** 2).mean())
    places = (np.arange(count) + random.uniform(0.1, 0.9, count)) / count * len(ring)
    for snap, place in zip(snaps, places):
        at = (int(place) + np.arange(size)) % len(ring)
        ring[at] += snap * bed * random.uniform(1.5, 4)
    return ring


def loop(name, number):
    recipe = RECIPES['loops'][name]
    part = recipe['alternatives'][number - 1]
    n = recipe['seconds'] * RATE
    random = np.random.default_rng(199 + number)
    if 'pieces' in part:
        x = read(part, part['from'], part['to'] - part['from'])
        x = even(cut(x, part['low'], part['high']), part['even'])
        ring = pieces(x, n, part['pieces'], random)
    else:
        cross = 3 * RATE
        x = read(part, part['from'], recipe['seconds'] + 3.05)
        x = even(cut(x, part['low'], part['high']), part['even'])[:n + cross]
        assert len(x) == n + cross, f'{name} {number}: the recording is too short'
        ring = x[:n].copy()
        turn = np.linspace(0, np.pi / 2, cross)[:, None]
        ring[:cross] = x[:cross] * np.sin(turn) + x[n:] * np.cos(turn)
    if 'pops' in part:
        ring = pops(ring, part['pops'], random)
    if not recipe.get('stereo'):
        ring = ring.mean(axis=1, keepdims=True)
    x = np.concatenate([ring[-PAD:], ring, ring[:PAD]])
    return tamed(x * 10 ** ((STORED - np.percentile(levels(x), 75)) / 20))


def steps(name, number):
    """The feet of a take, each cut out and equally loud."""
    recipe = RECIPES['steps'][name]
    part = recipe['alternatives'][number - 1]
    x = np.pad(cut(read(part), part['low'], part['high']), ((RATE // 10, RATE // 2), (0, 0)))
    x = x.mean(axis=1, keepdims=True)
    k = RATE // 100
    level = np.abs(x[:len(x) // k * k, 0]).reshape(-1, k).max(axis=1)
    # Loud against its own second: some feet are far softer than others.
    around = np.array([level[max(0, i - 40):i + 40].max() for i in range(len(level))])
    found, quiet = [], 99
    for i, (now, most) in enumerate(zip(level, around)):
        if now > 0.2 * most and most > 0.08 * level.max():
            if quiet > 22:
                found.append(i)
            quiet = 0
        else:
            quiet += 1
    out = []
    size = int(STEP_SECONDS * RATE)
    for i in found:
        foot = x[i * k - k // 2:i * k - k // 2 + size].copy()
        if len(foot) < size:
            continue
        foot[:k // 2] *= np.linspace(0, 1, k // 2)[:, None]
        foot[-size // 3:] *= np.linspace(1, 0, size // 3 + (size % 3 > 0))[:, None] ** 2
        padded = np.pad(foot, ((0, RATE // 5), (0, 0)))
        foot = foot * 10 ** ((STORED - levels(padded).max()) / 20)
        out.append(tamed(foot))
    return out[:recipe['count']]


def toll(part, n):
    """A bell struck once, from numbers alone: each partial is two lines a
    little apart, which beat as a real bell's do."""
    t = np.arange(n) / RATE
    random = np.random.default_rng(199)
    x = np.zeros(n)
    for ratio, loud, seconds in part['partials']:
        f = part['hum'] * ratio
        split = random.uniform(0.15, 0.45)
        fall = 10 ** (-3 * t / seconds)
        for line, share in ((f - split / 2, 0.6), (f + split / 2, 0.4)):
            x += share * loud * fall * np.sin(2 * np.pi * line * t + random.uniform(0, 2 * np.pi))
    # The clapper, wrapped in weed: no click, a dull knock.
    knock = cut(random.standard_normal((n, 1)), 60, 380)[:, 0]
    x += part['knock'] * knock / np.abs(knock).max() * np.exp(-t / 0.05)
    x *= 1 - np.exp(-t / part['attack'])
    # What stands of the walls gives a little back.
    m = int(1.6 * RATE)
    walls = cut(random.standard_normal((m, 1)), 80, 900)[:, 0] * np.exp(-np.arange(m) / RATE / 0.4)
    walls[:int(0.03 * RATE)] = 0
    size = n + m
    back = np.fft.irfft(np.fft.rfft(x, size) * np.fft.rfft(walls, size), size)[:n]
    x += part['walls'] * back * np.sqrt((x ** 2).mean() / (back ** 2).mean())
    return x[:, None]


def shot(name, number):
    """A sound heard once, as long as its recipe says."""
    recipe = RECIPES['shots'][name]
    part = recipe['alternatives'][number - 1]
    n = round(recipe['seconds'] * RATE)
    if 'partials' in part:
        x = toll(part, n)
    else:
        x = read(part, part['from'], recipe['seconds'] + 0.1).mean(axis=1, keepdims=True)
        x = cut(x, part['low'], part['high'])[:n]
        assert len(x) == n, f'{name} {number}: the recording is too short'
        rise = int(part['rise'] * RATE)
        x[:rise] *= np.linspace(0, 1, rise)[:, None] ** 2
    fall = int(recipe['fall'] * RATE)
    x[-fall:] *= np.linspace(1, 0, fall)[:, None] ** 2
    return tamed(x * 10 ** ((STORED - levels(x).max()) / 20))


def made(kind, name, number):
    if kind == 'steps':
        return steps(name, number)
    return [loop(name, number) if kind == 'loops' else shot(name, number)]


def rows():
    for kind in ('loops', 'shots', 'steps'):
        for name, recipe in RECIPES[kind].items():
            for number, part in enumerate(recipe['alternatives'], 1):
                yield kind, name, number, part, number == recipe['use']


def measure():
    for kind, name, number, part, used in rows():
        sounds = made(kind, name, number)
        x = np.concatenate(sounds)
        l = levels(x)
        spectrum = np.abs(np.fft.rfft(x.mean(axis=1))) ** 2
        f = np.fft.rfftfreq(len(x), 1 / RATE)
        centre = (f * spectrum).sum() / spectrum.sum()
        print(f"{'*' if used else ' '} {name} {number} ({source(part).stem}): {len(sounds)} × "
              f'{len(sounds[0]) / RATE:.2f} s, level {np.percentile(l, 5):.1f} to '
              f'{np.percentile(l, 95):.1f} (middle {np.median(l):.1f}), peak '
              f'{np.abs(x).max():.2f}, centre {centre:.0f} Hz')


def ogg(x):
    out = io.BytesIO()
    sf.write(out, x, RATE, format='OGG', subtype='VORBIS', compression_level=COMPRESSION)
    return out.getvalue()


def apply(only):
    out = private_folder() / 'audio/ambience'
    out.mkdir(parents=True, exist_ok=True)
    notes = out / 'provenance.json'
    record = json.loads(notes.read_text()) if only and notes.is_file() else {}
    total = 0
    if unknown := set(only) - {name for _, name, *_ in rows()}:
        raise SystemExit(f'no recipe for {", ".join(sorted(unknown))}')
    for kind, name, number, part, used in rows():
        if not used or (only and name not in only):
            continue
        sounds = made(kind, name, number)
        if kind == 'steps' and len(sounds) < RECIPES[kind][name]['count']:
            raise SystemExit(f'{name} {number}: only {len(sounds)} steps found')
        for i, x in enumerate(sounds, 1):
            stem = f'{name}-{i}' if kind == 'steps' else name
            wanted = DATA['sounds'][f'ambience/{stem}']['length_ms']
            if abs(len(x) / RATE * 1000 - wanted) > 1:
                raise SystemExit(f'{stem}: {len(x) / RATE * 1000:.0f} ms, but the data says {wanted}')
            path = out / f'{stem}.ogg'
            path.write_bytes(ogg(x))
            total += path.stat().st_size
            record[stem] = {'from': source(part).name, 'from_sha256': digest(source(part)),
                            'sha256': digest(path)}
    notes.write_text(json.dumps(record, indent=1) + '\n')
    print(f'{len(record)} sounds in {out}, {total:,} bytes')


def origin(part):
    if 'partials' in part:
        return 'Made from numbers: ambience_sounds.toll'
    if 'library' in part:
        name = json.loads((FOLDER / 'lib/sources.json').read_text())[part['library']]
        return f'Sonniss library: {name}'
    takes = [json.loads(line) for line in (FOLDER / 'credits.jsonl').read_text().splitlines()]
    return 'ElevenLabs: ' + next(t['text'] for t in takes if t['take'] == part['take'])


# The sample: the places are those of planning/HUB-PLAN.md (x east, z south).
ARRIVAL, RUN_AT, FORGE = np.array([0.0, 16.6]), 16.0, np.array([-13.5, -12.0])
SPEED, SECONDS = 7.2, 40


def sample(things):
    """`SECONDS` of the game's own balance: standing at the arrival, then
    running to the forge. `things` are (sound, x, z)."""
    used = {(kind, name): made(kind, name, number)
            for kind, name, number, _, chosen in rows() if chosen and kind != 'shots'}
    n = SECONDS * RATE
    t = np.arange(n) / RATE
    way = FORGE - ARRIVAL
    long = np.hypot(*way)
    gone = np.clip((t - RUN_AT) * SPEED / long, 0, 1)
    ear = ARRIVAL + gone[:, None] * way
    gain = lambda db: 10 ** ((db - STORED) / 20)
    gust = np.zeros(n)
    for start, rise, hold, fall, strength in ((3, 3, 1.5, 5, 0.8), (23, 2.5, 2, 6, 1.0)):
        s = np.interp(t, [start, start + rise, start + rise + hold, start + rise + hold + fall],
                      [0, 1, 1, 0])
        gust += strength * s * s * (3 - 2 * s)
    out = np.zeros((n, 2))
    wind = DATA['wind']

    def ring(name, into):
        x = used['loops', name][0][PAD:-PAD]
        return np.repeat(x, 2, axis=1)[:, :2][(np.arange(n) + int(into * len(x))) % len(x)] \
            if x.shape[1] == 1 else x[(np.arange(n) + int(into * len(x))) % len(x)]
    out += ring('wind', 0.3) * (gain(wind['bed_db']) * (0.75 + 0.25 * gust))[:, None]
    out += ring('gust', 0.6) * (gain(wind['gust_db']) * gust)[:, None]
    kinds = {e['sound'].split('/')[1]: e for e in DATA['emitters']}
    for i, (name, x, z) in enumerate(things):
        e = kinds[name]
        off = np.array([x, z]) - ear
        away = np.clip((np.hypot(*off.T) - e['near']) / (e['far'] - e['near']), 0, 1)
        level = gain(e['level_db']) * (1 - away) ** 2
        level = level * (1 - e.get('wind', 0) + e.get('wind', 0) * gust)
        side = np.clip(off[:, 0] / np.maximum(np.hypot(off[:, 0], off[:, 1] - 8), 1), -1, 1)
        angle = (side * wind['pan'] + 1) * np.pi / 4
        out += ring(name, (0.37 * i + 0.1) % 1) * np.stack(
            [level * np.cos(angle), level * np.sin(angle)], axis=1) * np.sqrt(2)
    s = DATA['steps']
    feet = used['steps', 'stone']
    at, i = RUN_AT + 0.12, 0
    while at < RUN_AT + long / SPEED:
        foot = feet[i * 3 % len(feet)]
        k = int(at * RATE)
        out[k:k + len(foot)] += foot * gain(s['own_db'])
        # The run's clip at the engine's fastest: two steps in 0.467 s.
        at, i = at + 0.2333, i + 1
    fade = np.minimum(1, np.minimum(t / 2.5, (SECONDS - t) / 1.5))[:, None]
    return out * fade


def page(out, things):
    parts, seen, number = [], None, 0

    def button(data, title, note, picked=False):
        url = base64.b64encode(data).decode()
        return (f'<li><button class="take{" picked" if picked else ""}" '
                f'data-src="data:audio/ogg;base64,{url}">{title}</button><p>{html.escape(note)}</p></li>')
    mix = sample(things)
    parts.append('<h2>The hub, mixed</h2><ul>' + button(
        ogg(mix / np.abs(mix).max() * 0.7), '<b>0</b> Arrival, then the run to the forge',
        '40 seconds in the balance of the game, made louder to be heard here: 16 s standing at '
        'the arrival (wind, a gust, maples, fountain), then the run on stone, then the forge.') + '</ul>')
    for kind, name, take, part, used in rows():
        if seen != name:
            parts.append(('</ul>' if seen else '') + f'<h2>{TITLES[name]}</h2><ul>')
            seen = name
        number += 1
        sounds = made(kind, name, take)
        gap = np.zeros((int(0.25 * RATE), 1))
        x = sounds[0] if kind != 'steps' else np.concatenate([y for s in sounds for y in (s, gap)])
        x = x * min(3.5, 0.9 / np.abs(x).max())
        length = {'loops': f'{len(x) / RATE:.0f} s loop', 'shots': f'{len(x) / RATE:.0f} s'}.get(
            kind, f'{len(sounds)} steps')
        parts.append(button(ogg(x), f'<b>{number}</b> {"In the game" if used else "Alternative"} '
                            f'<small>{length} · {name}={take}</small>', origin(part), used))
    Path(out).write_text(PAGE.replace('@', ''.join(parts) + '</ul>'))
    print(out, f'{Path(out).stat().st_size:,} bytes')


TITLES = {
    'wind': 'Wind, always there', 'gust': 'Gusts over the wind', 'leaves': 'Maple leaves',
    'fire': 'Braziers and fires', 'fountain': 'Fountain', 'waterfall': 'Waterfall, from the overlook',
    'forge': 'Forge', 'church': 'Inside the church', 'stone': 'Footsteps on stone',
    'dirt': 'Footsteps on dirt', 'rain': 'Drowned Cathedral: rain',
    'lapping': 'Drowned Cathedral: water', 'toll': 'Drowned Cathedral: the bell',
    'thunder-1': 'Far thunder 1', 'thunder-2': 'Far thunder 2', 'thunder-3': 'Far thunder 3',
}
PAGE = '''<!doctype html><html lang="en"><meta charset="utf-8"><title>Hub ambience</title>
<style>
body{background:#101216;color:#d8d4c8;font:16px/1.45 system-ui;margin:2rem auto;max-width:62rem;padding:0 1rem}
h1{font-size:1.4rem}h2{margin:2rem 0 .3rem;font-size:1.1rem}ul{list-style:none;margin:0;padding:0}
li{display:grid;grid-template-columns:19rem 1fr;gap:1rem;align-items:start;padding:.35rem 0}p{margin:.2rem 0}
button{background:#1b1e24;color:inherit;border:1px solid #3a3f49;padding:.45rem .8rem;font:inherit;cursor:pointer;text-align:left}
button.picked{border-color:#c9a54a}button.on{background:#3a3420}small{opacity:.6}
</style>
<h1>Hub ambience</h1>
<p>Gold border: in the game. Name any you want changed by its number. Loops play until pressed again. Single sounds are all equally loud here; in the game they are quiet and fade with distance.</p>
<label>Volume <input id="v" type="range" min="0" max="1" step="0.01" value="0.5"></label>
@
<script>
let now;const v=document.getElementById("v");
v.oninput=()=>{if(now)now.audio.volume=v.value};
document.querySelectorAll("button.take").forEach(b=>b.onclick=()=>{
  const same=now&&now.b===b;if(now){now.audio.pause();now.b.classList.remove("on")}
  now=null;if(same)return;const audio=new Audio(b.dataset.src);audio.volume=v.value;
  audio.loop=/loop/.test(b.textContent);audio.onended=()=>b.classList.remove("on");
  audio.play();b.classList.add("on");now={b,audio}});
</script></html>
'''


def main():
    what = sys.argv[1:]
    if what == ['measure']:
        measure()
    elif what[:1] == ['apply']:
        apply(what[1:])
    elif len(what) == 2 and what[0] == 'page':
        things = json.loads((FOLDER / 'things.json').read_text())
        page(what[1], things)
    else:
        raise SystemExit(__doc__)


if __name__ == '__main__':
    main()
