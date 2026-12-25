import type { Bar } from "../action-bars/model";
export type Chord = { code: string; ctrl: boolean; alt: boolean; shift: boolean; meta: boolean };
export type Bindings = Record<string, [Chord | null, Chord | null]>;
export const movement = ["forward", "back", "left", "right"] as const;
export const actions = [
  ...movement,
  "autorun",
  "jump",
  "toggleSheath",
  "stopCasting",
  "interact",
  "nextTarget",
  "previousTarget",
  "menu",
  "clearTarget",
  "setFocus",
  "clearFocus",
  "targetFocus",
  "reset",
  "settings",
  "spellbook",
  "rites",
  "inventory",
  "character",
  "combatLog",
  "deathRecap",
  "adminPanel",
  "quickBind",
  "layout",
  "toggleEnemyNameplates",
  "toggleFriendlyNameplates",
  "toggleMute",
];
export function actionList(bars: Bar[]) {
  return [...actions, ...bars.flatMap((b) => b.slots.map((s) => `slot:${s.id}`))];
}
const codes =
  /^(Key[A-Z]|Digit[0-9]|Numpad[0-9]|F([1-9]|1[0-2])|Arrow(Up|Down|Left|Right)|Space|Tab|Escape|Backquote|Minus|Equal|BracketLeft|BracketRight|Backslash|Semicolon|Quote|Comma|Period|Slash|Home|End|PageUp|PageDown|Insert|Delete|NumLock|MouseMiddle|Mouse4|Mouse5|WheelUp|WheelDown)$/;
// Mouse bindings (the user's request of 2026-12-15): the middle and side
// buttons and the wheel, as codes of their own beside the keys. The left
// and right buttons stay with clicking and the camera.
const mouseButtons: Record<number, string> = { 1: "MouseMiddle", 3: "Mouse4", 4: "Mouse5" };
/** The binding code of mouse button `button`, or null for one never bound. */
export function mouseButtonCode(button: number): string | null {
  return mouseButtons[button] ?? null;
}
/** The binding code of a wheel turn: up or down (a Shift turn some browsers
 * send sideways counts the same), or null for none. */
export function wheelCode(e: { deltaX: number; deltaY: number }): string | null {
  const delta = e.deltaY || e.deltaX;
  return delta < 0 ? "WheelUp" : delta > 0 ? "WheelDown" : null;
}
export const isMouseCode = (code: string) => /^(Mouse|Wheel)/.test(code);
export function chord(e: {
  code: string;
  ctrlKey?: boolean;
  altKey?: boolean;
  shiftKey?: boolean;
  metaKey?: boolean;
}): Chord {
  return {
    code: e.code,
    ctrl: !!e.ctrlKey,
    alt: !!e.altKey,
    shift: !!e.shiftKey,
    meta: !!e.metaKey,
  };
}
export function unsupported(c: Chord): string | null {
  if (!codes.test(c.code)) return "Press a supported physical key, not a modifier alone.";
  if (c.meta || c.ctrl || c.alt || /^F/.test(c.code))
    return "Reserved browser/OS shortcut. Use an unmodified key or a Shift chord.";
  return null;
}
export const same = (a: Chord | null, b: Chord | null) =>
  !!a &&
  !!b &&
  a.code === b.code &&
  a.ctrl === b.ctrl &&
  a.alt === b.alt &&
  a.shift === b.shift &&
  a.meta === b.meta;
const names: Record<string, string> = {
  MouseMiddle: "Middle mouse",
  Mouse4: "Mouse 4",
  Mouse5: "Mouse 5",
  WheelUp: "Wheel up",
  WheelDown: "Wheel down",
};
export function label(c: Chord | null) {
  return c
    ? `${c.shift ? "Shift+" : ""}${names[c.code] ?? c.code.replace("Key", "").replace("Digit", "")}`
    : "Unbound";
}
// The few characters an action slot has room for, so its key reads at a
// glance (the user's request of 2026-12-15): `S` for Shift, `N` for the
// numpad, `M3`-`M5` for the mouse buttons, `WU`/`WD` for the wheel.
const short: Record<string, string> = {
  MouseMiddle: "M3",
  Mouse4: "M4",
  Mouse5: "M5",
  WheelUp: "WU",
  WheelDown: "WD",
  Backquote: "`",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Comma: ",",
  Period: ".",
  Slash: "/",
  Space: "Spc",
  Escape: "Esc",
  ArrowUp: "Up",
  ArrowDown: "Dn",
  ArrowLeft: "Lt",
  ArrowRight: "Rt",
  Home: "Hm",
  PageUp: "PU",
  PageDown: "PD",
  Insert: "Ins",
  Delete: "Del",
  NumLock: "NL",
};
/** A chord as the few characters shown on an action slot ("" unbound). */
export function shortLabel(c: Chord | null) {
  if (!c) return "";
  const key = short[c.code] ?? c.code.replace(/^(Key|Digit)/, "").replace(/^Numpad/, "N");
  return `${c.shift ? "S" : ""}${key}`;
}
export function defaults(bars: Bar[]): Bindings {
  const result: Bindings = Object.fromEntries(actionList(bars).map((a) => [a, [null, null]]));
  for (const [action, code] of Object.entries({
    forward: "KeyW",
    back: "KeyS",
    left: "KeyA",
    right: "KeyD",
    jump: "Space",
    nextTarget: "Tab",
    menu: "Escape",
    reset: "KeyR",
    settings: "KeyO",
    spellbook: "KeyP",
    inventory: "KeyI",
    character: "KeyU",
    combatLog: "KeyL",
    deathRecap: "KeyK",
    setFocus: "KeyF",
    interact: "KeyE",
    toggleEnemyNameplates: "KeyV",
    toggleSheath: "KeyZ",
    toggleMute: "KeyM",
    adminPanel: "Backslash",
  }))
    result[action] = [chord({ code }), null];
  result.autorun = [chord({ code: "NumLock" }), chord({ code: "Backquote" })];
  result.clearTarget = [chord({ code: "Escape", shiftKey: true }), null];
  result.previousTarget = [chord({ code: "Tab", shiftKey: true }), null];
  result.toggleFriendlyNameplates = [chord({ code: "KeyV", shiftKey: true }), null];
  result.rites = [chord({ code: "KeyP", shiftKey: true }), null];
  result.clearFocus = [chord({ code: "KeyF", shiftKey: true }), null];
  for (const [index, code] of (["Digit1", "Digit2", "Digit3", "Digit4"] as const).entries()) {
    const slot = bars[0]?.slots[index];
    if (slot) result[`slot:${slot.id}`] = [chord({ code }), null];
  }
  return result;
}
export function conflicts(bindings: Bindings, value: Chord, action: string, entry: number) {
  return Object.entries(bindings).flatMap(([a, pair]) =>
    pair.flatMap((c, i) =>
      same(c, value) && !(a === action && i === entry) ? [{ action: a, entry: i }] : [],
    ),
  );
}
export function bind(
  bindings: Bindings,
  action: string,
  entry: 0 | 1,
  value: Chord | null,
  replace = false,
): Bindings {
  if (!bindings[action] || (value && unsupported(value))) return bindings;
  const collisions = value ? conflicts(bindings, value, action, entry) : [];
  if (collisions.length && !replace) return bindings;
  const next = structuredClone(bindings);
  for (const c of collisions) next[c.action][c.entry] = null;
  next[action][entry] = value;
  return next;
}
// Physical keys own their actions until release. Releasing modifiers cancels
// modified holds; an unrelated release cannot stop a second binding's hold.
export class BindingResolver {
  held = new Map<string, { action: string; chord: Chord }>();
  down(
    e: KeyboardEvent | (ReturnType<typeof chord> & { repeat?: boolean }),
    bindings: Bindings,
  ): string | null {
    const c = "ctrlKey" in e ? chord(e as KeyboardEvent) : (e as Chord);
    if (unsupported(c) || e.repeat || this.held.has(c.code)) return null;
    const action = Object.keys(bindings).find((a) => bindings[a].some((v) => same(v, c)));
    if (!action) return null;
    this.held.set(c.code, { action, chord: c });
    return action;
  }
  up(code: string, shiftStillHeld = false) {
    this.held.delete(code);
    if (code.startsWith("Shift") && !shiftStillHeld)
      for (const [key, v] of this.held) if (v.chord.shift) this.held.delete(key);
  }
  active(action: string) {
    return [...this.held.values()].some((v) => v.action === action);
  }
  clear() {
    this.held.clear();
  }
}
