"""One sheet of hair_views.py pictures: python hair_sheet.py OUT.jpg COLUMNS PICTURE... (a name `-` leaves a gap,
`label=PICTURE` writes the label on it, --cell N sets the size)."""
import os
import sys

from PIL import Image, ImageDraw

a = sys.argv[1:]
cell = 400
if '--cell' in a:
    i = a.index('--cell')
    cell = int(a[i + 1])
    del a[i:i + 2]
out, cols, items = a[0], int(a[1]), a[2:]
rows = -(-len(items) // cols)
sheet = Image.new('RGB', (cols * cell, rows * cell), (40, 40, 40))
draw = ImageDraw.Draw(sheet)
for i, it in enumerate(items):
    label, _, path = it.rpartition('=')
    at = (i % cols * cell, i // cols * cell)
    if path != '-':
        sheet.paste(Image.open(path).convert('RGB').resize((cell, cell), Image.LANCZOS), at)
    draw.text((at[0] + 6, at[1] + 5), label or os.path.splitext(os.path.basename(path))[0], fill=(255, 255, 0))
sheet.save(out, quality=92)
