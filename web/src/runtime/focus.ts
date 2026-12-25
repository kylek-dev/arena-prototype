import { blocksGameplay, draggingSpell, pressingSpell } from "../state/session";

/** Inputs that take no typing: a click works them and the keys stay with
 * the game. */
const CLICKED = ["button", "checkbox", "image", "radio", "range", "reset", "submit"]
  .map((type) => `:not([type="${type}"])`)
  .join("");

export function isTextEntry(element: Element | null): boolean {
  return !!element?.closest(
    `input${CLICKED}, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="textbox"]`,
  );
}

/** A dropdown whose list is closed: its choice is made, so the next key is
 * the game's. A browser without `:open` counts it as open. */
function closedSelect(element: Element | null): boolean {
  if (!(element instanceof HTMLSelectElement)) return false;
  try {
    return !element.matches(":open") && !element.closest('[data-keyboard-owner="true"]');
  } catch {
    return false;
  }
}

/** A filled search field: Escape empties it before it closes its window. */
export function filledSearch(element: Element | null): boolean {
  return element instanceof HTMLInputElement && element.type === "search" && element.value !== "";
}

/** A dropdown whose list is open, which the browser closes on Escape. */
export function openDropdown(element: Element | null): boolean {
  const select = element?.closest("select");
  try {
    return !!select?.matches(":open");
  } catch {
    return false;
  }
}

export function needsKeyboard(element: Element | null): boolean {
  return isTextEntry(element) || !!element?.closest('[data-keyboard-owner="true"]');
}

// Ordinary HUD clicks return focus to gameplay. Explicit keyboard navigation
// opts out until the next pointer interaction, so focus is never a keyboard trap.
export function installFocusPolicy(
  canvas: HTMLCanvasElement,
  signal: AbortSignal,
  suspend: () => void,
) {
  let navigating = false;
  // A pressed slider or dropdown keeps focus until it is let go.
  let pressed = false;

  function restore() {
    if (
      !signal.aborted &&
      !navigating &&
      !blocksGameplay() &&
      !draggingSpell.get() &&
      !pressingSpell.get() &&
      !document.hidden &&
      document.hasFocus() &&
      !needsKeyboard(document.activeElement) &&
      !(pressed && document.activeElement?.matches("input, select"))
    ) {
      canvas.focus({ preventScroll: true });
    }
  }

  const deferRestore = () => queueMicrotask(restore);
  // A blur's microtask runs before the browser moves focus to what was
  // clicked, while the page itself holds focus: a click into a text field
  // in a window that leaves keys with the game (the Rites window) would be
  // sent straight back to the canvas. Where focus is going decides.
  const leaving = (e: FocusEvent) => {
    const next = e.relatedTarget instanceof Element ? e.relatedTarget : null;
    if (!needsKeyboard(next)) deferRestore();
  };
  document.addEventListener(
    "focusin",
    () => {
      if (document.activeElement === canvas) navigating = false;
      if (needsKeyboard(document.activeElement) || blocksGameplay()) suspend();
      else deferRestore();
    },
    { signal },
  );
  document.addEventListener("focusout", leaving, { signal });
  document.addEventListener(
    "pointerdown",
    () => {
      navigating = false;
      pressed = true;
    },
    { signal, capture: true },
  );
  for (const type of ["pointerup", "pointercancel"])
    document.addEventListener(
      type,
      () => {
        pressed = false;
      },
      { signal, capture: true },
    );
  document.addEventListener("click", deferRestore, { signal });
  // A dropdown's choice made: the keys go back to the game.
  document.addEventListener(
    "change",
    (event) => {
      const select = event.target;
      if (!(select instanceof HTMLSelectElement) || navigating || blocksGameplay()) return;
      if (select.closest('[data-keyboard-owner="true"]')) return;
      pressed = false;
      select.blur();
      deferRestore();
    },
    { signal },
  );
  canvas.addEventListener("blur", leaving, { signal });
  window.addEventListener("focus", deferRestore, { signal });
  document.addEventListener(
    "visibilitychange",
    () => {
      if (!document.hidden) deferRestore();
    },
    { signal },
  );

  return {
    restore: deferRestore,
    canRoute() {
      const active = document.activeElement;
      return !navigating && (!needsKeyboard(active) || closedSelect(active));
    },
    leave() {
      navigating = true;
      document.getElementById("menu-access")?.focus();
    },
  };
}
