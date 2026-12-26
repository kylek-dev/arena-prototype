import {
  clampPart,
  type FramePart,
  type PartFrame,
  type PartLayout,
  partOf,
  partStep,
} from "../domain/layout/frame-parts";
import { config, updateConfig } from "./config";
import { createStore } from "./store";

/** The unit frame part the layout editor has selected, with its frame: it
 * counts only while that frame is the selected one. */
export const selectedPart = createStore<{ frame: PartFrame; part: FramePart } | null>(null);
/** A part being dragged, shown on every frame of its list; saved once, on
 * release. */
export const partDraft = createStore<{
  frame: PartFrame;
  part: FramePart;
  place: PartLayout;
} | null>(null);

/** Places a frame's part; `null` puts it back at its built-in place. */
export function setPart(frame: PartFrame, part: FramePart, place: PartLayout | null) {
  updateConfig((c) => {
    const { parts: old, ...layout } = c.frames[frame];
    const { [part]: _, ...others } = old ?? {};
    const parts = place ? { ...others, [part]: clampPart(place) } : others;
    return {
      ...c,
      frames: {
        ...c.frames,
        [frame]: Object.keys(parts).length ? { ...layout, parts } : layout,
      },
    };
  });
}

const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};
/** Moves `frame`'s selected part with an arrow key: a snapping step, else a
 * px. Whether the key was one for it. */
export function nudgePart(frame: string, event: { code: string; preventDefault(): void }): boolean {
  const at = selectedPart.get();
  const arrow = ARROWS[event.code];
  if (!at || at.frame !== frame || !arrow) return false;
  event.preventDefault();
  const { frames, layoutGrid: grid } = config();
  const layout = frames[at.frame];
  if (layout.locked) return true;
  const step = grid.snap ? partStep(grid.size) : 1;
  const place = partOf(layout.parts, at.frame, at.part);
  setPart(at.frame, at.part, {
    ...place,
    x: place.x + arrow[0] * step,
    y: place.y + arrow[1] * step,
  });
  return true;
}
