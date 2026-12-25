#!/usr/bin/env python3
"""The interface's sounds, from prompts to the game (ADR 0197).

    R="uv run --no-project --with numpy==2.2.6 --with soundfile==0.14.0 python"
    $R scripts/audio/ui_sounds.py generate [NAME...]
    $R scripts/audio/ui_sounds.py measure  [NAME...]
    $R scripts/audio/ui_sounds.py choose   NAME=TAKE...
    $R scripts/audio/ui_sounds.py apply
    $R scripts/audio/ui_sounds.py page OUT.html

The plan (prompts, lengths, loudness, the credit budget), the takes, what they
cost and the choices are private: `$PITBORN_TAKES/ui/` (default
~/dev/pitborn-gen/audio/ui). `generate` is the only step that spends; it never
makes a take that exists and stops before the budget could be passed. `apply`
trims, fades and matches the chosen takes, writes them to the private folder
(`audio/ui/NAME.ogg`) and their length and gain into assets/data/ui-sounds.json.
`page` makes one HTML file with every take, as the game would play it.
"""
import base64
import html
import io
import json
import sys
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
import soundfile as sf

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import sound_taste as taste  # noqa: E402
from pack_sounds import private_folder  # noqa: E402
from prepare_sounds import COMPRESSION, RATE, digest  # noqa: E402
from spell_sounds import (CREDITS_A_SECOND, MODEL, MOST_TEXT, TAKES, Refused, api_key, ask,  # noqa: E402
                          load)

DATA = HERE.parents[1] / 'assets/data/ui-sounds.json'
FOLDER = TAKES / 'ui'
LOG = FOLDER / 'credits.jsonl'
CHOICES = FOLDER / 'choices.json'
# A file's peak, and the highest gain a sound may get: spells end under a
# ceiling of 0.132 (assets/data/sounds.toml), and the interface stays below.
PEAK = 0.9
MOST_GAIN = 0.11
# `loud` is on the scale of spell_sounds.WEIGHTS (a small spell is -27.5),
# which the game's curve then brings down by this much (drive x ceiling).
CURVE = 1.1 * 0.132
LEAD = int(0.004 * RATE)


def plan():
    return tomllib.loads((FOLDER / 'plan.toml').read_text())


def choices():
    return json.loads(CHOICES.read_text()) if CHOICES.exists() else {}


def take(name, version):
    return FOLDER / f'{name}-{version}.mp3'


def spent():
    return sum(json.loads(row)['credits'] for row in LOG.read_text().splitlines()) if LOG.exists() else 0


def generate(names):
    data = plan()
    jobs = [(name, version, part['seconds'], text + data['style'])
            for name, part in data['sounds'].items() if not names or name in names
            for version, text in enumerate(part['prompts'], 1) if not take(name, version).exists()]
    if any(len(text) > MOST_TEXT for *_, text in jobs):
        raise SystemExit(f'a prompt is over {MOST_TEXT} characters')
    need = sum(seconds for _, _, seconds, _ in jobs) * CREDITS_A_SECOND
    print(f'{len(jobs)} takes, at most {need:.0f} credits; {spent()} of {data["budget"]} spent')
    if spent() + need > data['budget']:
        raise SystemExit('over the budget: nothing made')
    key = api_key() if jobs else ''

    def log(name, version, seconds, credits, text, **more):
        with LOG.open('a') as out:
            out.write(json.dumps({'take': f'{name}-{version}', 'seconds': seconds, 'credits': credits,
                                  'model': MODEL, 'text': text,
                                  'at': time.strftime('%Y-%m-%d %H:%M'), **more}) + '\n')

    def one(job):
        name, version, seconds, text = job
        most = round(seconds * CREDITS_A_SECOND)
        try:
            sound, cost = ask(key, text, seconds)
        except Refused as error:
            return f'REFUSED {name}-{version}: {error}'
        except Exception as error:  # it may have been made and charged
            log(name, version, seconds, most, text, lost=True)
            return f'LOST {name}-{version}: {error}'
        take(name, version).write_bytes(sound)
        log(name, version, seconds, cost or most, text)
        return f'{name}-{version} {seconds}s {cost}'

    with ThreadPoolExecutor(3) as pool:
        for line in pool.map(one, jobs):
            print(line, flush=True)
    print(f'spent in all: {spent()} of {data["budget"]}')


def trim(x, keep_ms):
    """The louder channel (a sum may cancel: some takes are wide), from just
    before the attack, at most `keep_ms`, faded out, at PEAK."""
    x = x[:, [int((x ** 2).sum(axis=0).argmax())]]
    level = np.abs(x).max(axis=1)
    start = max(0, int(np.argmax(level > 0.06 * level.max())) - LEAD)
    x = x[start:]
    x = x[:min(int(keep_ms / 1000 * RATE), taste.last(x) + int(0.03 * RATE))].copy()
    x[:LEAD] *= np.linspace(0, 1, LEAD)[:, None]
    fade = max(int(0.03 * RATE), len(x) // 3)
    x[-fade:] *= (np.cos(np.linspace(0, np.pi, fade))[:, None] + 1) / 2
    return x / np.abs(x).max() * PEAK


def ready(name, version, part):
    x = trim(load(take(name, version)), part['keep_ms'])
    return x, min(MOST_GAIN, CURVE * 10 ** ((part['loud'] - taste.loudness(x)) / 20))


def measure(names):
    judge = taste.Taste()
    for name, part in plan()['sounds'].items():
        if names and name not in names:
            continue
        for version in range(1, len(part['prompts']) + 1):
            if not take(name, version).exists():
                continue
            x, gain = ready(name, version, part)
            m = taste.measure(x)
            chosen = '*' if choices().get(name) == version else ' '
            print(f'{chosen}{name:15}{version} {judge.score(m):+5.2f} {len(x) / RATE * 1000:5.0f}ms '
                  f'attack {m["attack"]:4.0f} centre {m["centre"]:5.0f} high {m["high"]:.2f} low {m["low"]:.2f} '
                  f'flat {m["flat"]:.2f} tone {m["tone"]:.2f} ring {taste.rings(x)[0]:.2f} mid {m["mid"]:4.0f} '
                  f'crest {m["crest"]:4.1f} gain {gain:.3f} {"+".join(taste.faults(x))}')


def choose(picks):
    kept, sounds = choices(), plan()['sounds']
    for pick in picks:
        name, version = pick.split('=')
        if name not in sounds or not take(name, int(version)).exists():
            raise SystemExit(f'{pick}: no such take')
        kept[name] = int(version)
    CHOICES.write_text(json.dumps(kept, indent=1) + '\n')


def written(data):
    """The data file's text: one line for each event and each sound."""
    def table(rows):
        return '{\n' + ',\n'.join(f'    {json.dumps(k)}: {json.dumps(v)}' for k, v in rows.items()) + '\n  }'
    return '{\n' + ',\n'.join(f'  {json.dumps(k)}: {table(v) if isinstance(v, dict) else json.dumps(v)}'
                              for k, v in data.items()) + '\n}\n'


def apply():
    data, kept, sounds = json.loads(DATA.read_text()), choices(), plan()['sounds']
    missing = [name for name in sounds if name not in kept]
    if missing:
        raise SystemExit(f'not chosen: {", ".join(missing)}')
    out = private_folder() / 'audio/ui'
    if any((parent / '.git').exists() for parent in out.parents):
        raise SystemExit(f'{out} is in a Git checkout')
    out.mkdir(parents=True, exist_ok=True)
    made = {}
    for name, part in sounds.items():
        x, gain = ready(name, kept[name], part)
        path = out / f'{name}.ogg'
        sf.write(path, x, RATE, format='OGG', subtype='VORBIS', compression_level=COMPRESSION)
        data['sounds'][name] = {'length_ms': round(len(x) / RATE * 1000), 'gain': round(gain, 4)}
        made[name] = {'take': take(name, kept[name]).name, 'take_sha256': digest(take(name, kept[name])),
                      'sha256': digest(path), 'length_ms': data['sounds'][name]['length_ms']}
    data['sounds'] = {name: data['sounds'][name] for name in sounds}
    DATA.write_text(written(data))
    (out / 'provenance.json').write_text(json.dumps(made, indent=1) + '\n')
    print(f'{len(made)} sounds in {out}, {sum(p.stat().st_size for p in out.glob("*.ogg")):,} bytes')


def page(out):
    """Every take at the level the game gives it, raised alike for listening."""
    kept, rows, number = choices(), [], 0
    said = plan()
    for name, part in said['sounds'].items():
        cells = []
        for version, text in enumerate(part['prompts'], 1):
            number += 1
            if not take(name, version).exists():
                continue
            x, gain = ready(name, version, part)
            data = io.BytesIO()
            sf.write(data, x * gain / MOST_GAIN * 0.9, RATE, format='OGG', subtype='VORBIS',
                     compression_level=COMPRESSION)
            url = base64.b64encode(data.getvalue()).decode()
            picked = kept.get(name) == version
            cells.append(f'<button class="take{" picked" if picked else ""}" title="{name}={version}: {html.escape(text)}" '
                         f'data-src="data:audio/ogg;base64,{url}"><b>{number}</b> '
                         f'{"In the game" if picked else "Alternative"} <small>{len(x) / RATE:.2f} s</small></button>')
        rows.append(f'<tr><th>{html.escape(part.get("event", name.replace("-", " ").capitalize()))}</th>'
                    f'<td>{"".join(cells)}</td></tr>')
    Path(out).write_text(PAGE.replace('ROWS', '\n'.join(rows)))
    print(f'{out}: {number} takes')


PAGE = '''<!doctype html><html lang="en"><meta charset="utf-8"><title>Interface sounds</title>
<style>
body{background:#101216;color:#d8d4c8;font:16px/1.4 system-ui;margin:2rem auto;max-width:60rem;padding:0 1rem}
h1{font-size:1.4rem}th{text-align:left;padding:.4rem 1.5rem .4rem 0;font-weight:500;white-space:nowrap}
td{display:flex;flex-wrap:wrap;gap:.5rem;padding:.3rem 0}
button{background:#1b1e24;color:inherit;border:1px solid #3a3f49;padding:.45rem .8rem;font:inherit;cursor:pointer}
button.picked{border-color:#c9a54a}button.on{background:#3a3420}small{opacity:.6}
label{display:block;margin:1rem 0}
</style>
<h1>Interface sounds</h1>
<p>Gold border: the take in the game. Name any you want changed by its number. Levels between events are as in the game.</p>
<label>Volume <input id="v" type="range" min="0" max="1" step="0.01" value="0.4"></label>
<table>ROWS</table>
<script>
let now;
for (const b of document.querySelectorAll('.take')) b.onclick = () => {
  now?.pause(); document.querySelector('.on')?.classList.remove('on');
  now = new Audio(b.dataset.src); now.volume = document.getElementById('v').value;
  b.classList.add('on'); now.onended = () => b.classList.remove('on'); now.play();
};
</script></html>
'''


def main():
    step, names = sys.argv[1] if len(sys.argv) > 1 else '', sys.argv[2:]
    steps = {'generate': generate, 'measure': measure, 'choose': choose}
    if step in steps:
        steps[step](names)
    elif step == 'apply':
        apply()
    elif step == 'page' and len(names) == 1:
        page(names[0])
    else:
        raise SystemExit(__doc__)


if __name__ == '__main__':
    main()
