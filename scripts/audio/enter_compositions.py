#!/usr/bin/env python3
"""Enters a class's composed sounds in the game (ADR 0135).

    uv run --no-project --with numpy==2.2.6 --with soundfile==0.14.0 \\
        python scripts/audio/enter_compositions.py CLASS [SPELL...] [--approved SPELL...]

For every scripts/audio/compositions/CLASS/SPELL.CUE[-N].recipe.json: its
recipe in recipes.toml, its cue in sounds.toml at the recipe's
`game_level_db`, the game file in the private folder and the provenance row.
Recipes that differ only in N take turns in one cue, made equally loud. What
an earlier run or `spell_sounds.py apply` entered for the spell is replaced;
its files stay in the private folder.
"""
import argparse
import json
import re
import subprocess
import sys

import prepare_sounds
import sound_taste as taste
import spell_sounds

ROOT = spell_sounds.ROOT


def cue_lines(spell, cue, turns, samples_of=prepare_sounds.composed):
    """One cue's lines for recipes.toml, the [sounds] table and the cues.
    `turns`: its recipes, {name in compositions/: recipe}."""
    made = {}
    for name, recipe in turns.items():
        samples = samples_of(name)[0]
        made[name] = (samples, 10 ** ((recipe['game_level_db'] - taste.loudness(samples)) / 20))
    gain = min(max(own for _, own in made.values()), spell_sounds.PEAK)
    first = next(iter(turns.values()))
    _, near, far, priority, voices, pitch = spell_sounds.WEIGHTS[first['weight']]
    recipes, sounds, names = [], [], []
    for name, (samples, own) in made.items():
        number = re.search(r'-(\d+)$', name)
        game = f'{spell_sounds.stem(spell)}/{cue.replace("_", "-")}-layers' + (f'-{number[1]}' if number else '')
        level = f'level = {min(1, own / gain):.3f}\n' if len(made) > 1 else ''
        recipes.append(f'[sounds."{game}"]\ncomposition = {json.dumps(name)}\n{level}')
        sounds.append(f'"{game}" = {{ length_ms = {round(len(samples) / spell_sounds.RATE * 1000)} }}')
        names.append(game)
    listed = json.dumps(names) if len(names) == 1 else '[\n    ' + ',\n    '.join(map(json.dumps, names)) + ',\n  ]'
    wait = f', delay_ms = {first["delay_ms"]}' if 'delay_ms' in first else ''
    vary = '' if cue == 'charge' else f', pitch = {pitch}'
    return recipes, sounds, (f'[spells.{spell}.{cue}]\nnear = {near}\nfar = {far}\npriority = {priority}\n'
                             f'voices = {voices}\nlayers = [\n  {{ sounds = {listed}, gain = {gain:.2f}{wait}{vary}, '
                             'volume_db = 0.5 },\n]\n')


def found(group, wanted):
    """{spell: {cue: {name: recipe}}} in the order of the game's cues."""
    spells = {}
    for path in sorted((ROOT / f'scripts/audio/compositions/{group}').glob('*.recipe.json')):
        name = path.name.removesuffix('.recipe.json')
        spell, cue = re.fullmatch(r'(\w+)\.(\w+?)(?:-\d+)?', name).groups()
        if not wanted or spell in wanted:
            spells.setdefault(spell, {}).setdefault(cue, {})[f'{group}/{name}'] = json.loads(path.read_text())
    return {spell: {cue: cues[cue] for cue in spell_sounds.CUES if cue in cues} for spell, cues in spells.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('group')
    parser.add_argument('spells', nargs='*')
    parser.add_argument('--approved', nargs='*', default=[], help='spells the user has heard and passed')
    args = parser.parse_args()
    files = [ROOT / 'scripts/audio/recipes.toml', ROOT / 'assets/data/sounds.toml']
    texts, entered = [f.read_text() for f in files], []
    for spell, cues in found(args.group, args.spells).items():
        said = 'approved by the user' if spell in args.approved else 'not yet heard by the user'
        stem = spell_sounds.stem(spell)
        lines = [f'\n# {stem}: version in layers, {said}.'], [], [f'\n# {stem}, version in layers ({said}).']
        for cue, turns in cues.items():
            recipes, sounds, text = cue_lines(spell, cue, turns)
            lines[0].extend(recipes)
            lines[1].extend(sounds)
            lines[2].append(text)
        texts = spell_sounds.enter(*texts, spell, lines)
        entered += [s.split('"')[1] for s in lines[1]]
    for file, text in zip(files, texts):
        file.write_text(text)
    subprocess.run([sys.executable, str(ROOT / 'scripts/audio/prepare_sounds.py'), '--from', str(spell_sounds.TAKES), *entered], check=True)
    spell_sounds.record()


if __name__ == '__main__':
    main()
