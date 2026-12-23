import catalogue from "../../../crates/arena-world/src/economy/catalogue.json";
import { type Item, type ItemKind, RARITIES, type Rarity } from "./rewards";

/** An item and whether the player has it. */
export type Listed = Item & { owned: boolean };

/** Every item the game ships, as the page was built. */
const SHIPPED: readonly Item[] = (
  catalogue.items as (Pick<Item, "id" | "name" | "icon" | "position"> & {
    kind: string;
    rarity: string;
    spell?: string;
  })[]
).map(({ id, name, icon, position, kind, rarity, spell }) => ({
  id,
  name,
  kind: kind as ItemKind,
  rarity: rarity as Rarity,
  spell: spell ?? null,
  ...(icon && { icon }),
  ...(position && { position }),
}));

/** The one list a tab shows (ADR 0153): what is owned first, then what is
 * not; each from the rarest down, then by name. `items` are the owned ones,
 * which may be newer than this page; `kind` keeps one kind. */
export function listed(items: readonly Item[], kind?: ItemKind): Listed[] {
  const mine = new Set(items.map((item) => item.id));
  return [
    ...items.map((item) => ({ ...item, owned: true })),
    ...SHIPPED.filter((item) => !mine.has(item.id)).map((item) => ({ ...item, owned: false })),
  ]
    .filter((item) => !kind || item.kind === kind)
    .sort(
      (a, b) =>
        Number(b.owned) - Number(a.owned) ||
        RARITIES.indexOf(b.rarity) - RARITIES.indexOf(a.rarity) ||
        a.name.localeCompare(b.name),
    );
}
