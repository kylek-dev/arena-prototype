// Item icons (ADR 0153): an item's painted icon, looked up by the door's
// `icon` field (a path under `assets/icons/`, as the catalogue's
// `infusions/<id>`) or else by the item's own id, among the prepared files in
// `assets/icons/items/` (dyes and banners, `--manifest assets/icons/items.json`)
// and `assets/icons/infusions/` (ADR 0150), each `<name>-{128,256}.webp`. An item without one is drawn as a
// tile: an infusion in its own light's colours, anything else in its
// rarity's.

import { iconImage, SPELLS, type SpellIconImage } from "./abilities/catalog";
import type { Item } from "./rewards";

/** The prepared item icons, by path; Vite fingerprints the URLs. */
const ITEM_FILES = import.meta.glob(
  ["../../../assets/icons/items/*.webp", "../../../assets/icons/infusions/*.webp"],
  {
    eager: true,
    query: "?url",
    import: "default",
  },
) as Record<string, string>;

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
 * assets/data/visuals/infusions/ (`[glows.<id>]`); a unit test keeps the two
 * the same. */
export type InfusionTint = { core: string; glow: string; accent: string };
export const INFUSION_TINTS: Record<string, InfusionTint> = {
  "glow-ember-temper": { core: "gold-5", glow: "ember-4", accent: "obsidian-3" },
  "glow-rime-whisper": { core: "sky-7", glow: "sky-4", accent: "night-3" },
  "glow-crimson-oath": { core: "ember-6", glow: "ember-3", accent: "obsidian-2" },
  "glow-hollow-star": { core: "sand-8", glow: "gold-4", accent: "obsidian-1" },
  "glow-whetstone-gleam": { core: "sky-8", glow: "stone-7", accent: "obsidian-5" },
  "glow-adders-weep": { core: "leaf-6", glow: "leaf-4", accent: "leaf-1" },
  "glow-ashen-shroud": { core: "gold-5", glow: "ember-4", accent: "obsidian-3" },
  "glow-scrivened-steel": { core: "gold-6", glow: "gold-4", accent: "obsidian-3" },
  "glow-hoarfrost-creep": { core: "sky-7", glow: "stone-6", accent: "night-2" },
  "glow-cinder-fissure": { core: "gold-5", glow: "ember-4", accent: "obsidian-3" },
  "glow-thunder-vein": { core: "sky-8", glow: "sky-4", accent: "obsidian-3" },
  "glow-levin-edge": { core: "leaf-7", glow: "leaf-5", accent: "obsidian-3" },
  "glow-geodeheart": { core: "arcane-6", glow: "arcane-4", accent: "obsidian-7" },
  "glow-wandering-moons": { core: "sky-8", glow: "sky-5", accent: "night-4" },
  "glow-pale-procession": { core: "leaf-7", glow: "leaf-4", accent: "leaf-1" },
  "glow-starless-maw": { core: "sky-8", glow: "arcane-4", accent: "obsidian-1" },
  "glow-vigil-dawn": { core: "sand-8", glow: "gold-4", accent: "obsidian-3" },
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
