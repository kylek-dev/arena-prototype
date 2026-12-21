// Item icons (ADR 0153): an item's painted icon, looked up by the door's
// `icon` field or else by the item's own id, among the prepared files in
// `assets/icons/items/<icon>-{128,256}.webp` (scripts/prepare_icons.py with
// `--manifest assets/icons/items.json`). An item without one is drawn as a
// tile: an infusion in its own light's colours, anything else in its
// rarity's.

import { iconImage, SPELLS, type SpellIconImage } from "./abilities/catalog";
import type { Item } from "./rewards";

/** The prepared item icons, by path; Vite fingerprints the URLs. */
const ITEM_FILES = import.meta.glob("../../../assets/icons/items/*.webp", {
  eager: true,
  query: "?url",
  import: "default",
}) as Record<string, string>;

/** The painted icon of `item` at 1x and 2x, when one is prepared; a spell
 * look without one of its own shows its spell's icon. */
export function itemIcon(
  item: Pick<Item, "id" | "icon"> & Partial<Pick<Item, "kind" | "spell">>,
  files: Record<string, string> = ITEM_FILES,
): SpellIconImage | undefined {
  const own = (item.icon && iconImage(item.icon, files)) || iconImage(item.id, files);
  if (own || item.kind !== "spell_look" || !item.spell) return own;
  return Object.values(SPELLS).find((spell) => spell.name === item.spell)?.icon;
}

/** An infusion's light as palette swatches: its `tint` in
 * assets/data/visuals.toml (`[glows.<id>]`); a unit test keeps the two
 * the same. */
export type InfusionTint = { core: string; glow: string; accent: string };
export const INFUSION_TINTS: Record<string, InfusionTint> = {
  "glow-ember-temper": { core: "gold-5", glow: "ember-4", accent: "ember-2" },
  "glow-rime-whisper": { core: "sky-8", glow: "sky-5", accent: "sky-7" },
  "glow-crimson-oath": { core: "ember-6", glow: "ember-3", accent: "obsidian-2" },
  "glow-hollow-star": { core: "sky-8", glow: "arcane-4", accent: "obsidian-1" },
};

/** The CSS custom properties an icon tile reads for an infusion without a
 * painted icon: its light's three swatches. */
export function infusionTileStyle(id: string): Record<string, string> | undefined {
  const tint = INFUSION_TINTS[id];
  if (!tint) return undefined;
  return {
    "--tile-core": `var(--pal-${tint.core})`,
    "--tile-glow": `var(--pal-${tint.glow})`,
    "--tile-accent": `var(--pal-${tint.accent})`,
  };
}
