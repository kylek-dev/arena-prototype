import type { CSSProperties } from "react";
import { infusionTileStyle, itemIcon } from "../../domain/item-icons";
import type { Item } from "../../domain/rewards";

/** An item's square icon (ADR 0153): its painted icon when one is
 * prepared, else a tile in its own light's colours (an infusion) or its
 * rarity's. Decorative: the slot or button around it carries the name. */
export function ItemIcon({
  item,
}: {
  item: Pick<Item, "id" | "icon" | "kind"> & Partial<Pick<Item, "spell">>;
}) {
  const image = itemIcon(item);
  if (image)
    return (
      <img
        className="item-icon"
        src={image.x1}
        srcSet={`${image.x1} 1x, ${image.x2} 2x`}
        alt=""
        draggable={false}
      />
    );
  const tint = item.kind === "weapon_glow" ? infusionTileStyle(item.id) : undefined;
  return (
    <span
      className={tint ? "item-icon item-tile infusion-tile" : "item-icon item-tile"}
      style={tint as CSSProperties | undefined}
      aria-hidden="true"
    />
  );
}
