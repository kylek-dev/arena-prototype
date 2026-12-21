import { blocksGameplay, draggingSpell, pressingSpell } from "../state/session";

export function isTextEntry(element: Element | null): boolean {
  return !!element?.closest(
    'input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="textbox"]',
  );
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

  function restore() {
    if (
      !signal.aborted &&
      !navigating &&
      !blocksGameplay() &&
      !draggingSpell.get() &&
      !pressingSpell.get() &&
      !document.hidden &&
      document.hasFocus() &&
      !needsKeyboard(document.activeElement)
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
    },
    { signal },
  );
  document.addEventListener("click", deferRestore, { signal });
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
      return !navigating && !needsKeyboard(document.activeElement);
    },
    leave() {
      navigating = true;
      document.getElementById("menu-access")?.focus();
    },
  };
}
