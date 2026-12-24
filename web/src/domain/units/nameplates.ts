import { titledName } from "../cosmetics";
import { shortName, type Entity } from "./selection";
import { resolveUnit, type UnitRoster } from "./tags";

export type NameplateProjection = {
  tag: "Player" | `Opponent${1 | 2 | 3}` | `Team${1 | 2 | 3}` | `Summon${number}`;
  x: number;
  y: number;
  /** How tall one metre stands at the anchor, as a share of the viewport's
   * height; absent from older engines. */
  metre?: number;
};

/** How tall a name over a head is in the world (m): it keeps that size
 * beside the body at any zoom (the user's wish, 2026-12-22). About 15 px at
 * the default camera distance and field of view. */
export const HEAD_NAME_METRES = 0.18;
/** The smallest a name is drawn (px): farther off it stops shrinking with
 * the body and stays readable, rather than vanish (the user, 2026-12-22:
 * the training dummies' names went at a distance). */
export const HEAD_NAME_MIN_PX = 9;

/** A name's size on screen (px) for a unit `metre` tall per metre on a
 * viewport `height` px high, times the name size setting (`size`), never
 * under `HEAD_NAME_MIN_PX`; `undefined` with no measure (an older engine,
 * which keeps the fixed size). */
export function headNamePx(
  metre: number | undefined,
  height: number,
  size = 1,
): number | undefined {
  if (metre === undefined || !(metre > 0) || !(height > 0)) return undefined;
  return Math.max(HEAD_NAME_MIN_PX, HEAD_NAME_METRES * size * metre * height);
}

/** How wide a nameplate is in the world (m): like names, plates keep their
 * size beside the body at any zoom (the user, 2026-12-22). About its drawn
 * 92 px at the default camera distance and field of view. */
export const PLATE_METRES = 1.1;
/** A plate's world size never draws it smaller or larger than this many
 * times its base size: far off it stays usable, close up it stays sane. */
export const PLATE_WORLD_SCALE = { min: 0.5, max: 3 } as const;

/** The scale a plate `width` px wide at base is drawn at for a unit
 * `metre` tall per metre on a viewport `height` px high; `undefined` with
 * no measure (an older engine: the interface scale applies instead). */
export function plateWorldScale(
  metre: number | undefined,
  height: number,
  width: number,
): number | undefined {
  if (metre === undefined || !(metre > 0) || !(height > 0) || !(width > 0)) return undefined;
  const scale = (PLATE_METRES * metre * height) / width;
  return Math.min(PLATE_WORLD_SCALE.max, Math.max(PLATE_WORLD_SCALE.min, scale));
}

/** Which of the plates and names drawn lies over which where they meet:
 * the nearer unit's over the farther's, whatever order they come in (a far
 * dummy's empty bar lay across the near one's name; the user,
 * 2026-12-24), and the target's plate over all. A z-index from 1 for each
 * key; units with no measure (an older engine) lie at the back. */
export function depthOrder(
  drawn: readonly { key: string; metre?: number; first?: boolean }[],
): Map<string, number> {
  const order = [...drawn].sort(
    (a, b) =>
      Number(a.first ?? false) - Number(b.first ?? false) || (a.metre ?? 0) - (b.metre ?? 0),
  );
  return new Map(order.map(({ key }, i) => [key, i + 1]));
}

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
 * at the unit's plate anchor, coloured by who it is (`headNameKind`). */
export type HeadName = {
  key: string;
  x: number;
  y: number;
  text: string;
  friendly: boolean;
  /** A player's (with a handle), not a dummy's or another character's. */
  player: boolean;
  /** The anchor's metre on screen (`NameplateProjection.metre`). */
  metre?: number;
};

/** Which colour a name over a head takes (the user's rule, 2026-12-22):
 * a friendly player's light blue, a friendly character's that no player
 * plays green, and every enemy's red. */
export function headNameKind(friendly: boolean, unit: Pick<Entity, "handle">) {
  if (!friendly) return "enemy" as const;
  return unit.handle ? ("player" as const) : ("npc" as const);
}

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
  own: { x: number; y: number; metre?: number } | null | undefined,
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
        player: Boolean(unit.handle),
        ...(projection.metre !== undefined ? { metre: projection.metre } : {}),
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
      player: true,
      ...(own.metre !== undefined ? { metre: own.metre } : {}),
    });
  return names;
}
