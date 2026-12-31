#!/usr/bin/env python3
"""Composed spell sounds: several layers, each with its job and its moment.

    R="uv run --no-project --with numpy==2.2.6 --with soundfile==0.14.0 python"
    $R scripts/audio/compose_sounds.py CLASS [SPELL...]      # make and measure
    $R scripts/audio/compose_sounds.py CLASS --stems [SPELL...]  # each layer too

Reads scripts/audio/compositions/CLASS.toml and writes one WAV a cue and
version to `$PITBORN_TAKES/composed/CLASS/SPELL/CUE-VERSION.wav`. Nothing it
reads or writes may enter the repository (ADR 0135). A source is
`gen/NAME-N` (a layer made with a generator, `$PITBORN_TAKES/CLASS-layers`) or
`lib/NAME` (a licensed recording, `$PITBORN_LIBRARY`); the second kind never
goes to a generator.

`[SPELL.CUE.VERSION]` has `level` (dB, sound_taste.loudness), `length`
(seconds, room and all), `room` (a name in [rooms]), and `layers`, each:
  job    what it is for, in words
  src    its source; from, to: the seconds of it used (all)
  mark   the second of the source that lands on `at` (its `from`)
  at     milliseconds into the cue (0)
  db     its loudest 120 ms against the other layers'
  speed  1 as recorded, under it slower and lower
  low, high   what is kept of it, Hz; reverse, true to turn it round;
  notch  pitches taken out of it, Hz, as they sound at its `speed`: nothing rings
  fade   [in, out] seconds; swell, dB it rises from its start to its end
  wet    dB of it sent to the room (none)
  pan    -1 to 1
"""
import argparse
import os
import tomllib
from pathlib import Path

import numpy as np
import soundfile as sf

import sound_taste as taste

RATE = 44100
ROOT = Path(__file__).resolve().parents[2]
TAKES = Path(os.environ.get('PITBORN_TAKES', Path.home() / 'dev/pitborn-gen/audio'))
LIBRARY = Path(os.environ.get('PITBORN_LIBRARY', Path.home() / 'dev/sound-library/sonniss-gdc-2026/necro/44'))
FIELDS = {'job', 'src', 'from', 'to', 'mark', 'at', 'db', 'speed', 'low', 'high', 'reverse', 'fade', 'swell', 'wet', 'pan', 'notch'}


def source(name, group):
    kind, _, rest = name.partition('/')
    path = {'gen': TAKES / f'{group}-layers' / f'{rest}.mp3', 'lib': LIBRARY / f'{rest}.wav'}[kind]
    x, rate = sf.read(path, always_2d=True)
    assert rate == RATE, f'{name}: {rate} Hz'
    return x[:, :2] if x.shape[1] > 1 else np.repeat(x, 2, axis=1)


def band(x, low, high, notches=()):
    """Fourth-order slopes, no shift in time."""
    n = len(x) + RATE // 4
    f = np.maximum(np.fft.rfftfreq(n, 1 / RATE), 1e-3)
    keep = np.ones_like(f)
    if low:
        keep /= np.sqrt(1 + (low / f) ** 8)
    if high:
        keep /= np.sqrt(1 + (f / high) ** 8)
    for pitch in notches:
        keep *= 1 - 0.94 * np.exp(-((f / pitch - 1) / 0.03) ** 2)
    return np.fft.irfft(np.fft.rfft(x, n, axis=0) * keep[:, None], n, axis=0)[:len(x)]


def loudest(x, seconds=0.12):
    """The loudest moment's level (dB), low bass counted for less."""
    y = band(x, 50, None)
    power = np.r_[0, np.cumsum((y ** 2).mean(axis=1))]
    k = min(int(seconds * RATE), len(y))
    return 10 * np.log10(((power[k:] - power[:-k]) / k).max() + 1e-12)


def room(seconds, dark, before=0.018, seed=5):
    """A stone chamber: a few early walls, then a tail that darkens."""
    rng = np.random.default_rng(seed)
    n = int(seconds * 1.3 * RATE)
    t = np.arange(n) / RATE
    tail = np.zeros((n, 2))
    for low, high, share, lasts in ((60, 250, 1.0, 1.15), (250, 900, 0.8, 1.0), (900, 2600, 0.45, 0.7), (2600, 8000, 0.22, 0.4)):
        noise = band(rng.standard_normal((n, 2)), low, min(high, max(dark, low * 1.2)))
        noise /= np.sqrt((noise ** 2).mean())
        tail += noise * (share * np.exp(-6.9 * t / (seconds * lasts)) * (1 - np.exp(-t / 0.02)))[:, None]
    out = np.zeros((n + int(before * RATE), 2))
    out[-n:] = tail
    for k in range(7):
        at = int((before * 0.6 + rng.uniform(0.004, 0.07)) * RATE)
        out[at] += rng.uniform(-1, 1, 2) * 9 * np.exp(-k / 4)
    return out / np.sqrt((out ** 2).sum(axis=0).mean())


def convolve(x, y):
    n = len(x) + len(y) - 1
    return np.fft.irfft(np.fft.rfft(x, n, axis=0) * np.fft.rfft(y, n, axis=0), n, axis=0)


def shaped(layer, group):
    """The layer as it will be laid, and the sample of it that lands on `at`."""
    wrong = set(layer) - FIELDS
    assert not wrong, f'{layer.get("src")}: {wrong}'
    x = source(layer['src'], group)
    start, end = layer.get('from', 0.0), min(layer.get('to', 1e9), len(x) / RATE)
    x = x[int(start * RATE):int(end * RATE)].copy()
    mark = layer.get('mark', end if layer.get('reverse') else start) - start
    if layer.get('reverse'):
        x, mark = x[::-1].copy(), (end - start) - mark
    speed = layer.get('speed', 1.0)
    if speed != 1:
        at = np.arange(int(len(x) / speed)) * speed
        x = np.stack([np.interp(at, np.arange(len(x)), side) for side in x.T], axis=1)
        mark /= speed
    x = band(x, layer.get('low'), layer.get('high'), layer.get('notch', ()))
    if 'swell' in layer:
        x *= 10 ** (np.linspace(-layer['swell'], 0, len(x)) / 20)[:, None]
    rise, fall = layer.get('fade', [0.004, 0.05])
    for n, side in ((int(rise * RATE), 1), (int(fall * RATE), -1)):
        n = min(n, len(x))
        if n:
            ramp = np.sin(np.linspace(0, np.pi / 2, n))[:, None]
            x[::side][:n] *= ramp
    x *= 10 ** ((layer.get('db', 0) - 20 - loudest(x)) / 20)
    pan = layer.get('pan', 0.0)
    return x * [min(1, 1 - pan), min(1, 1 + pan)], int(mark * RATE)


def compose(cue, rooms, group, stems=None):
    n = int(cue['length'] * RATE)
    dry, sent = np.zeros((n, 2)), np.zeros((n, 2))
    for number, layer in enumerate(cue['layers']):
        x, mark = shaped(layer, group)
        at = int(layer.get('at', 0) * RATE / 1000) - mark
        x, at = x[max(0, -at):], max(0, at)
        x = x[:n - at]
        # What the start of the cue cuts off must not click.
        k = min(len(x), 90)
        x[:k] *= np.linspace(0, 1, k)[:, None]
        dry[at:at + len(x)] += x
        if 'wet' in layer:
            sent[at:at + len(x)] += x * 10 ** (layer['wet'] / 20)
        if stems is not None:
            own = np.zeros((n, 2))
            own[at:at + len(x)] = x
            stems.append((layer.get('job', layer['src']), own))
    whole = dry + convolve(sent, room(**rooms[cue['room']]))[:n] if sent.any() else dry
    whole = band(whole, 28, None)
    whole = np.tanh(whole / np.abs(whole).max() * 1.5)  # the layers held together
    k = int(cue.get('out', 0.25) * RATE)
    whole[-k:] *= (np.cos(np.linspace(0, np.pi / 2, k)) ** 2)[:, None]
    return whole / np.abs(whole).max()


def cues(plan, names):
    for spell, parts in plan.items():
        if spell == 'rooms' or names and spell not in names:
            continue
        for cue, versions in parts.items():
            for version, one in versions.items():
                yield spell, cue, version, one


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('group')
    parser.add_argument('names', nargs='*')
    parser.add_argument('--stems', action='store_true')
    args = parser.parse_args()
    plan = tomllib.loads((ROOT / f'scripts/audio/compositions/{args.group}.toml').read_text())
    for spell, cue, version, one in cues(plan, args.names):
        stems = [] if args.stems else None
        x = compose(one, plan['rooms'], args.group, stems)
        folder = TAKES / 'composed' / args.group / spell
        folder.mkdir(parents=True, exist_ok=True)
        sf.write(folder / f'{cue}-{version}.wav', x, RATE)
        for number, (_, own) in enumerate(stems or []):
            sf.write(folder / f'{cue}-{version}-layer{number}.wav', own, RATE)
        print(f'{spell}/{cue}-{version}: {len(one["layers"])} layers, {len(x) / RATE:.2f} s,'
              f' {taste.loudness(x):.1f} dB', ' '.join(taste.faults(x, cue in ('charge',))))


if __name__ == '__main__':
    main()
