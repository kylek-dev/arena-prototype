import type { Entity } from "./selection";

/** Units by role: in a match `Team1`–`Team2` and `Opponent1`–`Opponent3`;
 * in a hub world (ADR 0057) up to `Team39` (the other players) and the
 * training enemies as `Opponent1`…; a match's summons and companions
 * (ADR 0111) by their engine actor, `Summon6`… */
export type UnitTag =
  | "Player"
  | "Target"
  | "Focus"
  | `Opponent${number}`
  | `Team${number}`
  | `Summon${number}`;

/** A match's summon or companion as the page lists it (ADR 0111). */
export type SummonUnit = Entity & {
  actor: number;
  tag: `Summon${number}`;
  /** Its unit id in the data (`UNITS`). */
  kind: string;
  /** Its owner's engine actor. */
  owner: number;
  /** On the player's side. */
  friendly: boolean;
  /** "Heel", "Harry", "Guard" or "Hold" for a companion; "Free",
   * "Attack", "Guard" or "Hold" for another summon. */
  order: string;
  companion: boolean;
  /** A killed companion's time until it regrows (ms); 0 while it stands. */
  regrowMs: number;
  /** No one, enemy or ally, can target it (a mirror). */
  untargetable: boolean;
  x: number;
  z: number;
};

export type UnitRoster = {
  player: Entity;
  target: Entity | null;
  focus: string | null;
  opponents: readonly Entity[];
  team: readonly Entity[];
  /** A match's standing summons and companions, both sides (ADR 0111). */
  summons?: readonly SummonUnit[];
};

export function resolveUnit(tag: UnitTag, roster: UnitRoster): Entity | null {
  if (tag === "Player") return roster.player;
  if (tag === "Target") return roster.target;
  if (tag === "Focus")
    return (
      [roster.player, ...roster.opponents, ...roster.team, ...(roster.summons ?? [])].find(
        (unit) => unit.id === roster.focus,
      ) ?? null
    );
  if (tag.startsWith("Summon"))
    return (
      roster.summons?.find((unit) => unit.tag === tag && unit.health > 0 && unit.regrowMs === 0) ??
      null
    );
  const index = Number(tag.replace(/^\D+/, "")) - 1;
  return (tag.startsWith("Opponent") ? roster.opponents : roster.team)[index] ?? null;
}

/** The units a focus may stay on as a snapshot arrives: its players (the
 * roster, or the player and target), and its summons (ADR 0111). */
export function focusableUnits(view: {
  roster?: readonly Entity[];
  player: Entity;
  target: Entity;
  summons?: readonly SummonUnit[];
}): Entity[] {
  return [...(view.roster ?? [view.player, view.target]), ...(view.summons ?? [])];
}
