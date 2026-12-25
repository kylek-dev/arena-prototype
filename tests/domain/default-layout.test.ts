import { describe, expect, it } from "vitest";
import { MAX_BARS } from "../../web/src/domain/action-bars/model";
import { barLayout, fittedChat, type Layout, position } from "../../web/src/domain/layout/model";
import { defaultConfig, switchClassBars } from "../../web/src/domain/preferences/schema";
import { CLASSES } from "../../web/src/generated/spells.js";

// The default layout with everything on it that a 3v3 can show, placed as
// useMovable places it: nothing may cover anything else on common screens
// (ADR 0202).

// A unit frame's px: its width, the height of its tallest form, the room a
// list keeps under each for a cast bar, and the gap between two
// (tests/unit/hud-css.test.mjs holds the stylesheets to these).
const width = 272;
const height = width * 0.35072;
const castRoom = 33;
const gap = 41;
const list = (count: number) => count * height + (count - 1) * gap + castRoom;

type Rect = { name: string; left: number; top: number; right: number; bottom: number };
type Hang = { left?: number; right?: number; bottom?: number };

function screen(w: number, h: number): Rect[] {
  const usable = { width: w - 24, height: h - 24 };
  const config = defaultConfig();
  const at = (name: string, l: Layout, width: number, height: number, hang: Hang = {}): Rect => {
    const { left, top } = position(l, usable, { width, height });
    return {
      name,
      left: 12 + left - (hang.left ?? 0) * l.scale,
      top: 12 + top,
      right: 12 + left + (width + (hang.right ?? 0)) * l.scale,
      bottom: 12 + top + (height + (hang.bottom ?? 0)) * l.scale,
    };
  };
  const f = config.frames;
  const chat = fittedChat(config.chatSize, { width: w, height: h }, 1);
  // A bar's slots, without the 6 px around them.
  const bar = (index: number): Rect => {
    const r = at(`bar ${index + 1}`, barLayout(index), 824, 76);
    return { ...r, left: r.left + 5, right: r.right - 5, top: r.top + 5, bottom: r.bottom - 5 };
  };
  const middle = (name: string, top: number, width: number, height: number): Rect => ({
    name,
    left: w / 2 - width / 2,
    right: w / 2 + width / 2,
    top,
    bottom: top + height,
  });
  return [
    at("player", f.player, width, height),
    // Two summons.
    { name: "summons", left: 12, top: 12 + height, right: 12 + width * 0.7, bottom: 212 },
    // The cast bar, then a row of debuffs and one of buffs with their times.
    at("target", f.target, width, height, { bottom: 34 + 46 + 44 }),
    at("focus", f.focus, width, height, { bottom: 34 + 46 + 44 }),
    // Buffs, debuffs and the cast bar with its icon hang on the left.
    at("opponents", f.opponents, width, list(3), { left: 202 }),
    // The last cast bar's room is spare by 3 px.
    at("team", f.team, width, list(2) - 3),
    // Up to five icons in each of two rows on the right.
    ...[0, 1].map((mate) => {
      const { scale } = f.team;
      const team = at("", f.team, width, list(2));
      const top = team.top + (mate * (height + gap) + 4) * scale;
      return {
        name: `team auras ${mate + 1}`,
        left: team.right + 6 * scale,
        right: team.right + 131 * scale,
        top,
        bottom: top + 47 * scale,
      };
    }),
    at("castBar", f.castBar, 336, 34),
    at("launcher", f.launcher, 348, 40),
    at("unitTooltip", f.unitTooltip, 280, 161),
    at("playerBuffs", f.playerBuffs, 445, 106),
    at("playerDebuffs", f.playerDebuffs, 445, 53),
    at("controlAlert", f.controlAlert, 220, 66),
    at("chat", f.chat, chat.width, chat.height),
    ...Array.from({ length: MAX_BARS }, (_, index) => bar(index)),
    middle("clock", 12, 76, 30),
  ];
}
const meets = (a: Rect, b: Rect) =>
  a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;

describe("the default layout (ADR 0202)", () => {
  for (const [w, h] of [
    [1280, 720],
    [1366, 768],
    [1600, 900],
    [1920, 1080],
    [2560, 1440],
  ])
    it(`covers nothing with anything else at ${w}×${h}`, () => {
      const rects = screen(w, h);
      for (const r of rects) {
        expect(r.left, r.name).toBeGreaterThanOrEqual(0);
        expect(r.top, r.name).toBeGreaterThanOrEqual(0);
        expect(r.right, r.name).toBeLessThanOrEqual(w);
        expect(r.bottom, r.name).toBeLessThanOrEqual(h);
      }
      const met = rects.flatMap((a, i) =>
        rects.slice(i + 1).flatMap((b) => (meets(a, b) ? [`${a.name} × ${b.name}`] : [])),
      );
      // Only a player who adds a fourth bar has one, above the cast bar:
      // the smallest screens have no room left for it.
      expect(met.filter((pair) => h >= 900 || !pair.includes("bar 4"))).toEqual([]);
      // The queue bar (queue.css), where the clock then goes below it.
      const queue = { name: "queue", left: w / 2 - 260, right: w / 2 + 260, top: 12, bottom: 108 };
      expect(rects.filter((r) => r.name !== "clock" && meets(r, queue))).toEqual([]);
    });

  it("gives every class's bars a row each", () => {
    for (const { id } of CLASSES)
      switchClassBars(defaultConfig(), id).bars.forEach((bar, index) => {
        expect(bar.layout).toEqual(barLayout(index));
        expect(bar.rows).toBe(1);
      });
  });
});
