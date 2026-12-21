import type { Snapshot } from "../bridge/snapshot";
import { nextTarget, type Entity } from "../domain/units/selection";
import {
  centredTarget,
  stepTarget,
  TAB_HOLD_MS,
  TAB_HOLD_TURN,
  type TabCandidate,
  type TabView,
} from "../domain/units/tab-targeting";
import { engine, focus } from "../state/session";
import { interactEntity, unitRoster } from "./commands";

/** The living enemies, with where they stand when the engine says so:
 * the players, then the enemy summons and companions that may be targeted
 * (ADR 0111), ranked after them. */
function enemies(s: Snapshot): (Entity & { x?: number; z?: number; rank?: number })[] {
  const roster = unitRoster(s, focus.get());
  const summons = (roster.summons ?? [])
    .filter((unit) => !unit.friendly && !unit.untargetable)
    .map((unit) => ({ ...unit, rank: 1 }));
  return [...roster.opponents, ...summons].filter((unit) => unit.health > 0);
}

function view(s: Snapshot): TabView {
  return { x: s.player.x, z: s.player.z, yaw: s.camera.yaw };
}

function candidates(s: Snapshot): TabCandidate[] | null {
  const units = enemies(s);
  const placed = units.flatMap((unit) =>
    typeof unit.x === "number" && typeof unit.z === "number"
      ? [{ id: unit.id, x: unit.x, z: unit.z, rank: unit.rank ?? 0 }]
      : [],
  );
  // Older engines report no positions: fall back to cycling every enemy.
  return placed.length === units.length && units.length ? placed : null;
}

/** Tab (`step` 1) or Shift+Tab (`step` −1): the next or previous enemy in
 * the cone in front of the camera, else in range around the player (see
 * `domain/units/tab-targeting.ts`). Whether it asked for a new target. */
export function tabTarget(s: Snapshot, step: 1 | -1) {
  const current = unitRoster(s, focus.get()).target?.id ?? null;
  const placed = candidates(s);
  let id: string | null;
  if (placed) id = stepTarget(view(s), placed, current, step);
  else {
    const ids = enemies(s).map((unit) => unit.id);
    id = step > 0 ? nextTarget(ids, current) : previousId(ids, current);
  }
  if (!id || id === current) return false;
  interactEntity(id, "target");
  return true;
}

/** Before a harmful spell (an "Enemy" one): without a living enemy
 * targeted (none, a dead one or a friend), targets one as Tab does, so the
 * press casts at it. Whether it asked for a new target; the engine applies
 * it before the cast on the same input frame. */
export function targetEnemyFor(s: Snapshot) {
  const target = unitRoster(s, focus.get()).target;
  if (target && enemies(s).some((unit) => unit.id === target.id)) return false;
  return tabTarget(s, 1);
}

function previousId(ids: string[], current: string | null) {
  const ordered = [...ids].sort();
  if (!ordered.length) return null;
  const index = ordered.indexOf(current ?? "");
  return ordered[index < 0 ? ordered.length - 1 : (index - 1 + ordered.length) % ordered.length];
}

let stopHold: (() => void) | null = null;

/** Ends a Tab hold now (input cancelled: blur, a menu, a reset). */
export function stopTabHold() {
  stopHold?.();
}

/** After a Tab press: once the key has been held for {@link TAB_HOLD_MS}
 * and the camera has turned by {@link TAB_HOLD_TURN} since the press, every
 * new snapshot moves the target onto the enemy nearest the middle of the
 * cone, so turning the camera picks one; releasing the key keeps the last.
 * A slow press without turning keeps the stepped target. */
export function holdTab(held: () => boolean, now: () => number = () => performance.now()) {
  stopHold?.();
  const since = now();
  const yaw = engine.get()?.camera.yaw ?? 0;
  let turned = false;
  const unsubscribe = engine.subscribe(() => {
    if (!held()) {
      stop();
      return;
    }
    const s = engine.get();
    if (!s || s.spectating || now() - since < TAB_HOLD_MS) return;
    turned ||= Math.abs(angleBetween(s.camera.yaw, yaw)) >= TAB_HOLD_TURN;
    const placed = turned ? candidates(s) : null;
    if (!placed) return;
    const id = centredTarget(view(s), placed);
    if (id && id !== unitRoster(s, focus.get()).target?.id) interactEntity(id, "target");
  });
  const stop = () => {
    unsubscribe();
    if (stopHold === stop) stopHold = null;
  };
  stopHold = stop;
}

/** The signed difference between two angles, in (−π, π]. */
function angleBetween(a: number, b: number) {
  const d = (a - b) % (2 * Math.PI);
  return d > Math.PI ? d - 2 * Math.PI : d <= -Math.PI ? d + 2 * Math.PI : d;
}
