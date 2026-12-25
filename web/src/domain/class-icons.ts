// A class's passives, with what they do (ADR 0121), and its painted icons
// beside its abilities' (ADR 0120, amended in Phase 3 step d): its passives'
// icons and its emblem, from the class table. Each falls back when its files
// are not prepared: a passive to a text symbol, an emblem to nothing (the
// class's name stands alone).

import type { ClassRow } from "../generated/spells.js";
import { iconImage, type SpellIconImage } from "./abilities/catalog";
import { passiveText } from "./abilities/tooltip-template";

/** Shown for a passive without a prepared icon; text presentation (U+FE0E),
 * never colour emoji. */
export const PASSIVE_SYMBOL = "◈︎";

/** One passive as the page shows it: its name, its icon or symbol and what
 * it does. */
export type PassiveMeta = {
  id: string;
  name: string;
  symbol: string;
  icon?: SpellIconImage;
  text?: string;
};

/** The passives of a class row (those of the classes it includes first),
 * each with its prepared icon when both sizes exist, else its symbol.
 * `files` stands in for the prepared icons in tests. */
export function passivesOf(
  row: Pick<ClassRow, "passives">,
  files?: Record<string, string>,
): PassiveMeta[] {
  return row.passives.map((passive) => {
    const meta: PassiveMeta = { id: passive.id, name: passive.name, symbol: PASSIVE_SYMBOL };
    const icon = iconImage(passive.icon, files);
    if (icon) meta.icon = icon;
    const text = passiveText(passive);
    if (text) meta.text = text;
    return meta;
  });
}

/** The class's emblem (`emblem` in its class file) when both sizes are
 * prepared; otherwise none, and the class shows its name alone. */
export function classEmblem(
  row: Pick<ClassRow, "emblem">,
  files?: Record<string, string>,
): SpellIconImage | undefined {
  return iconImage(row.emblem, files);
}
