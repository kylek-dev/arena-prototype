/**
 * Tab targeting: which enemy Tab (and Shift+Tab) selects.
 *
 * Tab looks only inside a cone in front of the camera, never across the
 * whole screen: turning the camera (or the character, which turns it)
 * changes which enemies are in it. Inside the cone, Tab steps through the
 * enemies nearest first and Shift+Tab steps back. With nobody in the cone,
 * Tab steps through every enemy in range the same way, so it finds the
 * nearest one beside or behind the player. Holding Tab while turning
 * the camera keeps moving the target onto the enemy nearest the middle of
 * the cone; releasing Tab leaves it there.
 *
 * Positions are the engine's ground positions in millimetres; the camera's
 * yaw is in radians about +Y, 0 looking down −Z (as in the client), so its
 * forward direction on the ground is (−sin yaw, −cos yaw).
 */

/** Half the cone's width: 45° either side of where the camera looks. */
export const TAB_CONE_HALF_ANGLE = Math.PI / 4;
/** How far Tab looks (mm): across the arena floor (108 × 84 m), not just
 * the longest spell range (40 m): an enemy in view is worth targeting
 * before it is in reach, and the nearest still comes first. */
export const TAB_RANGE_MM = 100_000;
/** How long Tab must be held before turning the camera moves the target. */
export const TAB_HOLD_MS = 250;
/** How far (radians, about 3°) the camera must turn during a hold before
 * the target follows it, so a slow press without turning still steps. */
export const TAB_HOLD_TURN = 0.05;

/** `rank`: lower first, before distance (a summon after the players, ADR
 * 0111); 0 when absent. */
export type TabCandidate = { id: string; x: number; z: number; rank?: number };
export type TabView = { x: number; z: number; yaw: number };

/** The candidates inside the cone and in range, nearest first (ties: the
 * one nearer the middle, then by id, so the order never flickers). */
export function inCone(
  view: TabView,
  candidates: readonly TabCandidate[],
  halfAngle = TAB_CONE_HALF_ANGLE,
  range = TAB_RANGE_MM,
) {
  const fx = -Math.sin(view.yaw);
  const fz = -Math.cos(view.yaw);
  return candidates
    .flatMap((unit) => {
      const dx = unit.x - view.x;
      const dz = unit.z - view.z;
      const distance = Math.hypot(dx, dz);
      if (distance > range) return [];
      // A unit standing on the player is straight ahead.
      const angle = distance === 0 ? 0 : Math.acos(clampUnit((dx * fx + dz * fz) / distance));
      return angle <= halfAngle ? [{ id: unit.id, distance, angle, rank: unit.rank ?? 0 }] : [];
    })
    .sort(
      (a, b) =>
        a.rank - b.rank || a.distance - b.distance || a.angle - b.angle || compare(a.id, b.id),
    );
}

/** The enemy Tab (`step` 1) or Shift+Tab (`step` −1) selects: the next
 * (or previous) in the cone after the current target, wrapping. A target
 * outside the cone (or none) starts from the nearest (Tab) or the farthest
 * (Shift+Tab). An empty cone widens to every enemy in range, all around
 * the player; `null` when there is none: the target stays. */
export function stepTarget(
  view: TabView,
  candidates: readonly TabCandidate[],
  current: string | null,
  step: 1 | -1,
): string | null {
  let ordered = inCone(view, candidates);
  if (!ordered.length) ordered = inCone(view, candidates, Math.PI);
  if (!ordered.length) return null;
  const index = ordered.findIndex((unit) => unit.id === current);
  if (index < 0) return ordered[step > 0 ? 0 : ordered.length - 1].id;
  return ordered[(index + step + ordered.length) % ordered.length].id;
}

/** While Tab is held: the enemy in the cone nearest its middle (ties: the
 * nearer one), or `null` when the cone is empty. */
export function centredTarget(view: TabView, candidates: readonly TabCandidate[]) {
  const [best] = inCone(view, candidates).sort(
    (a, b) =>
      a.rank - b.rank || a.angle - b.angle || a.distance - b.distance || compare(a.id, b.id),
  );
  return best?.id ?? null;
}

const clampUnit = (v: number) => Math.min(1, Math.max(-1, v));
const compare = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);
