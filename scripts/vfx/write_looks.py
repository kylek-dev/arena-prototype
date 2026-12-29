#!/usr/bin/env python3
"""Writes a group of new-form spell looks into a file of assets/data/visuals/
from a compact Python source, and checks nothing is left over.

    python3 scripts/vfx/write_looks.py SOURCE.py [--part FILE] [--visuals FOLDER] [--dry-run]

`--part nightblade/blades.toml` is the file in the folder the group goes to;
it may be new. Without it, the one the group is in already.

A look has some fifteen emitters of ten fields each, and several passes are
normal, so they are tuned in Python and written out. SOURCE is run with the
helpers P, S, M, R, I and C (particles, sprite, mesh, ribbon, light, chain) and sets

    GROUP = 'Nightblade blades'       # the block's name in its file
    LOOKS['twinfang-cut'] = look(
        'Twinfang Cut: what it shows and why, in a line or two.',
        role='damage', tint=('night-12', 'arcane-2', 'arcane-5'), clip='attack',
        moments={'impact': {'duration_ms': 500, 'shake': 0.1}},
        parts=[('impact', 'The first cut, thin and white.', {
            'tc-cut': S('rift-cut', life=[0.2, 0.2], size=[1.0, 2.0], ...),
        })])

A look's other fields go in as keywords and are written as given, e.g. a
`skin` drawn on the bearer's body while its aura lasts (ADR 0171):
`look(..., skin={'regions': ['chest', 'arms'], 'pattern': 'veins'})`.

A part's first value is the moment its emitters play in (`cast.flash` for an
instant cast's); `moments` gives a moment's other fields. `decal` and
`tether` (optional) write the look's own keys of those names: how the rules'
ground decal of its area (`decal='outline'`) and the line of a link it lays
(`tether='hidden'` or `'blood'`) are drawn. The whole block
`# >>> GROUP` ... `# <<< GROUP` is written again each time, and an old look
of the same id, in either form, is taken out, of whichever file it is in. The TOML is what ships: keep
the source in your working folder, or go on editing the TOML by hand once
the look is right.
"""
import argparse
import json
import re
import textwrap
import sys
import tomllib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import visual_files  # noqa: E402

VISUALS = visual_files.ROOT / visual_files.FOLDER


def helper(kind):
    # Positional only: a particle emitter has a `shape` field of its own.
    def make(shape=None, /, *rest, **fields):
        first = {'kind': kind}
        if kind == 'mesh':
            first |= {'mesh': shape, 'sprite': rest[0]}
        elif shape is not None:
            first['sprite'] = shape
        return first | fields
    return make


def look(comment, role, tint, parts, clip=None, moments=None, decal=None, tether=None, covers=None, **tables):
    # `tables`: a look's other fields, written as given (`skin={...}`).
    return {'comment': comment, 'role': role, 'tint': tint, 'clip': clip,
            'moments': moments or {}, 'parts': parts, 'decal': decal, 'tether': tether, 'covers': covers,
            'tables': tables}


def value(x):
    if isinstance(x, bool):
        return 'true' if x else 'false'
    if isinstance(x, (list, tuple)):
        return '[' + ', '.join(map(value, x)) + ']'
    if isinstance(x, dict):
        return '{ ' + ', '.join(f'{k} = {value(v)}' for k, v in x.items()) + ' }'
    return json.dumps(x, ensure_ascii=False)


def comment(text):
    return textwrap.fill(' '.join(text.split()), 76, initial_indent='# ', subsequent_indent='# ') + '\n'


def write_look(name, made):
    core, glow, *accent = made['tint']
    tint = {'core': core, 'glow': glow} | ({'accent': accent[0]} if accent else {})
    moments = {}
    for moment, _, emitters in made['parts']:
        at, _, key = moment.partition('.')
        moments.setdefault(at, {}).setdefault(key or 'emit', []).extend(emitters)
    for at, fields in made['moments'].items():
        if at not in moments:
            raise SystemExit(f'{name}: `{at}` has fields but no part')
        moments[at] |= fields
    text = comment(made['comment']) + f'[fx.{name}]\nrole = {value(made["role"])}\ntint = {value(tint)}\n'
    if made['clip']:
        text += f'clip = {value(made["clip"])}\n'
    for key in ('decal', 'tether', 'covers'):
        if made.get(key):
            text += f'{key} = {value(made[key])}\n'
    text += ''.join(f'{at} = {value(fields)}\n' for at, fields in moments.items())
    text += ''.join(f'{key} = {value(fields)}\n' for key, fields in made.get('tables', {}).items())
    for _, said, emitters in made['parts']:
        text += '\n' + (comment(said) if said else '')
        text += '\n'.join(f'[emitters.{e}]\n' + ''.join(f'{k} = {value(v)}\n' for k, v in fields.items())
                          for e, fields in emitters.items())
    return text


def without(text, table):
    """A file without one table and the comment right above it."""
    return re.sub(rf'(?m)(?:^#[^\n]*\n)*^\[{re.escape(table)}\]\n(?:[^\n]+\n)*\n?', '', text)


def without_looks(text, looks):
    for name in looks:
        for form in ('vfx', 'fx'):
            text = without(text, f'{form}.{name}')
    return text


def merge(text, group, looks):
    start, end = f'# >>> {group}\n', f'# <<< {group}\n'
    text = re.sub(re.escape(start) + '.*?' + re.escape(end) + r'\n?', '', text, flags=re.S)
    text = without_looks(text, looks)
    block = start + '\n' + '\n'.join(write_look(n, made) for n, made in looks.items()) + '\n' + end
    return (text.rstrip('\n') + '\n\n' + block).lstrip('\n')


def merge_files(texts, group, looks, part=None):
    """The files (`{name: text}`) that change, with the group in `part`."""
    if part is None:
        there = [name for name, text in texts.items() if f'# >>> {group}\n' in text]
        if len(there) != 1:
            where = f'is in {", ".join(there)}' if there else 'is in no file yet'
            raise SystemExit(f'{group} {where}: say which file with --part')
        part = there[0]
    made = {name: without_looks(text, looks) for name, text in texts.items() if name != part}
    made[part] = merge(texts.get(part, ''), group, looks)
    return {name: text for name, text in made.items() if text != texts.get(name)}


def users(data):
    """Every emitter a look or an anchor names."""
    names, found = set(data['emitters']), set()

    def walk(x):
        if isinstance(x, dict):
            for v in x.values():
                walk(v)
        elif isinstance(x, list):
            for v in x:
                walk(v)
        elif isinstance(x, str) and x in names:
            found.add(x)
    walk({k: v for k, v in data.items() if k != 'emitters'})
    return found


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('source', type=Path)
    parser.add_argument('--part')
    parser.add_argument('--visuals', type=Path, default=VISUALS)
    parser.add_argument('--dry-run', action='store_true')
    args = parser.parse_args()
    space = {'P': helper('particles'), 'S': helper('sprite'), 'M': helper('mesh'),
             'R': helper('ribbon'), 'I': helper('light'), 'C': helper('chain'), 'look': look, 'LOOKS': {}}
    exec(compile(args.source.read_text(), str(args.source), 'exec'), space)
    looks, group = space['LOOKS'], space.get('GROUP')
    if not looks or not group:
        raise SystemExit(f'{args.source} sets no GROUP or no LOOKS')
    texts = {p.relative_to(args.visuals).as_posix(): p.read_text() for p in visual_files.files(args.visuals)}
    made = merge_files(texts, group, looks, args.part)
    data = tomllib.loads('\n'.join((texts | made).values()))  # a name used twice fails here
    unused = sorted(set(data['emitters']) - users(data))
    if unused:
        raise SystemExit(f'emitters no look names any more (the client refuses them): {", ".join(unused)}')
    if not args.dry_run:
        for name, text in made.items():
            (args.visuals / name).parent.mkdir(parents=True, exist_ok=True)
            (args.visuals / name).write_text(text)
    print(f'{group}: {len(looks)} looks, {sum(len(p[2]) for made in looks.values() for p in made["parts"])} emitters')


if __name__ == '__main__':
    main()
