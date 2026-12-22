import { CLASSES, type ClassRow } from "../../generated/spells.js";

/** Low health and low resource alerts (Settings → Interface → General):
 * a unit's frame (and, for health, its nameplate) pulses while it is
 * alive, connected and at or below the threshold's share. */
export type Alert = { enabled: boolean /** percent, 5–50 */; threshold: number };
export type AlertPreferences = { lowHealth: Alert; lowResource: Alert };
export const ALERT_THRESHOLD = { min: 5, max: 50, step: 5 } as const;
export const DEFAULT_ALERTS: AlertPreferences = {
  lowHealth: { enabled: true, threshold: 25 },
  lowResource: { enabled: true, threshold: 20 },
};

type Unit = {
  health: number;
  maxHealth: number;
  resource?: number;
  maxResource?: number;
  disconnected?: boolean;
  healingDummy?: boolean;
  classId?: string;
  resources?: readonly { id: string }[];
};

const at = (value: number, max: number, alert: Alert) =>
  alert.enabled && max > 0 && value / max <= alert.threshold / 100;

/** A living, connected unit at or below the low health threshold. A
 * healing dummy stands at low health on purpose, so it never alerts (the
 * user's report of 2026-12-17: every one of them pulsed all the time). */
export function isLowHealth(unit: Unit | null, alert: Alert = DEFAULT_ALERTS.lowHealth) {
  return (
    !!unit &&
    !unit.disconnected &&
    !unit.healingDummy &&
    unit.health > 0 &&
    at(unit.health, unit.maxHealth, alert)
  );
}

/** Whether a unit's first resource is a pool it spends down: one its
 * class starts full (Mana, Energy). A resource it builds up from empty or
 * part-full (Momentum, Zeal, Flux, Blood...) sits low at rest, so running
 * low is no warning (the user's report of 2026-12-15: the Gladiator's
 * empty Momentum pulsed). True for a unit whose class or resource the
 * tables do not know. */
export function spendsDown(unit: Unit, classes: readonly ClassRow[] = CLASSES) {
  const id = unit.resources?.[0]?.id;
  const row = unit.classId ? classes.find((candidate) => candidate.id === unit.classId) : undefined;
  const kind = id && row ? row.resources.find((candidate) => candidate.id === id) : undefined;
  return !kind || kind.start >= kind.max;
}

/** A living, connected unit with a resource it spends down (see
 * [`spendsDown`]) at or below the low resource threshold (units without a
 * resource, or without its maximum, never alert). */
export function isLowResource(
  unit: Unit | null,
  alert: Alert = DEFAULT_ALERTS.lowResource,
  classes: readonly ClassRow[] = CLASSES,
) {
  return (
    !!unit &&
    spendsDown(unit, classes) &&
    !unit.disconnected &&
    unit.health > 0 &&
    typeof unit.resource === "number" &&
    typeof unit.maxResource === "number" &&
    at(unit.resource, unit.maxResource, alert)
  );
}
