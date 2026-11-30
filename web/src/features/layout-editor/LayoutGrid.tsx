import type { CSSProperties } from "react";
import { useConfigSelector } from "../../state/config";
import { interaction } from "../../state/session";
import { useStore } from "../../state/store";

/** The layout editor's grid: lines every grid step from the screen's
 * corner (where snapped frames' corners land) and the screen's centre lines,
 * drawn under the frames while editing. */
export function LayoutGrid() {
  const editing = useStore(interaction, (s) => s.layout);
  const grid = useConfigSelector((c) => c.layoutGrid);
  if (!editing || !grid.show) return null;
  return (
    <div
      className={`layout-grid${grid.snap ? " snapping" : ""}`}
      aria-hidden="true"
      style={{ "--grid": `${grid.size}px` } as CSSProperties}
    />
  );
}
