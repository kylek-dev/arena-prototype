import { handleName } from "../handles";
import type { ActiveCast } from "../casting";
import type { Aura } from "./auras";
import type { UnitTitle } from "../cosmetics";

/** One of a unit's resources: its data id (`Mana`), value and maximum. */
export type UnitResource = { id: string; value: number; max: number };

export type Entity = {
  id: string;
  name: string;
  health: number;
  maxHealth: number;
  /** Authoritative primary resource, the one spells cost (`0..=maxResource`);
   * absent from older clients. */
  resource?: number;
  maxResource?: number;
  /** Every resource of the unit's class, in the class file's order (ADR
   * 0094); absent from older clients. */
  resources?: UnitResource[];
  gcdRemaining?: number;
  lockoutRemaining?: number;
  /** The school of the unit's longest lockout (ADR 0107), null when none;
   * absent from older engines. */
  lockoutSchool?: string | null;
  /** Authoritative active timed cast; `null` when idle. */
  cast?: ActiveCast | null;
  /** Whether the rules hold the unit in combat (ADR 0112); absent where the
   * player may not know it (an unseen enemy, ADR 0202) and from older
   * engines. */
  inCombat?: boolean;
  /** Buffs and debuffs, in the order they landed (ADR 0064); absent from
   * older engines. */
  auras?: Aura[];
  /** In a network match: the unit's player is not attached (it stands idle). */
  disconnected?: boolean;
  /** A hub world's healing dummy (ADR 0075 amended): a post kept at low
   * health on purpose, so it never raises the low health alert. */
  healingDummy?: boolean;
  /** The Proving Ground's floor names it: its plate shows only while it is
   * the target or under the cursor (ADR 0194). */
  quiet?: boolean;
  /** In a network match: a stealthed enemy beyond its detection radius
   * (ADR 0112). The server sends nothing of where it is or what it does:
   * no plate, and its frame shows it unseen. */
  hidden?: boolean;
  /** A stealthed unit this player sees (itself, a teammate, or an enemy
   * within its detection radius; ADR 0112). */
  stealthed?: boolean;
  /** In a network match: the fighter's relayed `Name#number`, kept for
   * what needs the account (whispers, invites, friends). `name` shows the
   * display name (ADR 0151), or the handle in full without one. */
  handle?: string;
  /** In a network match: the title the fighter's player wears (ADR 0151),
   * shown above its head and in its tooltip, never on unit frames. */
  title?: UnitTitle;
  /** In a network match: the server's admin tag for this fighter's player. */
  admin?: boolean;
  /** The data id of the unit's class (ADR 0095), when the engine names it;
   * the class guide opens on it from the unit's menu (ADR 0124). */
  classId?: string;
};
/** A unit's name for tight spaces (nameplates): its display name, or a
 * handle shown in full cut to its name part. */
export function shortName(unit: Pick<Entity, "name" | "handle">) {
  return unit.handle && unit.name === unit.handle ? handleName(unit.handle) : unit.name;
}
export function reconcileFocus(focus: string | null, entities: Entity[], reset = false) {
  return !reset && entities.some((e) => e.id === focus) ? focus : null;
}
export function nextTarget(ids: string[], current: string | null): string | null {
  const ordered = [...ids].sort();
  return ordered.length ? ordered[(ordered.indexOf(current ?? "") + 1) % ordered.length] : null;
}
