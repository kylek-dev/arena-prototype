import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

// The default layout's player frame and team list, sized from the
// stylesheets (a unit frame's box plus the room every frame keeps for a
// second resource's trough, ADR 0094) and placed as useMovable places them
// (a fraction of the free space in the screen less 12 px each side), must
// not overlap on common screens.

const read = (path) =>
  readFileSync(new URL(`../../web/src/${path}`, import.meta.url), 'utf8').replace(
    /\/\*[\s\S]*?\*\//g,
    '',
  );
const frames = read('features/unit-frames/unit-frames.css');
const art = read('features/unit-frames/unit-frame-art.css');
const schema = read('domain/preferences/schema.ts');
const number = (source, pattern) => {
  const match = source.match(pattern);
  assert.ok(match, `not found: ${pattern}`);
  return Number(match[1]);
};

const width = number(frames, /width:\s*calc\((\d+)px \* var\(--art-share\)\)/);
const [, ratioW, ratioH] = art.match(/--art-ratio:\s*(\d+)\s*\/\s*(\d+);/).map(Number);
const frameHeight = width / (ratioW / ratioH);
// The tallest form of the portrait frame (with or without a second
// resource's trough, the user's art of 2026-12-15): every frame keeps room
// below it up to that height.
const tallest = number(art, /--frame-tall:\s*([\d.]+);/);
const room = width * tallest - frameHeight;
const listMargin = number(
  frames,
  /\.opponent-list \.unit-frame\s*\{\s*margin-bottom:\s*calc\((\d+)px \+ var\(--second-room\)\);/,
);
// The px between two frames (ADR 0202), less the cast room each keeps.
const listGap =
  number(frames, /margin-top:\s*calc\(var\(--list-gap, (\d+)px\) - 33px\)/) - listMargin;
const layout = (role) => {
  const match = schema.match(new RegExp(`\\b${role}: unitFrameLayout\\(([\\d.]+), ([\\d.]+)\\)`));
  assert.ok(match, `no default for ${role}`);
  return { x: Number(match[1]), y: Number(match[2]) };
};

const castHeight = number(frames, /--cast-h:\s*(\d+)px;/);
/** A unit frame's placed height (its box and the room up to its kind's
 * tallest form), and how far its cast bar hangs below that: 2 px and the
 * bar. */
const placed = frameHeight + room;
const castHang = 2 + castHeight;
/** A list of `count` frames, each with room for its cast bar. */
const list = (count) => count * (frameHeight + listMargin + room) + (count - 1) * listGap;

test('every unit frame keeps the second resource trough\'s room, whatever its unit (ADR 0094)', () => {
  assert.match(frames, /\.unit-frame\s*\{[^}]*--second-room:[^}]*margin-bottom:\s*var\(--second-room\);/);
  // The two forms are painted nearly alike in shape: a few px at most.
  assert.ok(room >= 0 && room < 5, `room ${room}`);
});

const overlap = (a, b) =>
  a.left < b.left + b.width && b.left < a.left + a.width && a.top < b.top + b.height && b.top < a.top + a.height;

for (const [w, h] of [
  [1280, 720],
  [1366, 768],
  [1920, 1080],
]) {
  test(`no default unit frame, list or frame cast bar overlaps another at ${w}×${h}`, () => {
    const usable = { width: w - 24, height: h - 24 };
    // Placed as useMovable places them: a fraction of the free space, 12 px in.
    const rect = (role, height, hang = 0) => {
      const l = layout(role);
      return {
        role,
        left: 12 + l.x * Math.max(0, usable.width - width),
        top: 12 + l.y * Math.max(0, usable.height - height),
        width,
        height: height + hang,
      };
    };
    const rects = [
      // The player's cast bar is its own frame by default (castBarAttached).
      rect('player', placed),
      rect('target', placed, castHang),
      rect('focus', placed, castHang),
      // Two teammates in 3v3, three opponents; each list keeps its cast room.
      rect('team', list(2)),
      rect('opponents', list(3)),
    ];
    for (const r of rects) {
      assert.ok(r.left >= 0 && r.left + r.width <= w, `${r.role} off screen`);
      assert.ok(r.top >= 0 && r.top + r.height <= h, `${r.role} off screen`);
    }
    for (let i = 0; i < rects.length; i++)
      for (let j = i + 1; j < rects.length; j++)
        assert.ok(!overlap(rects[i], rects[j]), `${rects[i].role} overlaps ${rects[j].role}`);
    // The queue bar (queue.css): top centre, at most 520 px wide, its round
    // clock placed 108 px down below it, so it ends above that.
    const queue = { left: w / 2 - 260, top: 12, width: 520, height: 96 };
    for (const r of rects) assert.ok(!overlap(r, queue), `${r.role} overlaps the queue bar`);
  });
}
