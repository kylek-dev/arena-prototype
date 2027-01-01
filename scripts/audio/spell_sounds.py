#!/usr/bin/env python3
"""A class's spell sounds, from prompts to the game, with no one picking.

    R="uv run --no-project --with numpy==2.2.6 --with soundfile==0.14.0 python"
    $R scripts/audio/spell_sounds.py check    CLASS
    $R scripts/audio/spell_sounds.py generate CLASS [SPELL...]
    $R scripts/audio/spell_sounds.py retake   CLASS SPELL/PART-N:REASON...
    $R scripts/audio/spell_sounds.py choose   CLASS [SPELL=VERSION...]
    $R scripts/audio/spell_sounds.py mix      CLASS --films DIR --out DIR [--all] [SPELL...]
    $R scripts/audio/spell_sounds.py apply    CLASS [SPELL...]

A plan's `[swing.hit]` is the class's weapon connecting (its auto attack, ADR
0099), named `<class>_swing` here: its three versions are variations of one
sound, and the game takes turns with every one `choose` finds whole
(`CLASS_swing=13` takes versions 1 and 3). A weapon is a real thing hitting
another, so its prompts get the style of a recording, not of a spell. A spell's
part with `physical = true` (a stab, a cut, a blow) gets one too.

CLASS names the plan `scripts/audio/plans/CLASS.toml` (prompts, weights and
the class's credit budget; the spell-sounds skill says how to write one).

`generate` is the only step that spends: it never makes a take that exists,
logs each with its cost, and stops before the budget could be passed. `choose`
measures every version and takes the best (sound_taste.py: a gate, not an
ear); SPELL=VERSION overrules it: the user's own pick,
or with --by agent one made to keep the class from sounding all alike. `mix` lays the
chosen version (or with --all every version) under the spell's film, so it can
be watched. `apply` writes the choices into recipes.toml and sounds.toml,
makes the game's files in the private folder and records where they came from.

Takes, logs and choices live in `$PITBORN_TAKES` (default
~/dev/pitborn-gen/audio), never in a repository: ADR 0135.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
import tomllib
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
import soundfile as sf

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import sound_taste as taste  # noqa: E402
from pack_sounds import private_folder  # noqa: E402
from prepare_sounds import RATE, make  # noqa: E402

TAKES = Path(os.environ.get('PITBORN_TAKES', '~/dev/pitborn-gen/audio')).expanduser()
KEY_FILE = Path('~/.config/pitborn/elevenlabs.env').expanduser()
MODEL, FORMAT = 'eleven_text_to_sound_v3', 'mp3_44100_192'
# What a second of sound cost at most in December 2026 (11 to 13 credits).
CREDITS_A_SECOND = 13
# The service refuses a longer text (2026-12-18), corrections included.
MOST_TEXT = 450
VERSIONS = (1, 2, 3)
FPS = 30
# Added to a spell's prompt: the wording behind Repulse Seam and the shadow
# spells the user picked (ADR 0135, amended 2026-12-19: magic keeps a real layer).
MAGIC = (' Dark fantasy spell, half magic and half real material, punchy immediate attack, cinematic, dry, '
         'close. Not metallic, no clang, no bell, no ringing, no music, no voice.')
# The same for a part that swells (SOFT) and must not start with a blow.
SWELL = (' Dark fantasy spell gathering, half magic and half real material, grows without a break to its '
         'height at the very end, dry, close. No blow, no metal, no bell, no ringing, no music, no voice.')
# A part marked `physical = true`: an ability done with a blade or a body.
# Short steel is wanted there, a long ring is not.
PHYSICAL = (' Realistic recorded foley, one single event, close and dry, starts immediately at full force. '
            'No long metallic ringing, no voice, no music, no echo.')
# A weapon hit's, in its place: the user turned a magical one down as "not real
# enough" and took this one at once (2026-12-18).
REAL = (' Realistic recorded foley, close and dry, one single hit that starts immediately. '
        'No music, no voice, no ringing metal clang, no room echo.')
# Why a take is made again, and what its prompt then says too.
REASONS = {
    'again': '',
    'harsh': ' Much darker and softer, as if heard through a thick curtain.',
    'rings': ' Breathy and unpitched, no tone, no whistle.',
    'late': ' The loudest moment is the very first instant.',
    'sharp': ' It swells in softly, with no click and no sharp start.',
    'tick': ' Audible body and a short tail, not a single tick.',
    'thin': ' Clear airy middle body that small speakers can play, not only deep bass.',
    'cut': ' It fades to complete silence well before the end.',
}
REASONS |= {'silent': REASONS['tick'], 'clips': REASONS['harsh']}
# How much a moment weighs: loudness (dB, sound_taste.loudness), near and far
# (metres), priority, voices and pitch. From the Riftcaller's approved kit.
WEIGHTS = {
    'faint': (-30.0, 6, 25, 10, 2, 0.04),
    'small': (-27.5, 8, 40, 20, 3, 0.05),
    'medium': (-22.0, 10, 55, 35, 3, 0.04),
    'heavy': (-19.5, 12, 65, 50, 3, 0.03),
    'finisher': (-16.5, 14, 80, 55, 3, 0.02),
}
# The cues of sounds.toml a part may be named after. Swells may rise slowly.
CUES = ('charge', 'release', 'flight', 'hit', 'aftermath', 'leave', 'arrive',
        'aura_start', 'aura_end', 'ground_open', 'ground_end',
        'stance_off', 'toll', 'echo', 'wall_rise', 'wall_break', 'wall_crumble')
SOFT = ('charge', 'aura_start', 'ground_open')
PEAK = 1.15


def stem(spell):
    return spell.replace('_', '-')


class Plan:
    def __init__(self, name):
        path = HERE / 'plans' / f'{name}.toml'
        if not path.exists():
            raise SystemExit(f'no plan {path}')
        data = tomllib.loads(path.read_text())
        self.name, self.budget, self.spells = name, data.get('budget', 0), data.get('spells', {})
        kit = tomllib.loads((ROOT / f'assets/data/classes/{name}.toml').read_text())
        self.kit = {a['id']: a for a in kit['abilities']}
        if 'swing' in data:
            self.spells[self.swing] = data['swing']
            if kit['auto_attack']['weapon'] != 'none':
                self.kit[self.swing] = {'passive': True}
        wrong = self.wrong()
        if wrong:
            raise SystemExit(f'{path}:\n  ' + '\n  '.join(wrong))

    @property
    def swing(self):
        return f'{self.name}_swing'

    def wrong(self):
        found = []
        if not isinstance(self.budget, int) or self.budget <= 0:
            found.append('budget: the credits the user agreed to for this class')
        for spell, parts in self.spells.items():
            if spell not in self.kit:
                found.append(f'{spell}: not an ability of {self.name}')
                continue
            for cue, part in self.parts(spell):
                where = f'{spell}.{cue}'
                cues = ('hit',) if spell == self.swing else CUES
                if cue not in cues:
                    found.append(f'{where}: a part is one of {", ".join(cues)}')
                if len(part.get('prompts', [])) != len(VERSIONS):
                    found.append(f'{where}: needs {len(VERSIONS)} prompts')
                if part.get('weight') not in WEIGHTS:
                    found.append(f'{where}: weight is one of {", ".join(WEIGHTS)}')
                if not 0.5 <= part.get('seconds', 0) <= 6:
                    found.append(f'{where}: seconds 0.5 to 6')
                if not isinstance(part.get('physical', False), bool):
                    found.append(f'{where}: physical is true or false')
                if cue == 'charge' and part.get('seconds', 0) * 1000 < self.kit[spell].get('cast_time_ms', 0):
                    found.append(f'{where}: shorter than the cast')
            if not self.parts(spell):
                found.append(f'{spell}: no parts')
        return found

    def parts(self, spell):
        return [(k, v) for k, v in self.spells[spell].items() if isinstance(v, dict)]

    def chosen_names(self, names):
        unknown = [n for n in names if n not in self.spells]
        if unknown:
            raise SystemExit(f'not in the plan: {", ".join(unknown)}')
        return names or list(self.spells)

    # --- the class's own files beside the takes ---
    @property
    def log(self):
        return TAKES / f'{self.name}-credits.jsonl'

    def state(self):
        path = TAKES / f'{self.name}-choices.json'
        return json.loads(path.read_text()) if path.exists() else {'choices': {}, 'retakes': {}}

    def save(self, state):
        path = TAKES / f'{self.name}-choices.json'
        path.parent.mkdir(parents=True, exist_ok=True)
        path.with_suffix('.tmp').write_text(json.dumps(state, indent=1) + '\n')
        path.with_suffix('.tmp').replace(path)

    def spent(self):
        if not self.log.exists():
            return 0
        return sum(json.loads(line)['credits'] for line in self.log.read_text().splitlines())


def take(spell, cue, version):
    return TAKES / stem(spell) / f'{cue.replace("_", "-")}-{version}.mp3'


def load(path):
    x, rate = sf.read(path, always_2d=True)
    if rate != RATE:
        raise SystemExit(f'{path}: {rate} Hz, not {RATE}')
    return np.repeat(x, 2, axis=1) if x.shape[1] == 1 else x


def style(plan, spell, cue):
    if spell == plan.swing:
        return REAL
    if plan.spells[spell][cue].get('physical'):
        return PHYSICAL
    return SWELL if cue in SOFT else MAGIC


def prompt(plan, spell, cue, version):
    part = plan.spells[spell][cue]
    again = plan.state()['retakes'].get(f'{stem(spell)}/{cue}-{version}', [])
    return part['prompts'][version - 1].strip() + (
        ''.join(REASONS[r] for r in again) + style(plan, spell, cue))


def api_key():
    if os.environ.get('ELEVENLABS_API_KEY'):
        return os.environ['ELEVENLABS_API_KEY']
    found = re.search(r'ELEVENLABS_API_KEY=(.*)', KEY_FILE.read_text()) if KEY_FILE.exists() else None
    if not found:
        raise SystemExit(f'no ELEVENLABS_API_KEY in the environment or {KEY_FILE}')
    return found[1].strip().strip('\'"')


class Refused(RuntimeError):
    """The service said no: nothing was made or charged."""


def ask(key, text, seconds):
    """One take from the service: its MP3 and what it cost."""
    request = urllib.request.Request(
        f'https://api.elevenlabs.io/v1/sound-generation?output_format={FORMAT}',
        data=json.dumps({'text': text, 'model_id': MODEL, 'duration_seconds': seconds,
                         'prompt_influence': 0.5}).encode(),
        headers={'xi-api-key': key, 'Content-Type': 'application/json'})
    try:
        with urllib.request.urlopen(request, timeout=180) as answer:
            return answer.read(), int(answer.headers.get('character-cost') or 0)
    except urllib.error.HTTPError as error:
        raise Refused(f'{error.code} {error.read().decode()[:300]}'.replace(key, '[key]')) from None


def generate(plan, names, call=ask):
    jobs = [(s, cue, part['seconds'], v) for s in plan.chosen_names(names)
            for cue, part in plan.parts(s) for v in VERSIONS if not take(s, cue, v).exists()]
    long = [f'{stem(s)}/{cue}-{v}' for s, cue, _, v in jobs if len(prompt(plan, s, cue, v)) > MOST_TEXT]
    if long:
        raise SystemExit(f'over {MOST_TEXT} characters with the style and corrections: {", ".join(long)}')
    spent, need = plan.spent(), sum(seconds for _, _, seconds, _ in jobs) * CREDITS_A_SECOND
    print(f'{len(jobs)} takes, at most {need:.0f} credits; {spent} of {plan.budget} spent')
    if spent + need > plan.budget:
        raise SystemExit('over the budget: nothing made')
    if not jobs:
        return
    key = api_key() if call is ask else ''

    def one(job):
        spell, cue, seconds, version = job
        path = take(spell, cue, version)
        try:
            sound, cost = call(key, prompt(plan, spell, cue, version), seconds)
        except Exception as error:  # one lost take must not lose the others' log
            if not isinstance(error, Refused):  # it may have been made and charged
                with plan.log.open('a') as log:
                    log.write(json.dumps({'take': f'{path.parent.name}/{path.stem}', 'lost': True,
                                          'credits': round(seconds * CREDITS_A_SECOND),
                                          'at': time.strftime('%Y-%m-%d %H:%M')}) + '\n')
            return f'FAILED {path.parent.name}/{path.stem}: {error}'
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(sound)
        with plan.log.open('a') as log:
            # A cost the service does not name counts as the most it could be.
            log.write(json.dumps({'take': f'{path.parent.name}/{path.stem}', 'seconds': seconds,
                                  'credits': cost or round(seconds * CREDITS_A_SECOND),
                                  'at': time.strftime('%Y-%m-%d %H:%M')}) + '\n')
        return f'{path.parent.name}/{path.stem} {seconds}s {cost}'

    with ThreadPoolExecutor(3) as pool:
        for line in pool.map(one, jobs):
            print(line, flush=True)
    for spell in plan.chosen_names(names):
        (TAKES / stem(spell)).mkdir(parents=True, exist_ok=True)
        (TAKES / stem(spell) / 'prompts.json').write_text(json.dumps({
            'model': MODEL, 'format': FORMAT, 'prompt_influence': 0.5,
            'made': time.strftime('%Y-%m-%d'),
            'prompts': {cue: {str(v): prompt(plan, spell, cue, v) for v in VERSIONS}
                        for cue, _ in plan.parts(spell)}}, indent=1) + '\n')
    print(f'spent in all: {plan.spent()} of {plan.budget}')


def retake(plan, wanted):
    """Sets broken takes aside (nothing is deleted), so `generate` makes them
    again with what was wrong added to their text."""
    state = plan.state()
    for item in wanted:
        match = re.fullmatch(r'([a-z0-9_-]+)/([a-z_]+)-(\d):([a-z+]+)', item)
        if not match or any(r not in REASONS for r in match[4].split('+')):
            raise SystemExit(f'{item}: SPELL/PART-N:REASON, reasons {", ".join(REASONS)}')
        spell, cue, version = match[1].replace('-', '_'), match[2], int(match[3])
        path = take(spell, cue, version)
        if path.exists():
            aside = path.parent / 'rejected'
            aside.mkdir(exist_ok=True)
            path.rename(aside / f'{path.stem}-{len(list(aside.iterdir()))}.mp3')
        state['retakes'].setdefault(f'{stem(spell)}/{cue}-{version}', []).extend(
            r for r in match[4].split('+') if r not in state['retakes'].get(f'{stem(spell)}/{cue}-{version}', []))
        state['choices'].pop(spell, None)
    plan.save(state)


def choose(plan, orders, by='user'):
    """The best version of each spell: no broken part, the best mean score."""
    ordered = dict(o.split('=') for o in orders)
    plan.chosen_names(list(ordered))
    judge, state, poor = taste.Taste(), plan.state(), []
    for spell in ordered or plan.spells:
        kept = state['choices'].get(spell, {})
        if spell not in ordered and kept.get('by') in ('user', 'agent'):
            print(f'* {spell:20} {kept["version"]} kept: the {kept["by"]}\'s pick')
            continue
        rows = {}
        for version in VERSIONS:
            rows[version] = []
            for cue, _ in plan.parts(spell):
                path = take(spell, cue, version)
                if not path.exists():
                    raise SystemExit(f'{path} is missing: generate first')
                x = load(path)
                rows[version].append((cue, judge.score(taste.measure(x)), taste.faults(x, cue in SOFT)))
        means = {v: float(np.mean([score for _, score, _ in row])) for v, row in rows.items()}
        whole = [v for v, row in rows.items() if not any(wrong for _, _, wrong in row)]
        # The score was learned from spells and knows nothing of a real blow.
        real = spell == plan.swing or any(part.get('physical') for _, part in plan.parts(spell))
        turns = [int(v) for v in ordered[spell]] if spell in ordered else [max(
            whole or rows, key=means.get)]
        if spell == plan.swing and spell not in ordered:
            turns = whole or turns
        if not set(turns) <= set(rows) or not turns or len(turns) > 1 and spell != plan.swing:
            raise SystemExit(f'{spell}: versions are {VERSIONS}')
        best = turns[0]
        # A weapon with one sound alone, every second, is a machine.
        good = all(v in whole and (real or means[v] >= taste.FLOOR) for v in turns)
        good = good and (spell != plan.swing or len(turns) > 1)
        if spell in ordered and by == 'agent' and not good:
            raise SystemExit(f'{spell}: version {best} is not among the well measured; only the user may pick it')
        good = good or spell in ordered
        state['choices'][spell] = {'version': best, 'score': round(means[best], 2),
                                   'by': by if spell in ordered else 'measured', 'good': good}
        if spell == plan.swing:
            state['choices'][spell]['turns'] = turns
        for version, row in rows.items():
            print(f'{"*" if version in turns else " "} {spell:20} {version} {means[version]:+.2f}  '
                  + '  '.join(f'{cue} {score:+.2f}{" " + "+".join(wrong) if wrong else ""}'
                              for cue, score, wrong in row))
        if not good:
            poor.append(spell)
    plan.save(state)
    print('retake or write new prompts for:', ', '.join(poor) if poor else 'none')


def recipe(plan, spell, cue, version):
    """How prepare_sounds.py makes the game's file from this take."""
    path = take(spell, cue, version)
    steps = {'take': str(path.relative_to(TAKES))}
    if cue == 'charge':
        # A charge ends as its cast does, at its height: cut it there, and
        # drop the start that a shorter cast would never reach.
        x = np.abs(load(path)).max(axis=1)
        cast = plan.kit[spell]['cast_time_ms']
        ten = x[:len(x) // 441 * 441].reshape(-1, 441).max(axis=1)
        smooth = np.convolve(ten, np.ones(5) / 5, 'same')
        low = min(len(smooth) - 1, cast // 10)
        steps['keep_ms'] = int(low + smooth[low:].argmax()) * 10
        if steps['keep_ms'] > cast:
            steps['skip_ms'] = steps['keep_ms'] - cast
        steps['swell'] = [0.25, 1.0]
    elif cue not in SOFT:
        steps['onset'] = True
    return steps


def ready(plan, spell, cue, version):
    """The sound as the game plays it, and its gain for its weight."""
    steps = recipe(plan, spell, cue, version)
    x = make(TAKES / steps['take'], steps)
    want = WEIGHTS[plan.spells[spell][cue]['weight']][0] + plan.spells[spell][cue].get('louder_db', 0)
    return steps, x, min(10 ** ((want - taste.loudness(x)) / 20), PEAK / np.abs(x).max())


def mix(plan, names, films, out, every):
    """Under each film: OUT/<spell>/frame_####.png (links) and OUT/<spell>.wav."""
    master = tomllib.loads((ROOT / 'assets/data/sounds.toml').read_text())['master']
    choices, out = plan.state()['choices'], Path(out)
    reel, count = [], 0
    for spell in plan.chosen_names(names):
        film = Path(films) / plan.spells[spell].get('film', f'{stem(spell)}-game')
        frames = sorted(film.glob('frame_*.png'))
        if not frames and spell == plan.swing and not names:
            print(f'{spell}: no film, left out')
            continue
        if not frames:
            raise SystemExit(f'no frames in {film}')
        versions = VERSIONS if every else (choices[spell]['version'],)
        swings = choices.get(spell, {}).get('turns', [])
        turns = []
        for version in versions:
            bed = np.zeros((len(frames) * RATE // FPS, 2))
            for cue, part in plan.parts(spell):
                _, x, gain = ready(plan, spell, cue, version)
                seen = part.get('frame', 16)
                for number, frame in enumerate(seen if isinstance(seen, list) else [seen]):
                    if swings and not every:
                        _, x, gain = ready(plan, spell, cue, swings[number % len(swings)])
                    start = frame * RATE // FPS
                    if cue == 'charge':  # its frame is the one the cast ends on
                        start -= len(x)
                    piece = x[max(0, -start):][:max(0, len(bed) - max(0, start))]
                    bed[max(0, start):][:len(piece)] += piece * gain
            fade = RATE // 7
            bed[-fade:] *= np.linspace(1, 0, fade)[:, None]
            turns.append(np.tanh(bed * master['drive']) * master['ceiling'])
        folder = out / stem(spell)
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True)
        everything = out / 'reel'
        everything.mkdir(exist_ok=True)
        if count == 0:
            for old in everything.glob('frame_*.png'):
                old.unlink()
        for number, frame in enumerate(frames * len(versions)):
            (folder / f'frame_{number:04d}.png').symlink_to(frame.resolve())
            (everything / f'frame_{count:05d}.png').symlink_to(frame.resolve())
            count += 1
        sf.write(out / f'{stem(spell)}.wav', np.concatenate(turns), RATE)
        reel += turns
        print(f'{spell}: {len(frames)} frames, version {"1 to 3" if every else versions[0]}')
    sf.write(out / 'reel.wav', np.concatenate(reel), RATE)
    print(f'videos: scripts/vfx/film_to_mp4.sh {out}/NAME {FPS} NAME.mp4 1 {out}/NAME.wav (or NAME = reel)')


def entries(plan, spell, version, by):
    """The lines for recipes.toml, the [sounds] table and the cues."""
    said = {'user': 'the user\'s pick',
            'agent': 'the agent\'s pick among the well measured, not yet heard by the user',
            'measured': 'chosen by measurement, not yet heard by the user'}[by]
    recipes, sounds, cues = [f'\n# {stem(spell)}: version {version}, {said}.'], [], [
        f'\n# {stem(spell)}, version {version} ({said}).']
    for cue, part in plan.parts(spell):
        steps, x, gain = ready(plan, spell, cue, version)
        _, near, far, priority, voices, pitch = WEIGHTS[part['weight']]
        name = f'{stem(spell)}/{take(spell, cue, version).stem}'
        recipes.append(f'[sounds."{name}"]\n' + ''.join(f'{k} = {json.dumps(v)}\n' for k, v in steps.items()))
        sounds.append(f'"{name}" = {{ length_ms = {round(len(x) / RATE * 1000)} }}')
        vary = '' if cue == 'charge' else f', pitch = {pitch}'
        wait = f', delay_ms = {part["delay_ms"]}' if 'delay_ms' in part else ''
        cues.append(f'[spells.{spell}.{cue}]\nnear = {near}\nfar = {far}\npriority = {priority}\n'
                    f'voices = {voices}\nlayers = [\n  {{ sounds = ["{name}"], gain = {gain:.2f}{wait}{vary}, '
                    'volume_db = 0.5 },\n]\n')
    return recipes, sounds, cues


def swing_entries(plan, turns, by):
    """The same for the weapon: one cue that takes turns, its versions made
    equally loud."""
    recipes, sounds, names = [], [], []
    cue, part = plan.parts(plan.swing)[0]
    made = {version: ready(plan, plan.swing, cue, version) for version in turns}
    gain = max(gain for _, _, gain in made.values())
    for version, (_, _, own) in made.items():
        more, sound, _ = entries(plan, plan.swing, version, by)
        recipes += [more[0], more[1] + f'level = {own / gain:.3f}\n']
        sounds += sound
        names.append(sound[0].split('"')[1])
    _, near, far, priority, voices, pitch = WEIGHTS[part['weight']]
    head = entries(plan, plan.swing, turns[0], by)[2][0].replace(
        f'version {turns[0]}', f'version {" and ".join(map(str, turns))} in turn')
    layer = f'  {{ sounds = {json.dumps(names)}, gain = {gain:.2f}, pitch = {pitch}, volume_db = 1.0 }},\n'
    return recipes, sounds, [head, f'[swings.{plan.name}.{cue}]\nnear = {near}\nfar = {far}\n'
                             f'priority = {priority}\nvoices = {voices}\nlayers = [\n{layer}]\n']


def without(text, spell):
    """sounds.toml or recipes.toml without what an earlier `apply` wrote."""
    name = re.escape(stem(spell))
    text = re.sub(rf'(?m)^"{name}/[^\n]*\n', '', text)
    text = re.sub(rf'(?m)^# {name}[:,] version [^\n]*\n', '', text)
    text = re.sub(rf'(?ms)^\[sounds\."{name}/[^\n]*\n.*?(?=^\[|^#|\Z)', '', text)
    text = re.sub(rf'(?ms)^\[spells\.{spell}\.[^\n]*\n.*?(?=^\[|^#|\Z)', '', text)
    weapon = re.escape(spell.removesuffix('_swing'))
    if weapon != spell:
        text = re.sub(rf'(?ms)^\[swings\.{weapon}\.[^\n]*\n.*?(?=^\[|^#|\Z)', '', text)
    return re.sub(r'\n{3,}', '\n\n', text).rstrip('\n') + '\n'


def enter(recipes, data, spell, lines):
    """Both files' text with the spell's entries in place of any older ones."""
    recipes, data = without(recipes, spell), without(data, spell)
    new_recipes, new_sounds, new_cues = lines
    end = data.index('\n\n', data.index('\n[sounds]\n'))
    data = data[:end] + '\n' + '\n'.join(new_sounds) + data[end:].rstrip('\n') + '\n' + '\n'.join(new_cues)
    recipes = recipes + '\n'.join(new_recipes)
    tidy = [re.sub(r'\n{3,}', '\n\n', t).rstrip('\n') + '\n' for t in (recipes, data)]
    for text in tidy:
        tomllib.loads(text)
    return tidy


def record():
    """The provenance file's table, from the private folder's provenance."""
    made = json.loads((private_folder() / 'audio/provenance.json').read_text())
    used = tomllib.loads((ROOT / 'assets/data/sounds.toml').read_text())['sounds']
    # A spell that is gone keeps its sounds' origins, as its recipes are kept.
    retired = tomllib.loads((ROOT / 'scripts/audio/recipes.toml').read_text()).get('retired', {})
    path = ROOT / 'assets/provenance/spell-sounds.md'
    text = path.read_text()
    head = text.index('| Sound | Take (MP3)')
    start = text.index('\n', text.index('\n', head) + 1) + 1
    rows = [f"| `{k}` | `{v['take_sha256']}` | `{v['sha256']}` |" for k, v in sorted(made.items()) if k in used or k in retired]
    end = text.find('\n\n', start)  # the table may end the file
    path.write_text(text[:start] + '\n'.join(rows) + (text[end:] if end >= 0 else '\n'))
    wrong = [k for k in used if k not in made or abs(made[k]['length_ms'] - used[k]['length_ms']) > 2]
    print(f'{len(used)} sounds in the data' + (f'; WRONG LENGTH OR MISSING: {wrong}' if wrong else ''))


def apply(plan, names):
    choices = plan.state()['choices']
    names = plan.chosen_names(names)
    missing = [s for s in names if not choices.get(s, {}).get('good')]
    if missing:
        raise SystemExit(f'no good version yet: {", ".join(missing)} (retake, new prompts, or SPELL=VERSION)')
    files = [ROOT / 'scripts/audio/recipes.toml', ROOT / 'assets/data/sounds.toml']
    texts, made = [f.read_text() for f in files], []
    for spell in names:
        chosen = choices[spell]
        lines = (swing_entries(plan, chosen['turns'], chosen['by']) if spell == plan.swing
                 else entries(plan, spell, chosen['version'], chosen['by']))
        texts = enter(*texts, spell, lines)
        made += [s.split('"')[1] for s in lines[1]]
    for file, text in zip(files, texts):
        file.write_text(text)
    subprocess.run([sys.executable, str(HERE / 'prepare_sounds.py'), '--from', str(TAKES), *made], check=True)
    record()


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('step', choices=('check', 'generate', 'retake', 'choose', 'mix', 'apply'))
    parser.add_argument('plan')
    parser.add_argument('names', nargs='*')
    parser.add_argument('--films')
    parser.add_argument('--out')
    parser.add_argument('--all', action='store_true')
    parser.add_argument('--by', choices=('user', 'agent'), default='user')
    args = parser.parse_args()
    plan = Plan(args.plan)
    if args.step == 'check':
        seconds = sum(p['seconds'] for s in plan.spells for _, p in plan.parts(s)) * len(VERSIONS)
        silent = [a for a, kit in plan.kit.items() if a not in plan.spells and not kit.get('passive')]
        print(f'{len(plan.spells)} spells, {seconds * CREDITS_A_SECOND:.0f} credits at most for one round, '
              f'{plan.spent()} of {plan.budget} spent; no sound planned for: {", ".join(silent) or "none"}')
    elif args.step == 'generate':
        generate(plan, args.names)
    elif args.step == 'retake':
        retake(plan, args.names)
    elif args.step == 'choose':
        choose(plan, args.names, args.by)
    elif args.step == 'mix':
        if not args.films or not args.out:
            parser.error('mix needs --films and --out')
        mix(plan, args.names, args.films, args.out, args.all)
    else:
        apply(plan, args.names)


if __name__ == '__main__':
    main()
