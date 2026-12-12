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
};

const at = (value: number, max: number, alert: Alert) =>
  alert.enabled && max > 0 && value / max <= alert.threshold / 100;

/** A living, connected unit at or below the low health threshold. */
export function isLowHealth(unit: Unit | null, alert: Alert = DEFAULT_ALERTS.lowHealth) {
  return !!unit && !unit.disconnected && unit.health > 0 && at(unit.health, unit.maxHealth, alert);
}

/** A living, connected unit with a resource at or below the low resource
 * threshold (units without a resource, or without its maximum, never
 * alert). */
export function isLowResource(unit: Unit | null, alert: Alert = DEFAULT_ALERTS.lowResource) {
  return (
    !!unit &&
    !unit.disconnected &&
    unit.health > 0 &&
    typeof unit.resource === "number" &&
    typeof unit.maxResource === "number" &&
    at(unit.resource, unit.maxResource, alert)
  );
}
