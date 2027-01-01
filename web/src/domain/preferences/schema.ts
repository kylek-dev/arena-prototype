import { DEFAULT_FONT, FONTS, type Font } from "../fonts";
import {
  ABILITY_IDS,
  type AbilityId,
  EVERY_CLASS_ABILITIES,
  isAbilityId,
  KIT_ABILITIES,
  newBar,
  MAX_BARS,
  MAX_SLOTS,
  offerAbilities,
  slotEmpty,
  type Bar,
  type Slot,
} from "../action-bars/model";
import { MAX_RITE_NAME, MAX_RITE_TEXT, MAX_RITES, type SavedRite } from "../rites/types";
import { CLASSES, DEFAULT_CLASS, SPELLS } from "../../generated/spells.js";
import { classById, kitOf } from "../classes";
import {
  actions as GLOBAL_ACTIONS,
  actionList,
  defaults,
  unsupported,
  same,
  type Bindings,
  type Chord,
} from "../bindings/model";
import {
  BAR_BACKGROUND,
  barLayout,
  CAST_BAR_LIFT,
  clamp,
  DEFAULT_LAYOUT_GRID,
  GRID_SIZE,
  layout,
  placeBars,
  placedAt,
  unitFrameLayout,
  type Layout,
  type LayoutGrid,
} from "../layout/model";
import { cleanGap, cleanParts, isList, isPartFrame } from "../layout/frame-parts";
import { DEFAULT_COOLDOWN_NUMBERS, type CooldownNumbers } from "../abilities/cooldown-presentation";
import { DEFAULT_BAR_TEXT, type BarTextPreferences } from "../units/bar-text";
import {
  DEFAULT_NAMEPLATE_STYLE,
  NAMEPLATE_SCALE,
  type NameplateStyle,
} from "../units/nameplate-style";
import { type ControlAlertPreferences, DEFAULT_CONTROL_ALERT } from "../units/auras";
import {
  ALERT_THRESHOLD,
  DEFAULT_ALERTS,
  type Alert,
  type AlertPreferences,
} from "../units/alerts";
export type FrameRole =
  | "player"
  | "target"
  | "focus"
  | "opponents"
  | "team"
  | "unitTooltip"
  | "castBar"
  | "playerBuffs"
  | "playerDebuffs"
  | "controlAlert"
  | "performance"
  | "chat"
  | "launcher";
/** A class's own action bars and the keys bound to their slots (ADR 0128). */
export type ClassBars = { bars: Bar[]; slots: Bindings };
/** The arena frames' diminishing-returns icon size (px). */
export const DR_ICON_SIZE = { min: 18, max: 48, initial: 28 } as const;
export type Config = {
  /** The action bars of the class in `barsClass` (ADR 0128). */
  bars: Bar[];
  /** Every key binding: the global actions and the slots of `bars`. */
  bindings: Bindings;
  /** The class whose action bars `bars` are (ADR 0128): the class the
   * player plays, once the engine reports it. */
  barsClass: string;
  /** Every other class's action bars and slot keys, kept while another
   * class plays (ADR 0128): each class keeps its own. */
  classBars: Record<string, ClassBars>;
  frames: Record<FrameRole, Layout>;
  /** Show the player's cast bar inside the player frame instead of its own frame. */
  castBarAttached: boolean;
  /** Arena (enemy) frames' cast bars name who the cast is aimed at (the
   * user's request of 2026-12-21). */
  arenaCastTarget: boolean;
  /** The size (px) of an arena frame's diminishing-returns icons. */
  arenaDrSize: number;
  /** The chat box's own width and height (px, before its layout scale). */
  chatSize: ChatSize;
  /** No longer used: the chat box once sat beside the launcher. It is its
   * own frame now, and this is always false. */
  chatAttached: boolean;
  /** The player set the chat width themselves (grip or slider). */
  chatSizeCustom: boolean;
  /** The player set the chat height themselves. */
  chatHeightCustom: boolean;
  assignmentsLocked: boolean;
  /** Show empty action bar slots; when false they appear only while a spell
   * is dragged (or the layout or key binding editors are open). */
  showEmptySlots: boolean;
  /** How early a spell may be pressed before the GCD or the current cast
   * ends and still be cast the moment it ends (ms; 0 = off; ADR 0058). */
  castBufferMs: number;
  /** Ground spells cast at the cursor the moment their key is pressed,
   * instead of showing the reticle to aim first (ADR 0101). */
  groundCastAtCursor: boolean;
  /** Buff and debuff edges take their dispel type's colour (ADR 0105):
   * every debuff's, and an enemy buff's the player can purge. Off: jade
   * buffs, ember debuffs, arcane crowd control. Tooltips name the type
   * either way. */
  auraDispelColours: boolean;
  nameplates: { friendly: boolean; enemy: boolean };
  /** Names over characters' heads (ADR 0151): the player's own (off by
   * default) and everyone else's. */
  unitNames: UnitNamePreferences;
  /** The whole interface's size: every HUD frame's own scale is
   * multiplied by it, and nameplates and windows follow it. */
  uiScale: number;
  /** The fonts all text is in (ADR 0185). */
  font: Font;
  /** How every frame's health and resource bars write their value. */
  barText: BarTextPreferences;
  /** Low health and low resource alerts on the frames and nameplates. */
  alerts: AlertPreferences;
  /** The crowd control alert on the player's HUD (ADR 0064). */
  controlAlert: ControlAlertPreferences;
  /** How nameplates look and stack (their visibility is `nameplates`). */
  nameplateStyle: NameplateStyle;
  /** Numbers over the action buttons' cooldown sweeps. */
  cooldownNumbers: CooldownNumbers;
  /** The layout editor's grid and snapping. */
  layoutGrid: LayoutGrid;
  /** Every ability this profile has been offered on its bars: abilities
   * added to the game later are placed once (`offerAbilities`), and stay
   * off the bars if the player then removes them. */
  offeredSpells: AbilityId[];
  /** The player's rites (the game's macros), per profile and shared by
   * every class's bars: a slot holding one names its `id`. */
  rites: SavedRite[];
};
/** Which names stand over characters' heads (ADR 0151). */
export type UnitNamePreferences = {
  own: boolean;
  others: boolean;
  /** Multiplies a name's size in the world (`HEAD_NAME_METRES`). */
  size: number;
};
/** The name size setting's range; a little under full size by default (the
 * user found names a little big, 2026-12-22). */
export const NAME_SIZE = { min: 0.5, max: 1.5, step: 0.05, initial: 0.8 } as const;
export const DEFAULT_UNIT_NAMES: UnitNamePreferences = {
  own: false,
  others: true,
  size: NAME_SIZE.initial,
};
/** The interface scale setting's range. */
export const UI_SCALE = { min: 0.6, max: 1.6, step: 0.05, initial: 1 } as const;
/** The cast buffer setting's range. The rules cap it at 12 ticks (400 ms). */
export const CAST_BUFFER_MS = { min: 0, max: 400, step: 50, initial: 400 } as const;
export type ChatSize = { width: number; height: number };
/** The chat box's size limits: big enough for tabs, a few lines and the
 * field; at most most of a large screen. */
export const CHAT_SIZE = {
  min: { width: 260, height: 150 },
  max: { width: 960, height: 720 },
  // 20% wider than the first default (360).
  initial: { width: 432, height: 210 },
} as const;
export function clampChatSize(size: ChatSize): ChatSize {
  return {
    width: Math.round(clamp(size.width, CHAT_SIZE.min.width, CHAT_SIZE.max.width)),
    height: Math.round(clamp(size.height, CHAT_SIZE.min.height, CHAT_SIZE.max.height)),
  };
}
export type Profile = { id: string; name: string; config: Config };
export type Preferences = { version: 1; active: string; profiles: Profile[] };
export const MAX_PROFILES = 8;
export function defaultConfig(): Config {
  const bars = placeBars(offerAbilities([newBar("bar-1")], KIT_ABILITIES));
  return {
    bars,
    bindings: defaults(bars),
    barsClass: DEFAULT_CLASS,
    classBars: {},
    // Laid out so that nothing covers anything else, with a full 3v3 on
    // screen, from 1280×720 up (tests/domain/default-layout.test.ts): the
    // player's side on the left, the enemies' on the right, the bars at the
    // bottom. The px keep frames that meet a fixed way apart on any screen.
    frames: {
      player: unitFrameLayout(0, 0),
      // Between the player and the middle, below the queue bar.
      target: unitFrameLayout(0.272, 0.16),
      // Left of the enemy frames' cast bars.
      focus: placedAt(unitFrameLayout(0.85, 0.16), { x: -287, y: 0 }),
      opponents: placedAt(unitFrameLayout(1, 0.41), { x: 0, y: 0 }, 0.9),
      // Below the player's summons and the target's auras.
      team: placedAt(unitFrameLayout(0, 0.4), { x: 0, y: 132 }, 0.9),
      // In the bottom right corner, on the launcher.
      unitTooltip: placedAt(layout(1, 1), { x: 0, y: -40 }, 0.85),
      castBar: placedAt(layout(0.5, 1), { x: 0, y: -CAST_BAR_LIFT }),
      chat: { ...layout(0, 1), fit: true },
      launcher: placedAt(layout(1, 1), { x: 0, y: 0 }, 0.75),
      // The player's buffs, two rows of them above their debuffs.
      playerBuffs: placedAt(layout(1, 0), { x: 0, y: 0 }, 0.8),
      playerDebuffs: placedAt(layout(1, 0), { x: 0, y: 88 }, 0.8),
      // Above the middle, in sight while fighting.
      controlAlert: placedAt(layout(0.5, 0.3), { x: 0, y: 138 }),
      // Off until the player turns it on; beside the player frame.
      performance: {
        ...placedAt(layout(0, 0), { x: 284, y: 0 }, 0.8),
        visible: false,
      },
    },
    castBarAttached: false,
    arenaCastTarget: true,
    arenaDrSize: DR_ICON_SIZE.initial,
    chatSize: { ...CHAT_SIZE.initial },
    chatAttached: false,
    chatSizeCustom: false,
    chatHeightCustom: false,
    assignmentsLocked: false,
    showEmptySlots: true,
    castBufferMs: CAST_BUFFER_MS.initial,
    groundCastAtCursor: false,
    auraDispelColours: false,
    nameplates: { friendly: true, enemy: true },
    unitNames: { ...DEFAULT_UNIT_NAMES },
    uiScale: UI_SCALE.initial,
    font: DEFAULT_FONT,
    barText: { ...DEFAULT_BAR_TEXT },
    alerts: structuredClone(DEFAULT_ALERTS),
    controlAlert: { ...DEFAULT_CONTROL_ALERT },
    nameplateStyle: { ...DEFAULT_NAMEPLATE_STYLE, stacking: "stack" },
    cooldownNumbers: { ...DEFAULT_COOLDOWN_NUMBERS },
    layoutGrid: { ...DEFAULT_LAYOUT_GRID },
    offeredSpells: [...ABILITY_IDS],
    rites: [],
  };
}
/** The default places before ADR 0202. A profile saved then keeps to them:
 * a frame it lacks goes where the rest of its layout expects it, and only
 * new profiles and a reset take the new ones. */
function earlierFrames(): Config["frames"] {
  return {
    player: unitFrameLayout(0.03, 0.04),
    target: unitFrameLayout(0.32, 0.17),
    focus: unitFrameLayout(0.68, 0.23),
    opponents: unitFrameLayout(0.97, 0.24),
    team: unitFrameLayout(0.03, 0.4),
    unitTooltip: layout(1, 0.86),
    castBar: layout(0.5, 0.78),
    chat: layout(0, 1),
    launcher: layout(1, 1),
    playerBuffs: layout(0.985, 0.02),
    playerDebuffs: layout(0.985, 0.23),
    controlAlert: layout(0.5, 0.36),
    performance: { ...layout(0.78, 0.005), visible: false },
  };
}
const earlierBar = () => layout(0.5, 0.92, BAR_BACKGROUND);
/** Whether any of a configuration stands at the default places of ADR 0202. */
const usesDefaultPlaces = (c: Pick<Config, "frames" | "bars">) =>
  Object.values(c.frames).some((l) => l.px) || c.bars.some((bar) => bar.layout.px);
/** The default class's first bars, at the places `config`'s layout uses. */
function firstBars(config: Config): Bar[] {
  const bars = defaultConfig().bars;
  return usesDefaultPlaces(config)
    ? bars
    : bars.map((bar, index) =>
        index === 0
          ? { ...bar, layout: earlierBar() }
          : { ...bar, rows: 2, layout: { ...earlierBar(), x: 1 } },
      );
}
export function initial(): Preferences {
  return {
    version: 1,
    active: "default",
    profiles: [{ id: "default", name: "Default", config: defaultConfig() }],
  };
}
const record = (v: unknown): Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v) ? (v as Record<string, unknown>) : {};
const num = (v: unknown, fallback: number, min: number, max: number) =>
  typeof v === "number" && Number.isFinite(v) ? clamp(v, min, max) : fallback;
const bool = (v: unknown, fallback: boolean) => (typeof v === "boolean" ? v : fallback);
const oneOf = <T extends string>(v: unknown, values: readonly T[], fallback: T): T =>
  values.includes(v as T) ? (v as T) : fallback;
const id = (v: unknown) => (typeof v === "string" && /^[a-zA-Z0-9_-]{1,64}$/.test(v) ? v : null);
function cleanNameplateStyle(
  r: Record<string, unknown>,
  fallback: NameplateStyle["stacking"],
): NameplateStyle {
  const d = DEFAULT_NAMEPLATE_STYLE;
  return {
    scale: num(r.scale, d.scale, NAMEPLATE_SCALE.min, NAMEPLATE_SCALE.max),
    stacking: oneOf(r.stacking, ["overlap", "stack"], fallback),
    enemyColor: oneOf(r.enemyColor, ["red", "orange", "purple"], d.enemyColor),
    friendlyColor: oneOf(r.friendlyColor, ["green", "blue", "teal"], d.friendlyColor),
    target: oneOf(r.target, ["orbit", "glow", "none"], d.target),
    enlargeTarget: bool(r.enlargeTarget, d.enlargeTarget),
    fadeOthers: bool(r.fadeOthers, d.fadeOthers),
    ownAuras: bool(r.ownAuras, d.ownAuras),
  };
}
function cleanAlert(v: unknown, d: Alert): Alert {
  const r = record(v);
  const t = num(r.threshold, d.threshold, ALERT_THRESHOLD.min, ALERT_THRESHOLD.max);
  return {
    enabled: bool(r.enabled, d.enabled),
    threshold: Math.round(t / ALERT_THRESHOLD.step) * ALERT_THRESHOLD.step,
  };
}
function cleanLayout(v: unknown, d: Layout, frame: FrameRole | null = null): Layout {
  // A frame the save lacks is at its default, whole.
  if (v === undefined) return structuredClone(d);
  const r = record(v);
  const l: Layout = {
    x: num(r.x, d.x, 0, 1),
    y: num(r.y, d.y, 0, 1),
    scale: num(r.scale, 1, 0.6, 1.6),
    visible: bool(r.visible, d.visible),
    locked: bool(r.locked, false),
  };
  // Only frames that draw a background keep its opacity; profiles from
  // before the setting take the (more transparent) default.
  if (d.background !== undefined) l.background = num(r.background, d.background, 0, 1);
  if (d.portrait !== undefined) l.portrait = bool(r.portrait, d.portrait);
  // A saved frame without parts keeps them at their built-in places, as it
  // looked when it was saved.
  const parts = isPartFrame(frame) ? cleanParts(r.parts, frame) : undefined;
  if (parts) l.parts = parts;
  const gap = isList(frame) ? cleanGap(r.gap) : undefined;
  if (gap !== undefined) l.gap = gap;
  const px = record(r.px);
  if (typeof px.x === "number" && typeof px.y === "number")
    l.px = { x: num(px.x, 0, -600, 600), y: num(px.y, 0, -600, 600) };
  if (frame === "chat" && r.fit === true) l.fit = true;
  return l;
}
/** A saved rite's id: `rite-` and up to 40 lower case letters, digits
 * and hyphens. */
export const RITE_ID = /^rite-[a-z0-9-]{1,40}$/;
/** A fresh rite id, unlike any of `existing`. */
export function newRiteId(existing: readonly string[]): string {
  const taken = new Set(existing);
  for (;;) {
    const id = `rite-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
    if (!taken.has(id)) return id;
  }
}
/** A rite's name as saved: trimmed, at most `MAX_RITE_NAME` characters,
 * "Rite" when empty. */
export function cleanRiteName(name: unknown): string {
  const trimmed = typeof name === "string" ? name.trim().slice(0, MAX_RITE_NAME).trim() : "";
  return trimmed || "Rite";
}
/** A rite's text as saved: at most `MAX_RITE_TEXT` characters. */
export function cleanRiteText(text: unknown): string {
  return typeof text === "string" ? text.slice(0, MAX_RITE_TEXT) : "";
}
/** Saved rites, checked: at most `MAX_RITES`, ids well formed and unique. */
function cleanRites(raw: unknown): SavedRite[] {
  const rites: SavedRite[] = [];
  const used = new Set<string>();
  if (Array.isArray(raw))
    for (const rawRite of raw) {
      if (rites.length >= MAX_RITES) break;
      const r = record(rawRite);
      if (typeof r.id !== "string" || !RITE_ID.test(r.id) || used.has(r.id)) continue;
      used.add(r.id);
      rites.push({ id: r.id, name: cleanRiteName(r.name), text: cleanRiteText(r.text) });
    }
  return rites;
}
/** Saved action bars, checked: at most `MAX_BARS` bars of at most
 * `MAX_SLOTS` slots, ids unique, unknown abilities emptied, a rite kept
 * only when `rites` holds it (it then takes the slot alone). */
/** Abilities nobody can press: no slot holds one. */
const PASSIVE: ReadonlySet<string> = new Set(
  SPELLS.filter((row) => row.passive).map((row) => row.id),
);
function cleanBars(raw: unknown, rites: ReadonlySet<string>): Bar[] {
  const used = new Set<string>();
  const bars: Bar[] = [];
  if (Array.isArray(raw))
    for (const rawBar of raw.slice(0, MAX_BARS)) {
      const b = record(rawBar),
        bid = id(b.id);
      if (!bid || used.has(bid)) continue;
      used.add(bid);
      const slots = (Array.isArray(b.slots) ? b.slots : [])
        .slice(0, MAX_SLOTS)
        .flatMap((rawSlot) => {
          const s = record(rawSlot),
            sid = id(s.id);
          if (!sid || used.has(sid)) return [];
          used.add(sid);
          if (typeof s.rite === "string" && rites.has(s.rite))
            return [{ id: sid, ability: null, rite: s.rite } satisfies Slot];
          return [
            {
              id: sid,
              ability: isAbilityId(s.ability) && !PASSIVE.has(s.ability) ? s.ability : null,
            },
          ];
        });
      if (!slots.length) {
        let suffix = 1;
        let recovered = `${bid.slice(0, 40)}-recovered`;
        while (used.has(recovered)) recovered = `${bid.slice(0, 40)}-recovered-${suffix++}`;
        used.add(recovered);
        slots.push({ id: recovered, ability: null });
      }
      bars.push({
        id: bid,
        slots,
        rows: Math.round(num(b.rows, 1, 1, slots.length)),
        vertical: bool(b.vertical, false),
        layout: cleanLayout(b.layout, barLayout()),
      });
    }
  return bars;
}
/** A saved chord pair, or `null` for one that is not a pair. */
function cleanPair(pair: unknown, seen: Chord[]): [Chord | null, Chord | null] | null {
  if (!Array.isArray(pair)) return null;
  return [0, 1].map((i) => {
    const c = record(pair[i]);
    const v: Chord = {
      code: typeof c.code === "string" ? c.code : "",
      ctrl: c.ctrl === true,
      alt: c.alt === true,
      shift: c.shift === true,
      meta: c.meta === true,
    };
    if (unsupported(v) || seen.some((s) => same(s, v))) return null;
    seen.push(v);
    return v;
  }) as [Chord | null, Chord | null];
}
/** The slot actions of `bars` (`slot:<id>`). */
function slotActions(bars: Bar[]) {
  return bars.flatMap((bar) => bar.slots.map((slot) => `slot:${slot.id}`));
}
/** Another class's saved bars and slot keys, checked; `null` without bars. */
function cleanClassBars(raw: unknown, rites: ReadonlySet<string>): ClassBars | null {
  const r = record(raw);
  const bars = cleanBars(r.bars, rites);
  if (!bars.length) return null;
  const saved = record(r.slots);
  const seen: Chord[] = [];
  const slots: Bindings = {};
  for (const action of slotActions(bars))
    slots[action] = cleanPair(saved[action], seen) ?? [null, null];
  return { bars, slots };
}
/** How many of a class's own abilities (not those every class has) sit on
 * `bars`. */
function ownAbilitiesPlaced(bars: Bar[], classId: string) {
  const kit = new Set(kitOf(classId));
  const every = new Set<string>(EVERY_CLASS_ABILITIES);
  return bars
    .flatMap((bar) => bar.slots)
    .filter((slot) => slot.ability && kit.has(slot.ability) && !every.has(slot.ability)).length;
}
/** The class a layout saved before per-class bars was set up for (ADR
 * 0128): the class with the most of its own abilities on it, the default
 * class on a tie or with none. The default bars, wherever they stand, as a new profile has them
 * are the default class's, though they carry every class's abilities that
 * fit (ADR 0064's test bars), so a class with more of them on it (the
 * Gladiator once the Sunwarden's crowd control took test bar slots) does
 * not take them. */
export function barsSetUpFor(bars: Bar[]): string {
  const slots = (all: Bar[]) => JSON.stringify(all.map((bar) => bar.slots));
  if (slots(bars) === slots(defaultConfig().bars)) return DEFAULT_CLASS;
  let best = DEFAULT_CLASS;
  let most = ownAbilitiesPlaced(bars, DEFAULT_CLASS);
  for (const row of CLASSES) {
    const placed = ownAbilitiesPlaced(bars, row.id);
    if (placed > most) {
      best = row.id;
      most = placed;
    }
  }
  return best;
}
export function validateConfig(value: unknown): Config {
  const r = record(value),
    d = defaultConfig();
  // Rites before bars: a slot keeps only a rite the profile has.
  const rites = cleanRites(r.rites);
  const riteIds = new Set(rites.map((rite) => rite.id));
  const bars = cleanBars(r.bars, riteIds);
  let safeBars = bars.length ? bars : d.bars;
  const bindings = defaults(safeBars);
  const rawBindings = { ...record(r.bindings) };
  // Additive migration for saved single-spell profiles (from before
  // `offeredSpells`, which later profiles carry): populate slots 2-4 with
  // Rift Bolt, Quell, and Mend (and default Digit2-Digit4 if unbound/unused)
  // when none of the new spells have been placed yet and slots 2-4 are empty.
  const firstBar = safeBars[0];
  const hasNewSpells = safeBars.some((bar) =>
    bar.slots.some((slot) => slot.ability !== null && slot.ability !== "pulse"),
  );
  if (
    !Array.isArray(r.offeredSpells) &&
    !hasNewSpells &&
    firstBar &&
    firstBar.slots.length >= 4 &&
    firstBar.slots[0].ability === "pulse" &&
    firstBar.slots.slice(1, 4).every(slotEmpty)
  ) {
    const taken = (candidate: Chord | null) =>
      !!candidate &&
      Object.values(rawBindings).some(
        (pair) => Array.isArray(pair) && pair.some((c) => same(record(c) as Chord, candidate)),
      );
    for (let i = 1; i < KIT_ABILITIES.length; i += 1) {
      // Slots 2-4 are empty (checked above); one past them (Break Free's
      // slot 5) is filled only if it is there and empty, never overwritten.
      const slot = firstBar.slots[i];
      if (!slot || !slotEmpty(slot)) continue;
      slot.ability = KIT_ABILITIES[i];
      const action = `slot:${firstBar.slots[i].id}`;
      const existing = rawBindings[action];
      const emptyBinding =
        !Array.isArray(existing) ||
        existing.every((entry) => !entry || typeof record(entry).code !== "string");
      const fallback = bindings[action]?.[0] ?? null;
      if (emptyBinding && fallback && !taken(fallback)) {
        rawBindings[action] = [fallback, null];
      }
    }
  }
  // Abilities added since the profile was saved (ADR 0064's test spells)
  // are placed once, on empty slots or a bar of their own; profiles from
  // before the list were offered the kit as it was then, without the
  // abilities every class has since (Break Free, ADR 0104).
  const offered = Array.isArray(r.offeredSpells)
    ? r.offeredSpells.filter(isAbilityId)
    : KIT_ABILITIES.filter((ability) => !EVERY_CLASS_ABILITIES.includes(ability));
  // Such an ability goes to its own slot on the first bar (Break Free's is
  // slot 5, as on a new bar) when that is empty, else to the first empty
  // slot with the rest.
  const placed = new Set(safeBars.flatMap((bar) => bar.slots.map((slot) => slot.ability)));
  for (const [index, ability] of KIT_ABILITIES.entries()) {
    if (!EVERY_CLASS_ABILITIES.includes(ability) || offered.includes(ability)) continue;
    const home = safeBars[0]?.slots[index];
    if (!placed.has(ability) && home && slotEmpty(home)) home.ability = ability;
  }
  safeBars = offerAbilities(safeBars, offered);
  for (const action of actionList(safeBars)) bindings[action] ??= [null, null];
  // Newly introduced defaults must not steal existing custom chords.
  for (const action of [
    "toggleEnemyNameplates",
    "toggleFriendlyNameplates",
    "toggleSheath",
    "interact",
    "previousTarget",
    "inventory",
    "character",
    "rites",
    "clearFocus",
    "combatLog",
    "deathRecap",
    "adminPanel",
    "toggleMute",
  ]) {
    if (
      !(action in rawBindings) &&
      Object.values(rawBindings).some(
        (pair) =>
          Array.isArray(pair) && pair.some((c) => same(record(c) as Chord, bindings[action][0])),
      )
    )
      rawBindings[action] = [null, null];
  }
  // Autorun has two defaults; drop only the ones an existing profile already uses.
  if (!("autorun" in rawBindings)) {
    const taken = (d: Chord | null) =>
      Object.values(rawBindings).some(
        (pair) => Array.isArray(pair) && pair.some((c) => same(record(c) as Chord, d)),
      );
    rawBindings.autorun = bindings.autorun.map((d) => (taken(d) ? null : d));
  }
  // Existing custom Space assignments take precedence over the new default.
  if (
    !("jump" in rawBindings) &&
    Object.values(rawBindings).some(
      (pair) => Array.isArray(pair) && pair.some((c) => same(record(c) as Chord, bindings.jump[0])),
    )
  )
    rawBindings.jump = [null, null];
  // Additive migration for profiles saved before the Escape menu existed.
  // Move only the old default clear-target Escape; preserve other custom uses.
  if (!("menu" in rawBindings)) {
    const isEscape = (value: unknown) => {
      const c = record(value);
      return c.code === "Escape" && !c.ctrl && !c.alt && !c.shift && !c.meta;
    };
    const clear = rawBindings.clearTarget;
    if (Array.isArray(clear) && clear.some(isEscape)) {
      rawBindings.clearTarget = clear.map((c) =>
        isEscape(c) ? defaults(safeBars).clearTarget[0] : c,
      );
    }
    const customEscape = Object.entries(rawBindings).some(
      ([action, pair]) => action !== "clearTarget" && Array.isArray(pair) && pair.some(isEscape),
    );
    if (customEscape) rawBindings.menu = [null, null];
  }
  const seen: Chord[] = [];
  for (const action of actionList(safeBars)) {
    const pair = cleanPair(rawBindings[action], seen);
    if (pair) bindings[action] = pair;
  }
  // Defaults for missing actions can also collide with imported keys.
  seen.length = 0;
  for (const action of actionList(safeBars))
    bindings[action] = bindings[action].map((c) => {
      if (!c || seen.some((s) => same(s, c))) return null;
      seen.push(c);
      return c;
    }) as Bindings[string];
  const frames = record(r.frames);
  const saved = Object.values(frames);
  const places =
    saved.length && !saved.some((frame) => record(frame).px) ? earlierFrames() : d.frames;
  // Per-class bars (ADR 0128): a layout saved before them belongs to the
  // class it was set up for.
  const barsClass =
    typeof r.barsClass === "string" && classById(r.barsClass)
      ? r.barsClass
      : barsSetUpFor(safeBars);
  const classBars: Record<string, ClassBars> = {};
  for (const [classId, raw] of Object.entries(record(r.classBars))) {
    if (classId === barsClass || !classById(classId)) continue;
    const saved = cleanClassBars(raw, riteIds);
    if (saved) classBars[classId] = saved;
  }
  return {
    bars: safeBars,
    bindings,
    barsClass,
    classBars,
    frames: {
      player: cleanLayout(frames.player, places.player, "player"),
      target: movedDefault(
        cleanLayout(frames.target, places.target, "target"),
        OLD_TARGET,
        places.target,
      ),
      focus: cleanLayout(frames.focus, places.focus, "focus"),
      opponents: cleanLayout(frames.opponents, places.opponents, "opponents"),
      team: cleanLayout(frames.team, places.team, "team"),
      unitTooltip: movedDefault(
        cleanLayout(frames.unitTooltip, places.unitTooltip, "unitTooltip"),
        OLD_UNIT_TOOLTIP,
        places.unitTooltip,
      ),
      castBar: cleanLayout(frames.castBar, places.castBar, "castBar"),
      chat: movedDefault(cleanLayout(frames.chat, places.chat, "chat"), OLD_CHAT, places.chat),
      launcher: movedDefault(
        cleanLayout(frames.launcher, places.launcher, "launcher"),
        OLD_LAUNCHER,
        places.launcher,
      ),
      playerBuffs: cleanLayout(frames.playerBuffs, places.playerBuffs, "playerBuffs"),
      playerDebuffs: cleanLayout(frames.playerDebuffs, places.playerDebuffs, "playerDebuffs"),
      controlAlert: cleanLayout(frames.controlAlert, places.controlAlert, "controlAlert"),
      performance: cleanLayout(frames.performance, places.performance, "performance"),
    },
    castBarAttached: bool(r.castBarAttached, false),
    arenaCastTarget: bool(r.arenaCastTarget, true),
    arenaDrSize: Math.round(
      num(r.arenaDrSize, DR_ICON_SIZE.initial, DR_ICON_SIZE.min, DR_ICON_SIZE.max),
    ),
    chatSize: newDefaultChatSize(cleanChatSize(r.chatSize), bool(r.chatSizeCustom, false)),
    // The chat no longer attaches to the launcher.
    chatAttached: false,
    chatSizeCustom: bool(r.chatSizeCustom, false),
    // Profiles from before the flag: a height other than the old default
    // was the player's own (height-only resizes set no flag then).
    chatHeightCustom: bool(
      r.chatHeightCustom,
      cleanChatSize(r.chatSize).height !== OLD_CHAT_HEIGHT,
    ),
    assignmentsLocked: bool(r.assignmentsLocked, false),
    showEmptySlots: bool(r.showEmptySlots, true),
    castBufferMs: Math.round(
      num(r.castBufferMs, CAST_BUFFER_MS.initial, CAST_BUFFER_MS.min, CAST_BUFFER_MS.max),
    ),
    groundCastAtCursor: bool(r.groundCastAtCursor, false),
    auraDispelColours: bool(r.auraDispelColours, false),
    nameplates: {
      friendly: bool(record(r.nameplates).friendly, true),
      enemy: bool(record(r.nameplates).enemy, true),
    },
    unitNames: {
      own: bool(record(r.unitNames).own, DEFAULT_UNIT_NAMES.own),
      others: bool(record(r.unitNames).others, DEFAULT_UNIT_NAMES.others),
      size: num(record(r.unitNames).size, NAME_SIZE.initial, NAME_SIZE.min, NAME_SIZE.max),
    },
    uiScale: num(r.uiScale, UI_SCALE.initial, UI_SCALE.min, UI_SCALE.max),
    font: oneOf(
      r.font,
      FONTS.map((f) => f.id),
      DEFAULT_FONT,
    ),
    barText: {
      style: oneOf(record(r.barText).style, ["actual", "percent"], DEFAULT_BAR_TEXT.style),
      show: oneOf(record(r.barText).show, ["always", "hover"], DEFAULT_BAR_TEXT.show),
    },
    controlAlert: {
      enabled: bool(record(r.controlAlert).enabled, DEFAULT_CONTROL_ALERT.enabled),
      scope: oneOf(
        record(r.controlAlert).scope,
        ["all", "lossOfControl"],
        DEFAULT_CONTROL_ALERT.scope,
      ),
    },
    alerts: {
      lowHealth: cleanAlert(record(r.alerts).lowHealth, DEFAULT_ALERTS.lowHealth),
      lowResource: cleanAlert(record(r.alerts).lowResource, DEFAULT_ALERTS.lowResource),
    },
    nameplateStyle: cleanNameplateStyle(
      record(r.nameplateStyle),
      // Profiles from before the setting overlap, as they did.
      Object.keys(r).length ? DEFAULT_NAMEPLATE_STYLE.stacking : d.nameplateStyle.stacking,
    ),
    cooldownNumbers: {
      enabled: bool(record(r.cooldownNumbers).enabled, DEFAULT_COOLDOWN_NUMBERS.enabled),
    },
    layoutGrid: {
      show: bool(record(r.layoutGrid).show, DEFAULT_LAYOUT_GRID.show),
      snap: bool(record(r.layoutGrid).snap, DEFAULT_LAYOUT_GRID.snap),
      size:
        Math.round(
          num(record(r.layoutGrid).size, DEFAULT_LAYOUT_GRID.size, GRID_SIZE.min, GRID_SIZE.max) /
            GRID_SIZE.step,
        ) * GRID_SIZE.step,
    },
    offeredSpells: [...ABILITY_IDS],
    rites,
  };
}
export const NOT_A_PROFILE = "That is not a profile file.";
/** A refusal worded for the player. */
export class ProfileError extends Error {}
export function parsePreferences(text: string): Preferences {
  if (text.length > 200_000) throw new ProfileError("That file is too large (200 KB at most).");
  const r = record(JSON.parse(text));
  // Version 0 was the pre-profile single-configuration export.
  if (r.version === 0)
    return {
      version: 1,
      active: "migrated",
      profiles: [{ id: "migrated", name: "Migrated", config: validateConfig(r.config) }],
    };
  if (r.version !== 1)
    throw new ProfileError("Those profiles are from another version of the game.");
  if (!Array.isArray(r.profiles) || !r.profiles.length || r.profiles.length > MAX_PROFILES)
    throw new ProfileError(NOT_A_PROFILE);
  const used = new Set<string>();
  const profiles = r.profiles.map((v) => {
    const p = record(v),
      pid = id(p.id);
    if (!pid || used.has(pid)) throw new ProfileError(NOT_A_PROFILE);
    used.add(pid);
    return {
      id: pid,
      name: typeof p.name === "string" ? p.name.trim().slice(0, 40) || "Unnamed" : "Unnamed",
      config: validateConfig(p.config),
    };
  });
  return {
    version: 1,
    active: profiles.some((p) => p.id === r.active) ? (r.active as string) : profiles[0].id,
    profiles,
  };
}

/** The first default width, which profiles saved before it grew. */
const OLD_CHAT_WIDTH = 360;
/** The default height, which profiles from before `chatHeightCustom` saved. */
const OLD_CHAT_HEIGHT = 210;
/** A chat still at the first default width (never sized by the player)
 * takes the new default. */
function newDefaultChatSize(size: ChatSize, custom: boolean): ChatSize {
  return !custom && size.width === OLD_CHAT_WIDTH
    ? { ...size, width: CHAT_SIZE.initial.width }
    : size;
}
function cleanChatSize(raw: unknown): ChatSize {
  const value = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const number = (n: unknown, fallback: number) =>
    typeof n === "number" && Number.isFinite(n) ? n : fallback;
  return clampChatSize({
    width: number(value.width, CHAT_SIZE.initial.width),
    height: number(value.height, CHAT_SIZE.initial.height),
  });
}

/** Defaults earlier versions saved into every profile. */
const OLD_LAUNCHER = [layout(0.99, 0.74), layout(1, 0.66), layout(0, 1)];
/** Earlier target defaults: beside the 236 px player frame, (briefly) far
 * to its right, then beside the 336 px frame. */
const OLD_TARGET = [layout(0.19, 0.04), layout(0.55, 0.04), layout(0.26, 0.04)];
const OLD_CHAT = [layout(0.01, 0.7), layout(0.01, 0.97), layout(0.04, 1)];
/** The unit tooltip's corner, which the launcher's row now takes. */
const OLD_UNIT_TOOLTIP = [layout(1, 1)];
function sameLayout(a: Layout, b: Layout) {
  return (
    a.x === b.x &&
    a.y === b.y &&
    a.scale === b.scale &&
    a.visible === b.visible &&
    a.locked === b.locked
  );
}
/** A frame still at an old default moves to the new one; a frame the
 * player placed stays. */
function movedDefault(value: Layout, olds: Layout[], next: Layout) {
  return olds.some((old) => sameLayout(value, old)) ? next : value;
}
/** A class's first bars (ADR 0128): the current bars' places, sizes and
 * slots with what the class can press in data order across them, and more bars
 * (up to `MAX_BARS`, stacked above the first) while the kit needs them. */
export function barsForClass(current: readonly Bar[], classId: string): Bar[] {
  const kit = kitOf(classId).filter((ability) => !PASSIVE.has(ability));
  const bars: Bar[] = current.map((bar) => ({
    ...bar,
    layout: { ...bar.layout },
    slots: bar.slots.map(({ rite: _rite, ...slot }) => ({ ...slot, ability: null })),
  }));
  const taken = new Set(bars.flatMap((bar) => [bar.id, ...bar.slots.map((slot) => slot.id)]));
  const clashes = (barId: string) =>
    taken.has(barId) || newBar(barId).slots.some((slot) => taken.has(slot.id));
  const first = bars[0]?.layout ?? barLayout();
  let n = bars.length + 1;
  while (
    bars.reduce((sum, bar) => sum + bar.slots.length, 0) < kit.length &&
    bars.length < MAX_BARS
  ) {
    while (clashes(`bar-${n}`)) n += 1;
    const bar = newBar(`bar-${n}`);
    const above = bars.length;
    bars.push({
      ...bar,
      slots: bar.slots.map((slot) => ({ ...slot, ability: null })),
      layout: first.px
        ? barLayout(above)
        : { ...first, y: clamp(first.y - CLASS_BAR_STEP * above, 0, 1) },
    });
    taken.add(bar.id);
    for (const slot of bar.slots) taken.add(slot.id);
  }
  const slots = bars.flatMap((bar) => bar.slots);
  kit.forEach((ability, index) => {
    if (slots[index]) slots[index].ability = ability;
  });
  return bars;
}
/** How far above the one before each added bar of a class's first bars
 * starts (a fraction of the screen's free height). */
const CLASS_BAR_STEP = 0.06;

/** The bindings of `bars`' slots in `bindings` (unbound where missing). */
function slotBindings(bindings: Bindings, bars: Bar[]): Bindings {
  return Object.fromEntries(
    slotActions(bars).map((action) => [action, bindings[action] ?? [null, null]]),
  );
}

/** Whether `bars` and their slot keys are still a new profile's: the
 * default class's bars as `defaultConfig` makes them, never changed. */
function untouchedDefault(bars: Bar[], slots: Bindings, first: Bar[]) {
  const fresh = defaultConfig();
  return (
    JSON.stringify(bars) === JSON.stringify(first) &&
    JSON.stringify(slots) === JSON.stringify(slotBindings(fresh.bindings, fresh.bars))
  );
}

/** The configuration with class `classId`'s action bars in play (ADR
 * 0128): the bars in play and their slot keys are kept for the class they
 * belong to, and the new class's come back, or, the first time, it gets
 * the current bars' layout and slot keys with its own kit on them. The
 * default class's bars as a new profile has them are not kept (a fresh
 * profile stores nothing for a class never set up): the default class
 * gets them back from the defaults. Keys of the global actions stay as
 * they are; a slot key one of them has taken since is left unbound. The
 * same configuration for the class in play. */
export function switchClassBars(config: Config, classId: string): Config {
  if (classId === config.barsClass || !classById(classId)) return config;
  const kept = { bars: config.bars, slots: slotBindings(config.bindings, config.bars) };
  const fresh = defaultConfig();
  const first = firstBars(config);
  const saved =
    config.classBars[classId] ??
    (classId === DEFAULT_CLASS
      ? { bars: first, slots: slotBindings(fresh.bindings, first) }
      : undefined);
  const bars = saved?.bars ?? barsForClass(config.bars, classId);
  const slots = saved?.slots ?? slotBindings(config.bindings, bars);
  const global: Bindings = Object.fromEntries(
    GLOBAL_ACTIONS.map((action) => [action, config.bindings[action] ?? [null, null]]),
  );
  const globalChords = Object.values(global).flat();
  const bindings: Bindings = { ...global };
  for (const action of slotActions(bars)) {
    const pair = slots[action] ?? [null, null];
    bindings[action] = pair.map((chord) =>
      chord && globalChords.some((taken) => same(taken, chord)) ? null : chord,
    ) as Bindings[string];
  }
  const classBars = { ...config.classBars };
  if (config.barsClass === DEFAULT_CLASS && untouchedDefault(kept.bars, kept.slots, first))
    delete classBars[config.barsClass];
  else classBars[config.barsClass] = kept;
  delete classBars[classId];
  return { ...config, bars, bindings, barsClass: classId, classBars };
}
