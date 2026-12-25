import type { UnitTag } from "../domain/units/tags";
import { createStore } from "../state/store";

export const hoveredFrame = createStore<UnitTag | null>(null);
/** Where the cursor points into the world, on the canvas (CSS pixels); null
 * over the page's own parts, and while it turns the camera or is hidden. */
export const worldCursor = createStore<readonly [number, number] | null>(null);

// Canvas-local CSS coordinates, independent of click/selection intent.
export function installUnitHover(canvas: HTMLCanvasElement) {
  const controller = new AbortController();
  const options = { signal: controller.signal };
  const clear = () => {
    worldCursor.set(null);
    hoveredFrame.set(null);
  };
  document.addEventListener(
    "mousemove",
    (e) => {
      // Only the camera's buttons (left and right) hide the cursor; a held
      // middle or side button is a binding's, which may aim at it.
      if (e.target !== canvas || e.buttons & 3 || document.pointerLockElement) {
        worldCursor.set(null);
        return;
      }
      const rect = canvas.getBoundingClientRect();
      worldCursor.set([e.clientX - rect.left, e.clientY - rect.top]);
    },
    options,
  );
  canvas.addEventListener("mouseleave", () => worldCursor.set(null), options);
  document.addEventListener(
    "mousedown",
    (e) => {
      if (e.button === 0 || e.button === 2) clear();
    },
    options,
  );
  document.addEventListener("pointerlockchange", clear, options);
  document.addEventListener("visibilitychange", clear, options);
  document.addEventListener(
    "keydown",
    (e) => {
      if (e.key === "Escape") clear();
    },
    options,
  );
  window.addEventListener("blur", clear, options);
  return {
    read: () => [...(worldCursor.get() ?? [])],
    dispose() {
      controller.abort();
      clear();
    },
  };
}
