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
