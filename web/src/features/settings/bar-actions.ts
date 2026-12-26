import { MAX_BARS, newBar } from "../../domain/action-bars/model";
import { actionList } from "../../domain/bindings/model";
import { updateConfig } from "../../state/config";

/** Adds an empty action bar, with unbound keys for its slots, while there is
 * room for one. Shared by Settings → Action bars and the layout editor. */
export function addBar() {
  updateConfig((c) => {
    if (c.bars.length >= MAX_BARS) return c;
    const bar = newBar(`bar-${crypto.randomUUID()}`, c.bars.length);
    return {
      ...c,
      bars: [...c.bars, bar],
      bindings: {
        ...c.bindings,
        ...Object.fromEntries(bar.slots.map((s) => [`slot:${s.id}`, [null, null] as [null, null]])),
      },
    };
  });
}

/** Removes an action bar and its slots' keys, keeping at least one bar. */
export function removeBar(id: string) {
  updateConfig((c) => {
    if (c.bars.length <= 1) return c;
    const updated = c.bars.filter((b) => b.id !== id);
    const list = actionList(updated);
    return {
      ...c,
      bars: updated,
      bindings: Object.fromEntries(Object.entries(c.bindings).filter(([a]) => list.includes(a))),
    };
  });
}
