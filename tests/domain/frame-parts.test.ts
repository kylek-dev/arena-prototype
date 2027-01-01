import { describe, expect, it } from "vitest";
import { anchorAt, position } from "../../web/src/domain/layout/model";
import {
  cleanParts,
  LIST_GAP,
  PART_OFFSET,
  PART_SCALE,
  partOf,
  partsOf,
  snapPart,
} from "../../web/src/domain/layout/frame-parts";
import {
  defaultConfig,
  initial,
  parsePreferences,
  switchClassBars,
  validateConfig,
} from "../../web/src/domain/preferences/schema";

/** A frame as every profile saved before parts holds it. */
const SAVED = {
  x: 0.61,
  y: 0.33,
  scale: 1.2,
  visible: true,
  locked: false,
  background: 0,
  portrait: false,
};

describe("unit frame parts (ADR 0202)", () => {
  it("loads a layout saved before parts unchanged, every part at its built-in place", () => {
    const base = defaultConfig();
    const roles = ["player", "target", "focus", "team", "opponents"] as const;
    const frames = { ...base.frames };
    for (const role of roles) frames[role] = { ...SAVED };
    const loaded = validateConfig(JSON.parse(JSON.stringify({ ...base, frames })));
    for (const role of roles) {
      expect(loaded.frames[role]).toEqual(SAVED);
      expect(loaded.frames[role]).not.toHaveProperty("parts");
      expect(loaded.frames[role]).not.toHaveProperty("gap");
    }
    expect(partOf(loaded.frames.target.parts, "target", "buffs")).toEqual({
      x: 0,
      y: 0,
      scale: 1,
      visible: true,
    });
    // Off on the target and focus until asked for; the enemy frames have it.
    expect(partOf(undefined, "target", "dr").visible).toBe(false);
    expect(partOf(undefined, "opponents", "dr").visible).toBe(true);
  });

  it("saves and loads placed parts and the gap", () => {
    const saved = initial();
    const frames = saved.profiles[0].config.frames;
    frames.opponents = {
      ...frames.opponents,
      gap: 60,
      parts: {
        dr: { x: -40, y: -114, scale: 1, visible: true, grow: "right" },
        castBar: { x: 0, y: 12, scale: 1.25, visible: false },
      },
    };
    const loaded = parsePreferences(JSON.stringify(saved)).profiles[0].config.frames;
    expect(loaded.opponents).toEqual(frames.opponents);
  });

  it("falls back to safe places from broken or foreign data", () => {
    for (const raw of [null, 7, "x", [], {}, { wings: { x: 1 } }, { buffs: 4 }, { buffs: [1] }])
      expect(cleanParts(raw, "target")).toBeUndefined();
    expect(
      cleanParts(
        {
          buffs: { x: 1e9, y: Number.NaN, scale: -3, visible: "yes", grow: "up" },
          castBar: { x: -1e9, y: 3.4, scale: 99, visible: false, grow: "left" },
          pets: { x: 1, y: 1, scale: 1, visible: true },
        },
        "target",
      ),
    ).toEqual({
      buffs: { x: PART_OFFSET.x, y: 0, scale: PART_SCALE.min, visible: true },
      castBar: { x: -PART_OFFSET.x, y: 3, scale: PART_SCALE.max, visible: false },
    });
    const base = defaultConfig();
    const load = (gap: unknown, role: "team" | "target") =>
      validateConfig({ ...base, frames: { ...base.frames, [role]: { ...SAVED, gap } } }).frames[
        role
      ].gap;
    expect(load(9999, "team")).toBe(LIST_GAP.max);
    expect(load(-5, "team")).toBe(LIST_GAP.min);
    expect(load("wide", "team")).toBeUndefined();
    // Only lists have one.
    expect(load(20, "target")).toBeUndefined();
  });

  it("offers the player's cast bar only while it is attached", () => {
    expect(partsOf("player", false)).not.toContain("castBar");
    expect(partsOf("player", true)).toContain("castBar");
  });

  it("snaps to the built-in place, the frame's edges and middle, else to steps", () => {
    const frame = { width: 272, height: 95 };
    const size = { width: 100, height: 20 };
    const at = (x: number, y: number) => snapPart({ x, y }, { left: 30, top: 97 }, size, frame, 8);
    // Back to where it was built.
    expect(at(3, -3)).toEqual({ x: 0, y: 0 });
    // The frame's left and right edge, and its middle.
    expect(at(-27, 0).x).toBe(-30);
    expect(at(140, 0).x).toBe(142);
    expect(at(58, 0).x).toBe(56);
    // The frame's top edge.
    expect(at(0, -95).y).toBe(-97);
    // Steps from the frame's corner.
    expect((at(21, 0).x + 30) % 8).toBe(0);
  });
});

describe("a layout saved before the default of ADR 0202", () => {
  const place = (x: number, y: number) => ({ x, y, scale: 1, visible: true, locked: false });
  const unit = (x: number, y: number) => ({ ...place(x, y), background: 0, portrait: true });
  /** The default places as every profile saved them until then. */
  const frames = {
    player: unit(0.03, 0.04),
    target: unit(0.32, 0.17),
    focus: unit(0.68, 0.23),
    opponents: unit(0.97, 0.24),
    team: unit(0.03, 0.4),
    unitTooltip: place(1, 0.86),
    castBar: place(0.5, 0.78),
    chat: place(0, 1),
    launcher: place(1, 1),
    playerBuffs: place(0.985, 0.02),
    playerDebuffs: place(0.985, 0.23),
    controlAlert: place(0.5, 0.36),
    performance: { ...place(0.78, 0.005), visible: false },
  };
  const bars = defaultConfig().bars.map((bar, index) => ({
    ...bar,
    rows: index + 1,
    layout: { ...place(index ? 1 : 0.5, 0.92), background: 0 },
  }));
  const saved = { ...defaultConfig(), frames, bars, nameplateStyle: { stacking: "overlap" } };

  it("keeps every place, untouched or not", () => {
    const loaded = validateConfig(JSON.parse(JSON.stringify(saved)));
    expect(loaded.frames).toEqual(frames);
    expect(loaded.bars).toEqual(bars);
    expect(loaded.nameplateStyle.stacking).toBe("overlap");
    // One frame moved, one missing (a profile from before that frame).
    const { castBar: _, ...older } = { ...frames, team: unit(0.4, 0.6) };
    expect(validateConfig({ ...saved, frames: older }).frames).toEqual({
      ...frames,
      team: unit(0.4, 0.6),
    });
  });

  it("switches classes and back at its own places", () => {
    const bloodbinder = switchClassBars(validateConfig(saved), "bloodbinder");
    expect(bloodbinder.bars.map((bar) => bar.layout.y)).toEqual([0.92, 0.92, 0.8]);
    expect(switchClassBars(bloodbinder, "test").bars).toEqual(bars);
  });

  it("stands where it stood, and a default place becomes plain on a move", () => {
    const screen = { width: 1256, height: 696 };
    const size = { width: 336, height: 34 };
    const bar = defaultConfig().frames.castBar;
    const at = position(bar, screen, size);
    expect(at).toEqual({ left: 460, top: 696 - 34 - 192 });
    // The px follow the interface scale, and never push a frame off screen.
    expect(position({ ...bar, scale: 1.5 }, screen, size, 1.5).top).toBe(696 - 51 - 288);
    expect(position(bar, { width: 1256, height: 100 }, size).top).toBe(0);
    const plain = anchorAt(bar, at.left, at.top, screen, size);
    expect(plain).not.toHaveProperty("px");
    expect(position(plain, screen, size)).toEqual(at);
  });
});
