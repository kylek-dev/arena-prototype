import type { CSSProperties } from "react";
import { SPELLS } from "../../domain/abilities/catalog";
import { SpellIcon } from "../abilities/SpellIcon";
import { spellDragPreview } from "../../state/session";
import { useStore } from "../../state/store";

/** The spell being dragged: its icon alone, as large as on the bars. */
export function SpellDragPreview() {
  const preview = useStore(spellDragPreview, (state) => state);
  if (!preview) return null;
  const size = preview.size ? { "--action-slot-size": `${preview.size}px` } : {};
  return (
    <div
      className="action-slot spell-drag-preview"
      aria-hidden="true"
      // Centred on the pointer (the stylesheet shifts it by half its size).
      style={{ left: preview.x, top: preview.y, ...size } as CSSProperties}
    >
      <SpellIcon spell={SPELLS[preview.ability]} />
    </div>
  );
}
