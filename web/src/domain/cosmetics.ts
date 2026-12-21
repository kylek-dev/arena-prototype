// Display names, titles and worn weapon glows relayed by the world server
// (ADR 0151, ADR 0150 amended): one entry per local actor, set by the front
// door and signed into tickets, never a client's claim. The relay carries
// ids only; the page looks titles up in the shipped catalogue. Parsing is
// strict so a malformed relay shows nothing.

import catalogue from "../../../crates/arena-world/src/economy/catalogue.json";
import type { Snapshot } from "../bridge/snapshot";

/** Where a title stands beside the name (ADR 0151): "Arena Veteran Rook"
 * or "Rook the Steady". */
export type TitlePosition = "prefix" | "suffix";
export type UnitTitle = { name: string; position: TitlePosition };
export type SeatCosmetics = {
  /** The display name, or `null` (a seat whose ticket named nobody). */
  name: string | null;
  /** The equipped title's catalogue id, or `null`. */
  title: string | null;
  /** Worn weapon glows by `"<class id>.main" | ".off"`: catalogue ids. */
  glows: Record<string, string>;
};

/** A display name: a handle name's rules (3–16 ASCII letters and digits,
 * starting with a letter), so never a space, `#` or a fake title. */
const DISPLAY_NAME = /^[A-Za-z][A-Za-z0-9]{2,15}$/;
/** A catalogue item id (`arena_protocol::is_item_id`). */
const ITEM_ID = /^[a-z][a-z0-9-]{0,31}$/;
/** A weapon a glow is worn on: a class id and its hand. */
const WEAPON = /^[a-z][a-z0-9_]{0,31}\.(main|off)$/;
/** Most fighters a match has (3v3), and a hub world (ADR 0057). */
const MAX_FIGHTERS = 6;
const MAX_WORLD_FIGHTERS = 64;
/** Two hands for each class, at most (`arena_protocol::MAX_WORN_GLOWS`). */
const MAX_GLOWS = 32;
const relayLength = (length: number) =>
  (length >= 2 && length <= MAX_FIGHTERS && length % 2 === 0) ||
  (length >= 1 && length <= MAX_WORLD_FIGHTERS);

export function isDisplayName(value: unknown): value is string {
  return typeof value === "string" && DISPLAY_NAME.test(value);
}

type CatalogueItem = { id: string; kind: string; name: string; position?: string };
/** Every shipped title by id, with its place beside the name. */
const TITLES: ReadonlyMap<string, UnitTitle> = new Map(
  (catalogue.items as CatalogueItem[])
    .filter(
      (item) => item.kind === "title" && (item.position === "prefix" || item.position === "suffix"),
    )
    .map((item) => [item.id, { name: item.name, position: item.position as TitlePosition }]),
);

/** The shipped title `id` names, or `null` for none or one this page does
 * not know (a newer catalogue): an unknown title shows nothing. */
export function titleOf(id: string | null | undefined): UnitTitle | null {
  return id ? (TITLES.get(id) ?? null) : null;
}

/** A name with its title in its place: "Arena Veteran Rook", "Rook the
 * Steady", or the name alone. */
export function titledName(name: string, title: UnitTitle | null | undefined) {
  if (!title) return name;
  return title.position === "prefix" ? `${title.name} ${name}` : `${name} ${title.name}`;
}

function parseSeat(raw: unknown): SeatCosmetics | null | undefined {
  if (raw === null) return null;
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return undefined;
  const v = raw as Record<string, unknown>;
  if (v.name !== null && !isDisplayName(v.name)) return undefined;
  if (v.title !== null && (typeof v.title !== "string" || !ITEM_ID.test(v.title))) return undefined;
  if (!v.glows || typeof v.glows !== "object" || Array.isArray(v.glows)) return undefined;
  const glows = Object.entries(v.glows as Record<string, unknown>);
  if (
    glows.length > MAX_GLOWS ||
    !glows.every(
      ([weapon, glow]) => WEAPON.test(weapon) && typeof glow === "string" && ITEM_ID.test(glow),
    )
  )
    return undefined;
  return {
    name: v.name as string | null,
    title: v.title as string | null,
    glows: Object.fromEntries(glows) as Record<string, string>,
  };
}

/** The relay from `onCosmetics`: `null` outside a match, when no seat has
 * any, or when malformed; otherwise each actor's, or `null` for one with
 * none (a training enemy, a seat not joined yet). */
export function parseCosmetics(raw: unknown): (SeatCosmetics | null)[] | null {
  if (!Array.isArray(raw) || !relayLength(raw.length)) return null;
  const seats = raw.map(parseSeat);
  return seats.every((seat) => seat !== undefined) ? (seats as (SeatCosmetics | null)[]) : null;
}

/** Whether a per-actor relay of `length` entries fits `roster` (as
 * `withHandles`). */
function fits(roster: readonly { actor: number }[], length: number) {
  return roster.length === length || roster.every((unit) => unit.actor < length);
}

/** Names a network match's fighters by their display names and gives them
 * their titles (ADR 0151): `name` becomes the display name everywhere the
 * game world names a unit (frames, plates, the log, the scoreboard), while
 * `handle` keeps the full `Name#number` for what needs the account (whispers,
 * invites, friends). Practice, a missing relay or one that does not fit the
 * roster changes nothing. Apply after `withHandles`. */
export function withCosmetics(
  snapshot: Snapshot,
  cosmetics: readonly (SeatCosmetics | null)[] | null,
): Snapshot {
  const roster = snapshot.roster;
  if (!snapshot.networked || !roster || !cosmetics || !fits(roster, cosmetics.length))
    return snapshot;
  const styled = roster.map((unit) => {
    const seat = cosmetics[unit.actor];
    if (!seat) return unit;
    const title = titleOf(seat.title);
    return {
      ...unit,
      name: seat.name ?? unit.name,
      ...(title ? { title } : {}),
    };
  });
  const of = (actor: number) => styled.find((unit) => unit.actor === actor);
  const player = of(0);
  const target = of(1);
  return {
    ...snapshot,
    roster: styled,
    player: {
      ...snapshot.player,
      name: player?.name ?? snapshot.player.name,
      ...(player?.title ? { title: player.title } : {}),
    },
    target: {
      ...snapshot.target,
      name: target?.name ?? snapshot.target.name,
      ...(target?.title ? { title: target.title } : {}),
    },
  };
}
