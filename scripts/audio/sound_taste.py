"""How a generated take measures against the user's own picks (ADR 0135).

An agent cannot hear a take. It can measure one, and the user has judged 168
of them: `taste.json` holds ten numbers for each and the verdict ("picked",
"passed over" for another version, or "rejected" with its whole round). What
the user picks is darker and softer: energy low, little above 4 kHz, few
spikes. `Taste.score` is a linear discriminant of the ten numbers.

How far to trust it (each spell scored by a fit that never saw it): a picked
take outscores one from a rejected round 85 times in 100, but among three
versions it names the user's own choice only 12 times in 22 (guessing: 7).
So it is a gate against bad batches and a tie-break, not an ear.
"""
import json
from pathlib import Path

import numpy as np

RATE = 44100
TASTE = Path(__file__).with_name('taste.json')
FEATURES = ('attack', 'centre', 'high', 'low', 'flat', 'rough', 'crest', 'tone', 'mid', 'tail')
# Scores under this are a batch to prompt again: it keeps eight picked takes in
# ten and turns away seven rejected ones in ten (`python sound_taste.py`).
FLOOR = -0.5


def onset(x):
    """The first sample over a tenth of the peak."""
    level = np.abs(x).max(axis=1)
    return int(np.argmax(level > 0.1 * level.max()))


def last(x):
    """Where the sound has sunk under 3% of its peak for good."""
    level = np.abs(x).max(axis=1)
    return len(level) - int(np.argmax(level[::-1] > 0.03 * level.max()))


def tone(x):
    """Share of 600-8000 Hz held by its six strongest narrow peaks 30-500 ms
    after the attack, and that band's level against the whole (dB)."""
    s = x.mean(axis=1)[onset(x):][int(0.03 * RATE):RATE // 2]
    if len(s) < 256:
        return 0.0, -99.0
    n = 32768
    p = np.abs(np.fft.rfft(s * np.hanning(len(s)), n)) ** 2 + 1e-15
    f = np.fft.rfftfreq(n, 1 / RATE)
    band = (f > 600) & (f < 8000)
    q, fr = p[band], f[band]
    rest, top = q.copy(), 0.0
    for _ in range(6):
        near = abs(fr - fr[rest.argmax()]) < 20
        top += rest[near].sum()
        rest[near] = 0
    return float(top / q.sum()), float(10 * np.log10(q.sum() / p.sum()))


def rings(x):
    """The strongest steady pitch: its share of the energy from 250 to
    8000 Hz, and for how many 23 ms frames it holds. The clang test."""
    m = x.mean(axis=1)[onset(x) + int(0.02 * RATE):]
    n, hop = 4096, 1024
    f, window = np.fft.rfftfreq(n, 1 / RATE), np.hanning(n)
    if len(m) < n + 3 * hop:
        m = np.pad(m, (0, n + 3 * hop - len(m)))
    band = np.where((f > 250) & (f < 8000))[0]
    held, total = {}, 1e-15
    for a in range(0, len(m) - n, hop):
        p = np.abs(np.fft.rfft(m[a:a + n] * window)) ** 2
        total += p[band].sum()
        for i in band:
            if p[i] < p[i - 1] or p[i] < p[i + 1]:
                continue
            low, high = int(i / 1.15), int(i * 1.15) + 1
            side = np.r_[p[low:max(low + 1, i - 4)], p[i + 5:max(i + 6, high)]]
            if 10 * np.log10(p[i] / (side.mean() + 1e-15) + 1e-15) > 12:
                held.setdefault(round(np.log2(f[i] / 250) * 24), []).append(p[i - 2:i + 3].sum())
    best = max(((sum(v) + sum(held.get(k + 1, [])), len(v) + len(held.get(k + 1, [])))
                for k, v in held.items()), default=(0, 0))
    return float(best[0] / total), best[1]


def measure(x):
    """The ten numbers `taste.json` holds."""
    o, m = onset(x), x.mean(axis=1)
    level = np.sqrt((m[:len(m) // 441 * 441].reshape(-1, 441) ** 2).mean(axis=1)) + 1e-9
    n, window = 2048, np.hanning(2048)
    if len(m) < o + n + 1:
        m = np.pad(m, (0, o + n + 1 - len(m)))
    frames = np.array([np.abs(np.fft.rfft(m[a:a + n] * window)) ** 2
                       for a in range(o, len(m) - n, n // 2)])
    frames = frames[frames.sum(axis=1) > frames.sum(axis=1).max() * 1e-3]
    f, s = np.fft.rfftfreq(n, 1 / RATE), frames.sum(axis=0)
    band = (f > 200) & (f < 8000)
    live = level > level.max() * 0.05
    steps = np.abs(np.diff(20 * np.log10(level)))[live[1:] & live[:-1]]
    peaks, mid = tone(x)
    return {
        'attack': max(0.0, level.argmax() * 10 - o / RATE * 1000),
        'centre': float((s * f).sum() / s.sum()),
        'high': float(s[f > 4000].sum() / s.sum()),
        'low': float(s[f < 200].sum() / s.sum()),
        'flat': float(np.median([np.exp(np.log(p[band] + 1e-15).mean()) / (p[band].mean() + 1e-15)
                                 for p in frames])),
        'rough': float(steps.mean()) if len(steps) else 0.0,
        'crest': float(20 * np.log10(np.abs(x).max() / np.sqrt((x[o:] ** 2).mean()))),
        'tone': peaks, 'mid': mid, 'tail': (last(x) - o) / RATE,
    }


# How far the middle band may lie under the rest (dB). The lowest take the
# user picked is at -45, three in four of them above -20.
THIN = -42


def faults(x, soft=False):
    """What is plainly broken, whatever the taste. `soft`: a swell or a
    charge, which may rise slowly."""
    found, peak = [], np.abs(x).max()
    if peak < 0.02:
        return ['silent']
    if (np.abs(x) > 0.999).sum() > 40:
        found.append('clips')
    o = onset(x)
    level = np.abs(x).max(axis=1)
    if not soft and (o > 0.25 * RATE or level[o:o + int(0.2 * RATE)].max() < 0.25 * peak):
        found.append('late')
    if (last(x) - o) / RATE < 0.04:
        found.append('tick')
    if last(x) / len(x) > 0.995 and level[-441:].max() > 0.25 * peak:
        found.append('cut')
    share, frames = rings(x)
    _, mid = tone(x)
    # A low hum is liked; a pitch that stands out of the middle band rings.
    if frames >= 8 and share > 0.5 and mid > -10:
        found.append('rings')
    # Only a bass, which small speakers drop.
    if mid < THIN:
        found.append('thin')
    return found


def loudness(x):
    """The loudest 400 ms after a rough K weighting (dB)."""
    n = len(x) + RATE // 2
    f = np.fft.rfftfreq(n, 1 / RATE)
    weight = (f / 60) ** 2 / (1 + (f / 60) ** 2)
    weight = weight * (1 + 0.585 * (f / 1650) ** 2 / (1 + (f / 1650) ** 2))
    y = np.fft.irfft(np.fft.rfft(x, n, axis=0) * weight[:, None], n, axis=0)
    power = np.r_[0, np.cumsum((y ** 2).mean(axis=1))]
    k = int(0.4 * RATE)
    return float(10 * np.log10(((power[k:] - power[:-k]) / k).max() + 1e-12))


def vector(m):
    return np.array([np.log1p(m['attack']), np.log(m['centre'] + 1), m['high'], m['low'], m['flat'],
                     m['rough'], m['crest'], m['tone'], m['mid'], np.log(m['tail'] + 0.05)])


class Taste:
    """The discriminant of the user's verdicts so far; 0 is halfway between
    what was picked and what was not, in the spread of the picked."""

    def __init__(self, takes=None):
        takes = json.loads(TASTE.read_text())['takes'] if takes is None else takes
        rows = np.array([vector(t) for t in takes])
        self.mean, self.spread = rows.mean(axis=0), rows.std(axis=0) + 1e-9
        rows = (rows - self.mean) / self.spread
        good = np.array([t['verdict'] == 'picked' for t in takes])
        a, b = rows[good], rows[~good]
        # Strongly shrunk: some forty picks cannot pin down ten numbers.
        cov = (np.cov(a.T) + np.cov(b.T)) / 2 + 3 * np.eye(len(FEATURES))
        self.weights = np.linalg.solve(cov, a.mean(axis=0) - b.mean(axis=0))
        self.middle = self.weights @ (a.mean(axis=0) + b.mean(axis=0)) / 2
        self.unit = (a @ self.weights).std()

    def score(self, measured):
        z = (vector(measured) - self.mean) / self.spread
        return float((z @ self.weights - self.middle) / self.unit)


def held_out(takes):
    """Every take's score by a fit that never saw its spell."""
    spells = {t['take'].split('/')[0] for t in takes}
    fits = {s: Taste([t for t in takes if t['take'].split('/')[0] != s]) for s in spells}
    return {t['take']: fits[t['take'].split('/')[0]].score(t) for t in takes}


def report():
    takes = json.loads(TASTE.read_text())['takes']
    scores = held_out(takes)
    by = {v: [scores[t['take']] for t in takes if t['verdict'] == v]
          for v in ('picked', 'passed over', 'rejected')}
    for verdict, found in by.items():
        print(f'{verdict:12} {len(found):4} takes, median {np.median(found):+.2f}, '
              f'{np.mean(np.array(found) >= FLOOR):.0%} at or over the floor {FLOOR}')
    wins = np.mean([a > b for a in by['picked'] for b in by['rejected']])
    print(f'a picked take outscores a rejected one {wins:.0%} of the time')
    rounds = {}
    for t in takes:
        spell, name = t['take'].split('/')
        version = int(name.rsplit('-', 1)[1])
        rounds.setdefault((spell, (version - 1) // 3), {}).setdefault(version, []).append(t)
    tried = right = 0
    for versions in rounds.values():
        chosen = {v for v, ts in versions.items() if all(t['verdict'] == 'picked' for t in ts)}
        if len(versions) == 3 and chosen:
            best = max(versions, key=lambda v: np.mean([scores[t['take']] for t in versions[v]]))
            tried, right = tried + 1, right + (best in chosen)
    print(f'of three versions it names the one the user picked {right} times in {tried} '
          f'(guessing: {tried / 3:.0f})')


if __name__ == '__main__':
    report()
