"""Frames of a film on one sheet, each with its time, to study how a strike is timed.

    ~/dev/warrior/.venv/bin/python -I sheet.py VIDEO OUT.png STEP COLUMNS WIDTH [FROM TO] [--crop x0,y0,x1,y1]

STEP, FROM and TO in seconds. Needs OpenCV and NumPy. The film stays outside the repository.
"""
import argparse

import cv2
import numpy as np


def main():
    p = argparse.ArgumentParser()
    p.add_argument('video')
    p.add_argument('out')
    p.add_argument('step', type=float)
    p.add_argument('columns', type=int)
    p.add_argument('width', type=int)
    p.add_argument('start', type=float, nargs='?', default=0.0)
    p.add_argument('end', type=float, nargs='?', default=1e9)
    p.add_argument('--crop', type=lambda s: [int(x) for x in s.split(',')])
    a = p.parse_args()
    film = cv2.VideoCapture(a.video)
    fps = film.get(cv2.CAP_PROP_FPS)
    if not film.isOpened() or fps <= 0:
        raise SystemExit(f'cannot read {a.video}')
    cells, due, n = [], a.start, 0
    while (time := n / fps) <= a.end:
        # Only the frames that are kept are decoded to a picture.
        if not film.grab():
            break
        n += 1
        if time < due - 1e-6:
            continue
        due += a.step
        picture = film.retrieve()[1]
        if a.crop:
            x0, y0, x1, y1 = a.crop
            picture = picture[y0:y1, x0:x1]
        height = round(picture.shape[0] * a.width / picture.shape[1])
        cell = cv2.resize(picture, (a.width, height), interpolation=cv2.INTER_AREA)
        for colour, thick in (((0, 0, 0), 3), ((0, 255, 255), 1)):
            cv2.putText(cell, f'{time:.2f}', (3, 13), cv2.FONT_HERSHEY_SIMPLEX, 0.45, colour, thick)
        cells.append(cell)
    if not cells:
        raise SystemExit('no frames in that stretch')
    cells += [np.zeros_like(cells[0])] * (-len(cells) % a.columns)
    rows = [np.hstack(cells[i:i + a.columns]) for i in range(0, len(cells), a.columns)]
    cv2.imwrite(a.out, np.vstack(rows))
    print(a.out, f'{len(rows)} rows, film at {fps:g} frames a second')


main()
