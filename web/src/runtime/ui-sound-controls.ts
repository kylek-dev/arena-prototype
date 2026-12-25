// The sounds of the interface's controls (ADR 0197), heard for the whole page
// in one place: a new button, tab, checkbox, dropdown or slider needs nothing.
// `data-ui-sound` on a control, or round several, names another sound or
// "none".
import { UI_SOUNDS, type UiSound } from "../domain/ui-sounds";
import { playUi } from "./ui-sounds";

const TAB = '[role="tab"]';
const PRESSED = 'button, [role="menuitem"], [role="option"]';
/** Windows sound as they close, whatever closed them. */
const SILENT = `.kit-close, .progress-notice-close, [data-spell-draggable], ${TAB}`;

const off = (control: Element) =>
  control.matches(":disabled") || !!control.closest('[aria-disabled="true"]');

/** What `control` asks for in place of `usual`; null for silence. */
function named(control: Element, usual: UiSound | null) {
  const name = control.closest("[data-ui-sound]")?.getAttribute("data-ui-sound");
  if (!name) return usual;
  return UI_SOUNDS.find((sound) => sound === name) ?? null;
}

/** The sound of a click on `target`, as the page stands before it acts. */
export function clickSound(target: Element): UiSound | null {
  const control = target.closest(PRESSED);
  if (!control || off(control)) return null;
  // A new choice sounds, the one already made does not.
  const current = control.getAttribute("aria-checked") ?? control.getAttribute("aria-current");
  if (control.matches('[role="radio"]'))
    return named(control, current === "true" ? null : "toggle");
  if (control.closest("nav")) return named(control, current === "true" ? null : "tab");
  if (control.matches('[role="switch"], [role="checkbox"], [aria-pressed]'))
    return named(control, "toggle");
  if (control.matches(SILENT)) return named(control, null);
  return named(control, control.matches(".kit-main, .rt-variant-solid") ? "confirm" : "press");
}

/** The sound of a new value in a field. */
export function changeSound(field: Element): UiSound | null {
  if (off(field)) return null;
  return field.matches('select, input[type="checkbox"], input[type="radio"]')
    ? named(field, "toggle")
    : null;
}

export function installUiSoundControls() {
  const events = new AbortController();
  const capture = { capture: true, passive: true, signal: events.signal } as const;
  /** The control whose key repeats while held: it sounds once. */
  let held: EventTarget | null = null;
  const say = (sound: UiSound | null) => {
    if (sound) playUi(sound);
  };
  /** A tab is chosen by a press, a click or an arrow key, depending on its
   * kind: compare the list before and after. */
  function watchTabs(e: Event) {
    const list = e.target instanceof Element ? e.target.closest('[role="tablist"]') : null;
    if (!list || (e instanceof KeyboardEvent && e.repeat)) return;
    const open = () => list.querySelector(`${TAB}[aria-selected="true"]`);
    const before = open();
    setTimeout(() => {
      const after = open();
      if (after && after !== before && list.isConnected) say(named(after, "tab"));
    }, 0);
  }
  for (const type of ["mousedown", "click", "keydown"] as const)
    document.addEventListener(type, watchTabs, capture);
  document.addEventListener("keydown", (e) => (held = e.repeat ? e.target : null), capture);
  document.addEventListener("keyup", () => (held = null), capture);
  document.addEventListener(
    "click",
    (e) => {
      if (!(e.target instanceof Element) || (e.detail === 0 && held === e.target)) return;
      say(clickSound(e.target));
    },
    capture,
  );
  document.addEventListener(
    "change",
    (e) => e.target instanceof Element && say(changeSound(e.target)),
    capture,
  );
  document.addEventListener(
    "input",
    (e) => {
      const field = e.target;
      if (!(field instanceof HTMLInputElement) || field.type !== "range") return;
      if (!off(field) && held !== field) say(named(field, "slider"));
    },
    capture,
  );
  return () => events.abort();
}
