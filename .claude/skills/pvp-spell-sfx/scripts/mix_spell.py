#!/usr/bin/env python3
"""Lays a recipe's layers into one finished sound (pvp-spell-sfx skill).

    uv run --no-project --with numpy==2.2.6 --with soundfile==0.14.0 \\
        python mix_spell.py RECIPE.json OUT.wav

The same recipe gives the same samples. Prints the finished sound's telemetry
and every gate missed, by layer, and exits 1 on one that the recipe does not
waive. `sonniss/...` is looked up in `$PITBORN_LIBRARY`, `generated/...` in
`$PITBORN_TAKES`; the sound may not be written into the repository.

Beyond the skill's schema a layer may have, all optional:
  job          what it is for
  from_s, to_s the seconds of the source used; mark_s the one that lands on
               offset_ms (its start after the trim)
  fade_in_ms   a slower onset; swell_db how far it rises to its end; reverse
  notch_hz     pitches taken out; room_db how much of it the room gets; pan
  waive        {gate: why} for a gate it is meant to miss
and the recipe:
  kind         "cast" follows the cast time and may begin softly; else "hit"
  heavy        true for the ultimate's loudness; length_ms, fade_out_ms
  game_level_db  how loud the game plays it (sound_taste.loudness), for the
               gain in sounds.toml, and `weight`, the row of spell_sounds.WEIGHTS
               that says how far it carries; the mixer only keeps them
  delay_ms     how long after its moment the game plays it; kept too
  room         {seconds, dark}; high_shelf_db, a gentle tilt over 2.5 kHz
"""
import argparse
import json
import sys
from pathlib import Path

import numpy as np
import soundfile as sf

import analyze_sfx as sfx

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'scripts/audio'))
import compose_sounds as composer  # noqa: E402

RATE = sfx.RATE
LAYER = {'slot', 'path', 'offset_ms', 'trim_silence_db', 'pitch_semitones', 'hpf_hz', 'lpf_hz', 'gain_db', 'fade_out_ms',
         'job', 'from_s', 'to_s', 'mark_s', 'fade_in_ms', 'swell_db', 'reverse', 'notch_hz', 'room_db', 'pan', 'waive'}
RECIPE = {'spell', 'target_lufs', 'limiter_ceiling_db', 'layers', 'kind', 'heavy', 'length_ms', 'fade_out_ms', 'room',
          'high_shelf_db', 'game_level_db', 'weight', 'delay_ms', 'waive'}


def source(path):
    kind, _, rest = path.partition('/')
    return {'sonniss': composer.LIBRARY, 'generated': composer.TAKES}[kind] / rest


def prepared(layer):
    """The layer cut, turned, pitched and filtered, its loudest 120 ms at
    `gain_db`; the sample of it that lands on `offset_ms`; its telemetry as
    cut, at full height."""
    wrong = set(layer) - LAYER
    if wrong:
        raise SystemExit(f'{layer.get("path")}: unknown {sorted(wrong)}')
    x = sfx.load(source(layer['path']))
    start = layer.get('from_s', 0.0)
    x = x[int(start * RATE):int(layer.get('to_s', 1e9) * RATE)].copy()
    mark = int((layer['mark_s'] - start) * RATE) if 'mark_s' in layer else None
    if layer.get('reverse'):
        x, mark = x[::-1].copy(), None if mark is None else len(x) - mark
    x /= max(np.abs(x).max(), 1e-9)
    if mark is None:
        cut = sfx.silence(x, layer.get('trim_silence_db', -45.0))
        x, mark = x[cut:], 0
    speed = 2 ** (layer.get('pitch_semitones', 0.0) / 12)
    if speed != 1:  # as a tape: lower is slower
        if speed > 1:
            x = composer.band(x, None, 0.45 * RATE / speed)
        x = sfx.resample(x, speed * RATE)
        mark = int(mark / speed)
    x = composer.band(x, layer.get('hpf_hz'), layer.get('lpf_hz'), layer.get('notch_hz', ()))
    if 'swell_db' in layer:
        x *= 10 ** (np.linspace(-layer['swell_db'], 0, len(x)) / 20)[:, None]
    for ms, side in ((layer.get('fade_in_ms', 2), 1), (layer.get('fade_out_ms', 30), -1)):
        n = min(int(ms * RATE / 1000), len(x))
        if n:
            x[::side][:n] *= np.sin(np.linspace(0, np.pi / 2, n))[:, None] ** 2
    told = sfx.analyze(x / max(np.abs(x).max(), 1e-9) * 0.89)
    x *= 10 ** ((layer.get('gain_db', 0.0) - 20 - composer.loudest(x)) / 20)
    pan = layer.get('pan', 0.0)
    return x * [min(1, 1 - pan), min(1, 1 + pan)], mark, told


def limited(x, ceiling_db):
    """The peaks held under the ceiling by a gain that moves over 10 ms, so
    that nothing is bent; and how much it took at most (dB)."""
    top, reach = 10 ** (ceiling_db / 20), int(0.005 * RATE)
    for _ in range(4):
        need = np.minimum(1, top / np.maximum(sfx.true_peaks(x), 1e-9))
        around = np.lib.stride_tricks.sliding_window_view(np.pad(need, 2 * reach, constant_values=1), 2 * reach + 1).min(axis=1)
        window = np.hanning(2 * reach + 3)[1:-1]
        gain = np.convolve(around, window / window.sum(), 'valid')
        x = x * gain[:, None]
        if sfx.true_peaks(x).max() <= top * 1.003:
            break
    return x, gain


def mastered(x, target, ceiling_db):
    """At the target loudness under the ceiling, and what the limiter took."""
    gain, out = target - sfx.lufs(x), x
    for _ in range(12):
        out, _ = limited(x * 10 ** (gain / 20), ceiling_db)
        miss = target - sfx.lufs(out)
        if abs(miss) < 0.05:
            break
        gain += miss
    before = sfx.true_peaks(x).max() * 10 ** (gain / 20)
    # A soft sound's peaks may not reach the ceiling: its loudness gives way.
    lift = 10 ** ((ceiling_db - 0.2) / 20) / sfx.true_peaks(out).max()
    if lift > 1:
        out = out * lift
    return out, max(0.0, 20 * np.log10(before) - ceiling_db)


def mix(recipe):
    """(samples, telemetry, gates missed, layers alone)."""
    wrong = set(recipe) - RECIPE
    if wrong:
        raise SystemExit(f'{recipe.get("spell")}: unknown {sorted(wrong)}')
    ready = [prepared(layer) for layer in recipe['layers']]
    ends = [int(layer.get('offset_ms', 0) * RATE / 1000) - mark + len(x) for layer, (x, mark, _) in zip(recipe['layers'], ready)]
    n = int(recipe['length_ms'] * RATE / 1000) if 'length_ms' in recipe else max(ends)
    dry, sent, alone, missed = np.zeros((n, 2)), np.zeros((n, 2)), [], []
    for number, (layer, (x, mark, told)) in enumerate(zip(recipe['layers'], ready)):
        at = int(layer.get('offset_ms', 0) * RATE / 1000) - mark
        x, at = x[max(0, -at):][:n - max(0, at)].copy(), max(0, at)
        k = min(len(x), 90)
        x[:k] *= np.linspace(0, 1, k)[:, None]
        own = np.zeros((n, 2))
        own[at:at + len(x)] = x
        alone.append(own)
        dry += own
        if 'room_db' in layer:
            sent += own * 10 ** (layer['room_db'] / 20)
        missed += [(f'{number} {layer["slot"]}', gate, layer.get('waive', {}).get(gate))
                   for gate in sfx.layer_gates(told, layer['slot'])]
        for other in range(number):
            first, slot = recipe['layers'][other], layer['slot']
            if slot in ('transient', 'body') and first['slot'] == slot \
                    and abs(ready[other][2]['spectral_centroid_hz'] - told['spectral_centroid_hz']) < 300 \
                    and abs(first.get('pitch_semitones', 0) - layer.get('pitch_semitones', 0)) < 4:
                missed.append((f'{number} {slot}', 'mud', layer.get('waive', {}).get('mud')))
    whole = dry
    if sent.any():
        whole = dry + composer.convolve(sent, composer.room(**recipe['room']))[:n]
    whole = composer.band(whole, 28, None)
    if recipe.get('high_shelf_db'):
        spectrum = np.fft.rfft(whole, n + RATE // 4, axis=0)
        f = np.fft.rfftfreq(n + RATE // 4, 1 / RATE)
        part = 1 / (1 + (2500 / np.maximum(f, 1)) ** 2)
        whole = np.fft.irfft(spectrum * (10 ** (recipe['high_shelf_db'] * part / 20))[:, None], n + RATE // 4, axis=0)[:n]
    k = min(n, int(recipe.get('fade_out_ms', 200) * RATE / 1000))
    whole[-k:] *= (np.cos(np.linspace(0, np.pi / 2, k)) ** 2)[:, None]
    whole, held = mastered(whole, recipe.get('target_lufs', -14.0), recipe.get('limiter_ceiling_db', -1.0))
    told = sfx.analyze(whole)
    told['bright_together'] = sfx.bright_together(alone)
    told['limiter_db'] = round(held, 1)
    missed += [('mix', gate, recipe.get('waive', {}).get(gate))
               for gate in sfx.mix_gates(told, recipe.get('kind', 'hit'), recipe.get('heavy', False))]
    return whole, told, missed, alone


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('recipe', type=Path)
    parser.add_argument('out', type=Path)
    args = parser.parse_args()
    out = args.out.resolve()
    if any((folder / '.git').exists() for folder in out.parents):
        raise SystemExit(f'{out} is inside a Git checkout: sounds must stay outside')
    whole, told, missed, _ = mix(json.loads(args.recipe.read_text()))
    out.parent.mkdir(parents=True, exist_ok=True)
    sf.write(out, whole, RATE, subtype='PCM_24')
    told['waived'] = [f'{where}: {gate} ({why})' for where, gate, why in missed if why]
    told['failed'] = [f'{where}: {gate}' for where, gate, why in missed if not why]
    print(json.dumps({'file': str(out), **told}))
    sys.exit(bool(told['failed']))


if __name__ == '__main__':
    main()
