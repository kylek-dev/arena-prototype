/** The unit frame art's pre-shrunk sizes (`scripts/prepare_ui_art.py`):
 * the browser blurs fine detail when it shrinks art much, so each frame
 * draws the smallest size at least as wide as it appears, in device pixels
 * (the user's note of 2026-11-28). */
export type FrameArtLadder = { width: number; url: string }[];

/** The ladder's entries for one frame kind, from Vite's glob of the
 * prepared files (`unit-frame-<width>.webp`, `unit-frame-bare-<width>.webp`,
 * and with a second resource's trough `unit-frame-two-<width>.webp` and
 * `unit-frame-bare-two-<width>.webp`, all named by the portrait frame's
 * width), narrowest first. A bare frame's files are `share` (its
 * `--art-share`) as wide as their names say. */
export function frameLadder(
  files: Record<string, string>,
  bare: boolean,
  share = 1,
  two = false,
): FrameArtLadder {
  const pattern = new RegExp(
    `(?:^|/)unit-frame-${bare ? "bare-" : ""}${two ? "two-" : ""}(\\d+)\\.webp$`,
  );
  return Object.entries(files)
    .map(([path, url]) => ({ match: path.match(pattern), url }))
    .filter((entry): entry is { match: RegExpMatchArray; url: string } => !!entry.match)
    .map(({ match, url }) => ({ width: Number(match[1]) * (bare ? share : 1), url }))
    .sort((a, b) => a.width - b.width);
}

/** The art to draw a frame `devicePixels` wide with: the narrowest size at
 * least that wide, else the widest; `null` for an empty ladder or an
 * unmeasured frame. `devicePixels` is the frame's own drawn width. */
export function pickFrameArt(ladder: FrameArtLadder, devicePixels: number): string | null {
  if (ladder.length === 0 || !(devicePixels > 0)) return null;
  return (ladder.find((entry) => entry.width >= devicePixels) ?? ladder[ladder.length - 1]).url;
}
