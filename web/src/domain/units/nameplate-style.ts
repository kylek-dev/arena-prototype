/** How nameplates look and behave (Settings → Interface → Nameplates). */
export type NameplateStacking = "overlap" | "stack";
export type EnemyPlateColor = "red" | "orange" | "purple";
export type FriendlyPlateColor = "green" | "blue" | "teal";
export type TargetHighlight = "orbit" | "glow" | "none";
export type NameplateStyle = {
  /** Multiplies the interface scale for nameplates only. */
  scale: number;
  /** `overlap`: each plate over its unit; `stack`: plates that would
   * overlap are pushed upward until none do. */
  stacking: NameplateStacking;
  enemyColor: EnemyPlateColor;
  friendlyColor: FriendlyPlateColor;
  /** How the target's plate is marked: the orbiting light, a steady glow,
   * or nothing beyond the target frame. */
  target: TargetHighlight;
  /** The target's plate is drawn larger. */
  enlargeTarget: boolean;
  /** Other plates fade while there is a target. */
  fadeOthers: boolean;
  /** The player's own buffs and debuffs show over each plate. */
  ownAuras: boolean;
};
export const NAMEPLATE_SCALE = { min: 0.6, max: 1.6, step: 0.05 } as const;
export const DEFAULT_NAMEPLATE_STYLE: NameplateStyle = {
  scale: 1,
  stacking: "overlap",
  enemyColor: "red",
  friendlyColor: "green",
  target: "orbit",
  enlargeTarget: false,
  fadeOthers: false,
  ownAuras: true,
};
/** Each colour choice's bar and spark, from the closed palette. */
export const PLATE_COLORS: Record<
  EnemyPlateColor | FriendlyPlateColor,
  { bar: string; spark: string }
> = {
  red: { bar: "var(--pal-ember-3)", spark: "var(--pal-ember-5)" },
  orange: { bar: "var(--pal-gold-3)", spark: "var(--pal-gold-5)" },
  purple: { bar: "var(--pal-arcane-4)", spark: "var(--pal-arcane-5)" },
  green: { bar: "var(--pal-leaf-4)", spark: "var(--pal-leaf-6)" },
  blue: { bar: "var(--pal-sky-4)", spark: "var(--pal-sky-6)" },
  teal: { bar: "var(--pal-teal-3)", spark: "var(--pal-teal-5)" },
};
/** The scale a targeted plate is drawn at when enlarged. */
export const TARGET_PLATE_SCALE = 1.2;

/** A plate on screen (px): `x`/`y` its bar's bottom centre, `width` its
 * drawn width, `above` how far its bar and name reach above that point and
 * `below` how far anything under the bar (a cast bar, a lockout) hangs. */
export type PlateBox = {
  key: string;
  x: number;
  y: number;
  width: number;
  above: number;
  below: number;
};

/** Plates whose depth order changes by less than this (px) keep the order
 * they had, so two units at about the same depth never trade places frame
 * after frame. */
export const STACK_DEAD_BAND = 8;

/**
 * Stacking: how far (px, zero or negative) each plate moves up so that no
 * two plates' boxes overlap. The plate lowest on screen (usually the nearest
 * unit) keeps its place; each plate above it is pushed up past any plate
 * already placed that it would cover. `previous` is the last frame's order
 * (`order` of the last result): plates keep it unless their heights on
 * screen differ by more than {@link STACK_DEAD_BAND}. A plate is never
 * pushed past the top of the screen.
 */
export function stackPlates(
  plates: readonly PlateBox[],
  gap = 2,
  previous: readonly string[] = [],
): { offsets: Map<string, number>; order: string[] } {
  const byKey = new Map(plates.map((p) => [p.key, p]));
  const compare = (a: string, b: string) =>
    byKey.get(b)!.y - byKey.get(a)!.y || (a < b ? -1 : a > b ? 1 : 0);
  const kept = previous.filter((key) => byKey.has(key));
  const fresh = plates.map((p) => p.key).filter((key) => !kept.includes(key));
  const order = [...kept, ...fresh.sort(compare)];
  // Lowest on screen first; a plate passes the one before it only when
  // clearly lower.
  for (let i = 1; i < order.length; i += 1)
    for (
      let j = i;
      j > 0 && byKey.get(order[j])!.y - byKey.get(order[j - 1])!.y > STACK_DEAD_BAND;
      j -= 1
    )
      [order[j - 1], order[j]] = [order[j], order[j - 1]];
  const placed: { x: number; width: number; top: number; bottom: number }[] = [];
  const offsets = new Map<string, number>();
  for (const key of order) {
    const plate = byKey.get(key)!;
    let y = plate.y;
    // Each push moves strictly upward past one placed plate, so this ends
    // within as many passes as there are plates placed.
    for (let pass = 0; pass <= placed.length; pass += 1) {
      const covered = placed.find(
        (p) =>
          Math.abs(p.x - plate.x) < (p.width + plate.width) / 2 &&
          y + plate.below + gap > p.top &&
          y - plate.above - gap < p.bottom,
      );
      if (!covered) break;
      y = covered.top - gap - plate.below;
    }
    y = Math.max(y, Math.min(plate.y, plate.above));
    placed.push({ x: plate.x, width: plate.width, top: y - plate.above, bottom: y + plate.below });
    offsets.set(key, y - plate.y);
  }
  return { offsets, order };
}
