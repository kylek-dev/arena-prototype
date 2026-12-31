#!/usr/bin/env python3
"""What can be measured of one sound, as compact JSON (pvp-spell-sfx skill).

    uv run --no-project --with numpy==2.2.6 --with soundfile==0.14.0 \\
        python analyze_sfx.py FILE [--slot transient|body|sub|tail] [--kind hit|cast] [--heavy]

With --slot the skill's gates for a layer are checked, with --kind those for
a finished mix; `failed` then names what misses and the exit code is 1. The
`abrasion` part says how hard on the ear it is, whatever its loudness: see
NOTE.md. None of this is an ear.
"""
import argparse
import json
import sys
from pathlib import Path

import numpy as np
import soundfile as sf

RATE = 44100
STEP = 220  # 5 ms


def resample(x, rate, to=RATE):
    if rate == to:
        return x
    n = round(len(x) * to / rate)
    spectrum, kept = np.fft.rfft(x, axis=0), n // 2 + 1
    out = np.zeros((kept, x.shape[1]), complex)
    k = min(kept, len(spectrum))
    out[:k] = spectrum[:k]
    return np.fft.irfft(out, n, axis=0) * (n / len(x))


def load(path, seconds=None):
    """The file (or its first seconds) as 44.1 kHz stereo."""
    with sf.SoundFile(path) as file:
        rate = file.samplerate
        x = file.read(int(seconds * rate) if seconds else -1, always_2d=True)
    x = x[:, :2] if x.shape[1] > 1 else np.repeat(x, 2, axis=1)
    return resample(x, rate)


def db(value):
    return float(20 * np.log10(max(float(value), 1e-9)))


def silence(x, floor_db=-45.0):
    """Samples before the sound passes `floor_db` under full scale."""
    loud = np.abs(x).max(axis=1) > 10 ** (floor_db / 20)
    return int(np.argmax(loud)) if loud.any() else len(x)


def envelope(x):
    n = len(x) // STEP * STEP
    return np.sqrt((x[:n] ** 2).mean(axis=1).reshape(-1, STEP).mean(axis=1)) if n else np.zeros(1)


def onset(x):
    """(strength, attack in ms): the largest rise within 15 ms against the
    height (1: from nothing to full), and how long until half the height."""
    e = np.r_[np.zeros(3), envelope(x)]
    if e.max() <= 0:
        return 0.0, 0.0
    return float(min(1, (e[3:] - e[:-3]).max() / e.max())), float(np.argmax(e[3:] > 0.5 * e.max()) * 5)


def frames(x, n=2048):
    """Power of short windows: (frame, frequency)."""
    m = x.mean(axis=1)
    m = np.pad(m, (0, max(0, n + 1 - len(m))))
    window = np.hanning(n)
    return (np.array([np.abs(np.fft.rfft(m[a:a + n] * window)) ** 2 for a in range(0, len(m) - n, n // 4)]),
            np.fft.rfftfreq(n, 1 / RATE))


def weighted(x):
    """BS.1770's K weighting: its two filters as they act on each pitch."""
    def answer(b, a, z):
        return (b[0] + b[1] * z + b[2] * z ** 2) / (1 + a[0] * z + a[1] * z ** 2)
    n = len(x) + RATE // 2
    f = np.fft.rfftfreq(n, 1 / RATE)
    z = np.exp(-2j * np.pi * f / 48000)  # the filters as given, for 48 kHz
    k = answer((1.53512485958697, -2.69169618940638, 1.19839281085285), (-1.69065929318241, 0.73248077421585), z)
    k = k * answer((1.0, -2.0, 1.0), (-1.99004745483398, 0.99007225036621), z)
    return np.fft.irfft(np.fft.rfft(x, n, axis=0) * k[:, None], n, axis=0)[:len(x)]


def lufs(x):
    """Integrated loudness, gated. A sound under 400 ms is one block."""
    y = weighted(x)
    if len(y) < int(0.4 * RATE):
        y = np.pad(y, ((0, int(0.4 * RATE) - len(y)), (0, 0)))
    power = np.r_[0, np.cumsum((y ** 2).sum(axis=1))]
    k, hop = int(0.4 * RATE), int(0.1 * RATE)
    blocks = np.array([(power[a + k] - power[a]) / k for a in range(0, len(y) - k + 1, hop)])
    blocks = blocks[blocks > 10 ** ((-70 + 0.691) / 10)]
    if not len(blocks):
        return -99.0
    blocks = blocks[blocks > blocks.mean() * 0.1]
    return float(-0.691 + 10 * np.log10(blocks.mean()))


def true_peaks(x):
    """Each sample's peak, between samples too."""
    n = len(x)
    spectrum = np.fft.rfft(x, axis=0)
    fine = np.fft.irfft(np.r_[spectrum, np.zeros((2 * n + 1 - len(spectrum), x.shape[1]))], 4 * n, axis=0) * 4
    return np.abs(fine).max(axis=1).reshape(n, 4).max(axis=1)


BARK = np.array([0, 100, 200, 300, 400, 510, 630, 770, 920, 1080, 1270, 1480, 1720, 2000, 2320,
                 2700, 3150, 3700, 4400, 5300, 6400, 7700, 9500, 12000, 15500])


def abrasion(x):
    """How hard it is on the ear, its loudness taken out.

    presence, harsh   dB of 2-5 and 5-10 kHz against the whole over 60 Hz
    sharpness         loudness-weighted height in the ear's bands (about acum)
    roughness         how deep the bands above 1 kHz flutter 30 to 150 times a
                      second, 0 to 1
    crest30_db        peak against level in the first 30 ms
    bright_ms         how long 2-10 kHz stays within 20 dB of the loudest moment
    """
    x = x[silence(x, db(np.abs(x).max()) - 45):]
    x = x * 10 ** ((-20 - lufs(x)) / 20)
    power, f = frames(x)
    total = power.sum(axis=0)
    share = lambda a, b: float(10 * np.log10(total[(f >= a) & (f < b)].sum() / total[f >= 60].sum() + 1e-9))
    bands = np.stack([power[:, (f >= a) & (f < b)].sum(axis=1) for a, b in zip(BARK, BARK[1:])], axis=1)
    felt = (bands / bands.sum(axis=1).max() * 1e6) ** 0.23  # its loudest frame 60 dB over hearing
    felt = np.maximum(felt - 1, 0)
    z = np.arange(24) + 0.5
    weight = np.where(z < 15.8, 1, 0.15 * np.exp(0.42 * (z - 15.8)) + 0.85)
    sharp = 0.11 * (felt * weight * z).sum() / max(felt.sum(), 1e-9)
    m, n = x.mean(axis=1), len(x)
    spectrum, fine = np.fft.rfft(m), np.fft.rfftfreq(n, 1 / RATE)
    rough = loud = 0.0
    for a, b in zip(BARK[9:22], BARK[10:23]):
        half = np.zeros(n, complex)
        inside = np.where((fine >= a) & (fine < b))[0]
        half[inside] = 2 * spectrum[inside]
        level = np.abs(np.fft.ifft(half))
        slow = np.fft.rfft(level)
        slow[(fine < 30) | (fine > 150)] = 0
        flutter = np.sqrt((np.fft.irfft(slow, n) ** 2).mean()) / (np.sqrt((level ** 2).mean()) + 1e-12)
        of = np.sqrt((level ** 2).mean()) ** 0.5
        rough, loud = rough + flutter * of, loud + of
    first = x[:int(0.03 * RATE)]
    bright = power[:, (f >= 2000) & (f < 10000)].sum(axis=1) > power.sum(axis=1).max() * 0.01
    return {'presence_db': round(share(2000, 5000), 1), 'harsh_db': round(share(5000, 10000), 1),
            'sharpness': round(float(sharp), 2), 'roughness': round(float(rough / max(loud, 1e-9)), 3),
            'crest30_db': round(db(np.abs(first).max()) - db(np.sqrt((first ** 2).mean())), 1),
            'bright_ms': round(int(bright.sum()) * 512 / RATE * 1000)}


def held_tone(x):
    """The steadiest pitch from 250 to 3500 Hz, as a flute or whistle has one:
    `ms` it stands 13 dB or more out of its surroundings while moving less
    than a third of a semitone a step, its `hz`, how far it stands out (`over_db`), its
    share of that band's energy, how many `harmonics` stand with it, and its
    `level_db` against the whole sound. A
    knock on wood rings under about 80 ms; a wind instrument goes on."""
    n, hop = 4096, 512
    m = x.mean(axis=1)
    m = np.r_[np.zeros(n // 2), m, np.zeros(n)]
    f, window = np.fft.rfftfreq(n, 1 / RATE), np.hanning(n)
    power = np.array([np.abs(np.fft.rfft(m[a:a + n] * window)) ** 2 for a in range(0, len(m) - n, hop)]) + 1e-12
    band = np.where((f >= 250) & (f <= 3500))[0]
    live = power[:, band].sum(axis=1)
    live = live > live.max() * 1e-3
    spans = [(int(i / 1.19), int(i * 1.19) + 2) for i in range(len(f) + 1)]

    def over(row, i):
        a, b = spans[i]
        around = np.r_[row[a:max(a + 1, i - 3)], row[i + 4:b]]
        return 10 * np.log10(row[i] / np.median(around)) if len(around) else 0.0
    tracks, open_ = [], []
    for t in np.where(live)[0]:
        row = power[t]
        tops = [i for i in band if row[i] >= row[i - 1] and row[i] > row[i + 1]
                and row[i] > row[band].max() * 0.03 and over(row, i) >= 13]
        going = []
        for i in tops:
            # to a fraction of a step, so that a slow slide is followed
            a, b, c = np.log(row[i - 1:i + 2])
            pitch = i + 0.5 * (a - c) / (a - 2 * b + c - 1e-12)
            near = [k for k in open_ if t - k[-1][0] <= 2 and abs(k[-1][1] / pitch - 1) < 0.02]
            track = max(near, key=len) if near else []
            if not near:
                tracks.append(track)
            track.append((t, pitch, over(row, i), row[i - 2:i + 3].sum() / row[band].sum(), i))
            going.append(track)
        open_ = going + [k for k in open_ if k not in going and t - k[-1][0] <= 2]
    if not tracks:
        return {'ms': 0, 'hz': 0, 'over_db': 0.0, 'share': 0.0, 'harmonics': 0,
                'level_db': -99.0}
    best = max(tracks, key=lambda k: (k[-1][0] - k[0][0]) * np.mean([p[3] for p in k]) ** 0.5)
    middle = best[len(best) // 2]
    row = power[middle[0]]
    also = sum(max(over(row, j) for j in range(round(middle[1] * h) - 2, round(middle[1] * h) + 3)) > 10
               for h in range(2, 6) if middle[1] * h * 1.19 < len(f) - 4)
    # The window itself is 93 ms long: half of it is no more than its blur.
    return {'ms': max(0, round((best[-1][0] - best[0][0]) * hop / RATE * 1000 - 30)),
            'hz': round(middle[1] * RATE / n), 'over_db': round(float(np.mean([p[2] for p in best])), 1),
            'share': round(float(np.mean([p[3] for p in best])), 2), 'harmonics': int(also),
            'level_db': round(float(10 * np.log10(sum(power[p[0], p[4] - 2:p[4] + 3].sum() for p in best) / power.sum())), 1)}


def bright_together(layers):
    """Share of the sounding time in which two layers or more are bright at
    once: each within 12 dB of the brightest moment over 2 kHz."""
    levels = []
    for x in layers:
        power, f = frames(x)
        levels.append(power[:, (f >= 2000) & (f < 10000)].sum(axis=1))
    levels = np.array(levels)
    bright = levels > levels.sum(axis=0).max() * 10 ** -1.2
    live = sum(frames(x)[0].sum(axis=1) for x in layers)
    live = live > live.max() * 1e-3
    return round(float((bright.sum(axis=0) >= 2)[live].mean()), 2)


def analyze(x):
    lead = silence(x)
    body = x[lead:] if lead < len(x) else x
    power, f = frames(body)
    total = power.sum(axis=0) + 1e-15
    share = lambda a, b: round(float(total[(f >= a) & (f < b)].sum() / total.sum()), 3)
    strength, attack = onset(body)
    quiet = lead == len(x)
    return {
        'duration_ms': round(len(x) / RATE * 1000), 'leading_silence_ms': round(lead / RATE * 1000, 1),
        'peak_dbfs': round(db(np.abs(x).max()), 1), 'true_peak_db': round(db(true_peaks(x).max()), 2),
        'rms_dbfs': round(db(np.sqrt((body ** 2).mean())), 1), 'lufs': round(lufs(x), 1),
        'onset_strength': round(strength, 2), 'attack_ms': round(attack),
        'spectral_centroid_hz': round(float((total * f).sum() / total.sum())),
        'band_energy': {'low': share(0, 200), 'mid': share(200, 2000), 'high': share(2000, 30000)},
        'abrasion': None if quiet else abrasion(x), 'held_tone': None if quiet else held_tone(x),
    }


def layer_gates(t, slot=None):
    """The skill's gates for one layer: what it misses."""
    tests = {
        'peak_dbfs': -24 <= t['peak_dbfs'] <= -0.5, 'rms_dbfs': t['rms_dbfs'] >= -38,
    }
    tests['held_tone'] = not windy(t)
    if slot == 'transient':
        tests |= {'onset_strength': t['onset_strength'] >= 0.65, 'attack_ms': t['attack_ms'] <= 35}
    if slot == 'sub':
        tests |= {'band_energy.low': t['band_energy']['low'] >= 0.5,
                  'spectral_centroid_hz': t['spectral_centroid_hz'] <= 350}
    if slot == 'tail':
        tests |= {'duration_ms': t['duration_ms'] >= 350, 'spectral_centroid_hz': t['spectral_centroid_hz'] >= 1200}
    return [name for name, passed in tests.items() if not passed]


def windy(t):
    """A steady pitch as a wind instrument's: long, and far out of the rest."""
    tone = t.get('held_tone')
    return bool(tone) and tone['ms'] >= 80 and tone['over_db'] >= 19 and tone['share'] >= 0.1 and tone['level_db'] >= -30


def mix_gates(t, kind='hit', heavy=False):
    """The skill's gates for a finished mix. A `cast` follows its cast time
    and may begin softly (NOTE.md)."""
    low, high = (-12, -10) if heavy else (-16, -12)
    tests = {'peak_dbfs': -1.5 <= t['true_peak_db'] <= -0.8, 'lufs': low - 0.05 <= t['lufs'] <= high + 0.05}
    tests['held_tone'] = not windy(t)
    if kind != 'cast':
        tests |= {'leading_silence_ms': t['leading_silence_ms'] <= 15, 'duration_ms': t['duration_ms'] <= 1800}
    return [name for name, passed in tests.items() if not passed]


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('file', type=Path)
    parser.add_argument('--slot', choices=('transient', 'body', 'sub', 'tail'))
    parser.add_argument('--kind', choices=('hit', 'cast'))
    parser.add_argument('--heavy', action='store_true')
    args = parser.parse_args()
    found = analyze(load(args.file))
    if args.slot:
        found['failed'] = layer_gates(found, args.slot)
    elif args.kind:
        found['failed'] = mix_gates(found, args.kind, args.heavy)
    print(json.dumps(found))
    sys.exit(bool(found.get('failed')))


if __name__ == '__main__':
    main()
