import { clamp } from "./model";

/** What hangs on a unit frame and can be placed on its own (ADR 0202). */
export type FramePart = "castBar" | "buffs" | "debuffs" | "dr" | "combat" | "pets";
/** The placed frames that have parts. */
export type PartFrame = "player" | "target" | "focus" | "team" | "opponents";
/** The side a row of icons grows towards. */
export type Grow = "left" | "right";
/** One part's place: `x`/`y` px from its built-in place, before the frame's
 * own scale, so it follows the frame whatever its size. */
export type PartLayout = {
  x: number;
  y: number;
  scale: number;
  visible: boolean;
  /** Icon rows only; absent, the frame's own side. */
  grow?: Grow;
};
/** Only the parts the player changed: an absent one is at its built-in
 * place, so a layout saved before parts looks as it did. */
export type FrameParts = Partial<Record<FramePart, PartLayout>>;

export const FRAME_PARTS: Record<PartFrame, readonly FramePart[]> = {
  // The cast bar only while it is attached to the frame (`partsOf`).
  player: ["castBar", "pets", "combat"],
  target: ["castBar", "buffs", "debuffs", "combat", "dr"],
  focus: ["castBar", "buffs", "debuffs", "combat", "dr"],
  team: ["castBar", "buffs", "debuffs", "combat"],
  opponents: ["castBar", "buffs", "debuffs", "combat", "dr"],
};
export const PART_OFFSET = { x: 480, y: 320 } as const;
export const PART_SCALE = { min: 0.6, max: 1.8, step: 0.05 } as const;

/** The px between two frames of a list. The default keeps the room a cast
 * bar needs under each frame. */
export const LIST_GAP = { min: 0, max: 160, initial: 41 } as const;

export function isPartFrame(id: string | null): id is PartFrame {
  return id !== null && Object.hasOwn(FRAME_PARTS, id);
}
export function isList(id: string | null): id is "team" | "opponents" {
  return id === "team" || id === "opponents";
}
/** The parts frame `id` has now. */
export function partsOf(id: PartFrame, castBarAttached: boolean): readonly FramePart[] {
  return id === "player" && !castBarAttached
    ? FRAME_PARTS.player.filter((part) => part !== "castBar")
    : FRAME_PARTS[id];
}
/** Rows of icons, which can grow to either side. */
export const growsIcons = (part: FramePart) =>
  part === "buffs" || part === "debuffs" || part === "dr";
/** The side a part's icons grow towards at its built-in place. */
export function builtInGrow(id: PartFrame, part: FramePart): Grow {
  return id === "opponents" || part === "dr" ? "left" : "right";
}
/** A part at its built-in place. Diminishing returns are off on the target
 * and focus frames: the enemy frames show them. */
export function builtInPart(id: PartFrame, part: FramePart): PartLayout {
  return { x: 0, y: 0, scale: 1, visible: part !== "dr" || id === "opponents" };
}
export function partOf(parts: FrameParts | undefined, id: PartFrame, part: FramePart): PartLayout {
  return parts?.[part] ?? builtInPart(id, part);
}

/** A part's place kept within reach of its frame. */
export function clampPart(part: PartLayout): PartLayout {
  return {
    ...part,
    x: Math.round(clamp(part.x, -PART_OFFSET.x, PART_OFFSET.x)),
    y: Math.round(clamp(part.y, -PART_OFFSET.y, PART_OFFSET.y)),
    scale: clamp(part.scale, PART_SCALE.min, PART_SCALE.max),
  };
}

/** Saved parts, checked: unknown ones and broken values are left out, and
 * `undefined` when none is left. */
export function cleanParts(raw: unknown, id: PartFrame): FrameParts | undefined {
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) return undefined;
  const out: FrameParts = {};
  for (const part of FRAME_PARTS[id]) {
    const saved = Object.hasOwn(raw, part) ? (raw as Record<string, unknown>)[part] : undefined;
    if (typeof saved !== "object" || saved === null || Array.isArray(saved)) continue;
    const v = saved as Record<string, unknown>;
    const number = (n: unknown, fallback: number) =>
      typeof n === "number" && Number.isFinite(n) ? n : fallback;
    const clean = clampPart({
      x: number(v.x, 0),
      y: number(v.y, 0),
      scale: number(v.scale, 1),
      visible: typeof v.visible === "boolean" ? v.visible : builtInPart(id, part).visible,
    });
    if (growsIcons(part) && (v.grow === "left" || v.grow === "right")) clean.grow = v.grow;
    out[part] = clean;
  }
  return Object.keys(out).length ? out : undefined;
}

/** A saved list gap, checked; `undefined` for none (the built-in gap). */
export function cleanGap(raw: unknown): number | undefined {
  return typeof raw === "number" && Number.isFinite(raw)
    ? Math.round(clamp(raw, LIST_GAP.min, LIST_GAP.max))
    : undefined;
}

type Size = { width: number; height: number };

/**
 * Snapping a part being moved: its offset goes to the nearest built-in
 * place, edge or middle of the frame within half a step, else to steps
 * counted from the frame's corner. `base` is the part's corner at offset 0,
 * from the frame's corner; all in px before the frame's scale.
 */
export function snapPart(
  offset: { x: number; y: number },
  base: { left: number; top: number },
  size: Size,
  frame: Size,
  step: number,
) {
  const axis = (value: number, origin: number, length: number, room: number) => {
    const near = [0, -origin, room - length - origin, (room - length) / 2 - origin]
      .map((at) => ({ at, away: Math.abs(at - value) }))
      .filter(({ away }) => away <= step / 2)
      .sort((a, b) => a.away - b.away)[0];
    return near ? near.at : Math.round((value + origin) / step) * step - origin;
  };
  return {
    x: axis(offset.x, base.left, size.width, frame.width),
    y: axis(offset.y, base.top, size.height, frame.height),
  };
}
/** The step parts snap by, finer than the screen's grid. */
export const partStep = (grid: number) => Math.max(4, grid / 4);
