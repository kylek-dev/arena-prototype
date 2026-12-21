import { titledName } from "../cosmetics";
import { shortName, type Entity } from "./selection";
import { resolveUnit, type UnitRoster } from "./tags";

export type NameplateProjection = {
  tag: "Player" | `Opponent${1 | 2 | 3}` | `Team${1 | 2 | 3}` | `Summon${number}`;
  x: number;
  y: number;
};

export function visibleNameplates(
  projections: readonly NameplateProjection[],
  roster: UnitRoster,
  preferences: { enemy: boolean; friendly: boolean },
  spectating = false,
) {
  return projections.flatMap((projection) => {
    const unit = resolveUnit(projection.tag, roster);
    // A summon's side is its own (ADR 0111): smaller, in its team's colour.
    const summon = roster.summons?.find((entry) => entry.tag === projection.tag);
    const friendly = summon
      ? summon.friendly
      : projection.tag === "Player" || projection.tag.startsWith("Team");
    if (
      !preferences[friendly ? "friendly" : "enemy"] ||
      !unit ||
      (!spectating && unit.id === roster.player.id)
    )
      return [];
    return [{ ...projection, unit, friendly, summon: !!summon }];
  });
}

/** A name over a character's head (ADR 0151): its display name and title,
 * at the unit's plate anchor, in its side's colour. */
export type HeadName = {
  key: string;
  x: number;
  y: number;
  text: string;
  friendly: boolean;
};

/** The name a character shows over its head and in its tooltip: its
 * display name (a handle cut to its name part) with its title in place. */
export function headNameText(unit: Pick<Entity, "name" | "handle" | "title">) {
  return titledName(shortName(unit), unit.title);
}

/** Which names stand over characters' heads (ADR 0151), and where: each
 * projected character's (never a summon's), and the player's own when
 * chosen. Projections are the engine's plate anchors, which leave out
 * units hidden in stealth (ADR 0112), so a hidden unit's name is never
 * shown nor its place given away. A unit whose plate is drawn shows its
 * name on the plate instead (`platedNames`), so it is left out here. */
export function headNames(
  projections: readonly NameplateProjection[],
  own: { x: number; y: number } | null | undefined,
  roster: UnitRoster,
  preferences: {
    names: { own: boolean; others: boolean };
    plates: { enemy: boolean; friendly: boolean };
  },
  spectating = false,
): HeadName[] {
  const names: HeadName[] = [];
  if (preferences.names.others) {
    for (const projection of projections) {
      if (roster.summons?.some((entry) => entry.tag === projection.tag)) continue;
      const unit = resolveUnit(projection.tag, roster);
      if (!unit || (!spectating && unit.id === roster.player.id)) continue;
      const friendly = projection.tag === "Player" || projection.tag.startsWith("Team");
      if (preferences.plates[friendly ? "friendly" : "enemy"]) continue;
      names.push({
        key: projection.tag,
        x: projection.x,
        y: projection.y,
        text: headNameText(unit),
        friendly,
      });
    }
  }
  if (preferences.names.own && own && !spectating)
    names.push({
      key: "own",
      x: own.x,
      y: own.y,
      text: headNameText(roster.player),
      friendly: true,
    });
  return names;
}
