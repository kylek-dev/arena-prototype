import { input } from "./commands";
import { blocksGameplay, draggingSpell, engine, error } from "../state/session";
import { isEngineReady } from "../domain/abilities/catalog";
export function installPointer(canvas: HTMLCanvasElement, cancelKeyboard: () => void) {
  const controller = new AbortController(),
    options = { signal: controller.signal };
  let captureRequested = false;
  const end = () => {
    captureRequested = false;
    canvas.style.cursor = "";
    if (document.pointerLockElement === canvas) document.exitPointerLock();
  };
  const capture = () => {
    if (!input.looking || captureRequested) return;
    captureRequested = true;
    canvas.style.cursor = "none";
    try {
      canvas.requestPointerLock?.()?.catch(() => {});
    } catch {
      /* nonfatal in-page fallback */
    }
  };
  // The browser's own menu never opens over the game: not on the canvas,
  // and not on the HUD's windows (scoreboard, combat log, ...). Text
  // fields keep it for copy and paste. The game's own right-click menus
  // open from their elements' handlers before this one runs.
  document.addEventListener(
    "contextmenu",
    (e) => {
      if (!keepsNativeMenu(e.target)) e.preventDefault();
    },
    options,
  );
  canvas.addEventListener(
    "mousedown",
    (e) => {
      if (
        draggingSpell.get() ||
        error.get() ||
        !isEngineReady(engine.get()) ||
        blocksGameplay() ||
        (e.button !== 0 && e.button !== 2)
      )
        return;
      e.preventDefault();
      canvas.focus({ preventScroll: true });
      const rect = canvas.getBoundingClientRect();
      input.mouseDown({
        button: e.button,
        buttons: e.buttons,
        x: e.clientX - rect.left,
        y: e.clientY - rect.top,
      });
      capture();
    },
    options,
  );
  document.addEventListener(
    "mousemove",
    (e) => {
      input.mouseMove(e);
      capture();
    },
    options,
  );
  document.addEventListener(
    "mouseup",
    (e) => {
      if (input.mouseUp(e) && !input.dragging) end();
    },
    options,
  );
  document.addEventListener(
    "pointerlockchange",
    () => {
      const was = input.pointerWasLocked;
      const interruptedGesture = input.dragging;
      if (input.pointerLockChanged(document.pointerLockElement === canvas))
        document.exitPointerLock();
      if (was && interruptedGesture && document.pointerLockElement !== canvas) cancelKeyboard();
      if (!input.dragging) end();
    },
    options,
  );
  canvas.addEventListener(
    "wheel",
    (e) => {
      if (draggingSpell.get() || error.get() || !isEngineReady(engine.get()) || blocksGameplay())
        return;
      e.preventDefault();
      input.wheel(e.deltaY, e.deltaX, e.timeStamp);
    },
    { ...options, passive: false },
  );
  return {
    end,
    dispose() {
      controller.abort();
      end();
    },
  };
}

/** Input types without text to copy or paste. */
const NON_TEXT_INPUTS = new Set([
  "button",
  "checkbox",
  "color",
  "file",
  "image",
  "radio",
  "range",
  "reset",
  "submit",
]);

/** Whether a right click on `target` keeps the browser's menu: in an
 * editable text field (an input with text, a textarea, contenteditable). */
export function keepsNativeMenu(target: EventTarget | null) {
  if (!(target instanceof Element)) return false;
  if (target instanceof HTMLTextAreaElement) return true;
  if (target instanceof HTMLInputElement) return !NON_TEXT_INPUTS.has(target.type);
  // jsdom has no `isContentEditable`; the attribute says the same.
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable ||
      target.closest('[contenteditable]:not([contenteditable="false"])') !== null)
  );
}
