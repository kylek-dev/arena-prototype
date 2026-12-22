#!/usr/bin/env python3
"""Frames of one or more films on one sheet, to judge a look by eye.

    uv run --no-project --with pillow==12.3.0 --with numpy==2.2.6 \\
        python scripts/vfx/film_sheet.py OUT.jpg FILM_DIR... [--frames 16,20,30]
        [--count 6] [--crop X0,Y0,X1,Y1] [--width 480]

One row a film, so a new look can stand beside an approved one. Without
--frames it picks each film's moments itself: the frame before anything
happens, then the strongest changes in order, then one late frame. --crop is
in the film's pixels; without it the whole frame is shown, which at
--width 1280 is a game-camera film at the size a player sees.
"""
import argparse
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw


def moments(frames, count):
    """The frame before the first change, the peaks of change, a late one."""
    small = [np.asarray(Image.open(f).convert('RGB').resize((160, 90)), float) for f in frames]
    change = np.array([0] + [np.abs(b - a).mean() for a, b in zip(small, small[1:])])
    loud = np.flatnonzero(change > 2 * np.median(change) + 0.15)
    first = int(loud[0]) if len(loud) else 0
    picked, rest = {max(0, first - 1), len(frames) - 1 - len(frames) // 6}, change.copy()
    while len(picked) < min(count, len(frames)):
        best = int(rest.argmax())
        if rest[best] < 0:
            break
        picked.add(best)
        # Not its neighbours: they show the same moment.
        rest[max(0, best - 2):best + 4] = -1
    return sorted(picked)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('out')
    parser.add_argument('films', nargs='+', type=Path)
    parser.add_argument('--frames')
    parser.add_argument('--count', type=int, default=6)
    parser.add_argument('--crop')
    parser.add_argument('--width', type=int, default=480)
    args = parser.parse_args()
    rows = []
    for film in args.films:
        frames = sorted(film.glob('frame_*.png'))
        if not frames:
            parser.error(f'no frame_*.png in {film}')
        numbers = ([min(int(n), len(frames) - 1) for n in args.frames.split(',')]
                   if args.frames else moments(frames, args.count))
        row = []
        for number in numbers:
            image = Image.open(frames[number]).convert('RGB')
            if args.crop:
                image = image.crop(tuple(int(v) for v in args.crop.split(',')))
            image = image.resize((args.width, image.height * args.width // image.width), Image.LANCZOS)
            ImageDraw.Draw(image).text((6, 4), f'{film.name}  {number}', fill='white',
                                       stroke_width=2, stroke_fill='black')
            row.append(image)
        rows.append(row)
    sheet = Image.new('RGB', (args.width * max(map(len, rows)), sum(r[0].height for r in rows)))
    top = 0
    for row in rows:
        for column, image in enumerate(row):
            sheet.paste(image, (column * args.width, top))
        top += row[0].height
    sheet.save(args.out, quality=90)
    print(args.out, sheet.size)


if __name__ == '__main__':
    main()
