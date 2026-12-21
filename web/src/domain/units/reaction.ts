import type { Entity } from "./selection";
import type { UnitRoster } from "./tags";

/**
 * How a unit stands toward the player, which decides what a right-click
 * on it does (ADR 0146): `self` and `friendly` target it, `hostile`
 * targets it and starts the attack. Non-player characters will add their
 * own kinds here (a vendor to buy from, someone to talk to), each with its
 * own interaction in `interact`.
 */
export type Reaction = "self" | "friendly" | "hostile";

/** `unit`'s reaction to the player in `roster`; `null` for a unit the
 * roster does not hold. */
export function reactionTo(unit: Entity, roster: UnitRoster): Reaction | null {
  if (unit.id === roster.player.id) return "self";
  if (roster.opponents.some((other) => other.id === unit.id)) return "hostile";
  if (roster.team.some((other) => other.id === unit.id)) return "friendly";
  const summon = roster.summons?.find((other) => other.id === unit.id);
  if (summon) return summon.friendly ? "friendly" : "hostile";
  return null;
}
