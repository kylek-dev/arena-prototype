import type { UnitTag } from "../domain/units/tags";
import { createStore } from "../state/store";

export const hoveredFrame = createStore<UnitTag | null>(null);

// Canvas-local CSS coordinates, independent of click/selection intent.
export function installUnitHover(canvas: HTMLCanvasElement) {
  const controller = new AbortController();
  const options = { signal: controller.signal };
  let cursor: number[] = [];
  const clear = () => {
    cursor = [];
    hoveredFrame.set(null);
  };
  document.addEventListener(
    "mousemove",
    (e) => {
      cursor = [];
      // Only the camera's buttons (left and right) hide the cursor; a held
      // middle or side button is a binding's, which may aim at it.
      if (e.target !== canvas || e.buttons & 3 || document.pointerLockElement) return;
      const rect = canvas.getBoundingClientRect();
      cursor = [e.clientX - rect.left, e.clientY - rect.top];
    },
    options,
  );
  canvas.addEventListener(
    "mouseleave",
    () => {
      cursor = [];
    },
    options,
  );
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
    read: () => cursor,
    dispose() {
      controller.abort();
      clear();
    },
  };
}
