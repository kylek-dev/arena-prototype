import type { SpellKey } from "../casting";
import { SPELLS } from "../../generated/spells.js";
import { BAR_BACKGROUND, barLayout, layout, type Layout } from "../layout/model";
export type AbilityId = SpellKey;
const ids = (rows: typeof SPELLS) => rows.map((spell) => spell.id);
const crowdControl = (spell: (typeof SPELLS)[number]) =>
  spell.effects.some((effect) => effect.type === "ApplyCC");
/** The tag the shared arena kit's abilities carry in the data (ADR 0048:
 * Pulse, Rift Bolt, Quell and Mend, the test class's since the
 * PlagueDoctor's own kit replaced them). */
export const SHARED_KIT_TAG = "shared_kit";
/** The shared arena kit's spells and the abilities every playable class
 * has (no class of their own: Break Free, ADR 0104). */
export const isSharedKitSpell = (spell: (typeof SPELLS)[number]): boolean =>
  spell.class === null || (spell.tags ?? []).includes(SHARED_KIT_TAG);
const shared = isSharedKitSpell;
/** The shared arena kit, in data order: a new bar starts with these, Break
 * Free in slot 5 (its default slot may move with the action bar work of
 * phase 2). */
export const KIT_ABILITIES: readonly AbilityId[] = ids(SPELLS.filter(shared));
/** The abilities every playable class has, with no class of their own
 * (Break Free, ADR 0104): part of the kit, added after it was first offered. */
export const EVERY_CLASS_ABILITIES: readonly AbilityId[] = ids(
  SPELLS.filter((spell) => spell.class === null),
);
/** The other abilities (the effect test spells of ADR 0064) other than
 * crowd control, in data order. */
export const EFFECT_TEST_ABILITIES: readonly AbilityId[] = ids(
  SPELLS.filter((spell) => !shared(spell) && !crowdControl(spell)),
);
/** The other crowd control abilities (ADR 0064), in data order. */
export const CROWD_CONTROL_TEST_ABILITIES: readonly AbilityId[] = ids(
  SPELLS.filter((spell) => !shared(spell) && crowdControl(spell)),
);
/** Every ability, in the spellbook's order. */
export const ABILITY_IDS: readonly AbilityId[] = [
  ...KIT_ABILITIES,
  ...EFFECT_TEST_ABILITIES,
  ...CROWD_CONTROL_TEST_ABILITIES,
];
export function isAbilityId(value: unknown): value is AbilityId {
  return typeof value === "string" && (ABILITY_IDS as readonly string[]).includes(value);
}
/** An action bar slot: it holds an ability, a rite (the id of one of the
 * profile's saved rites, `SavedRite`), or nothing; never both. */
export type Slot = { id: string; ability: AbilityId | null; rite?: string };
/** Whether a slot holds nothing (no ability, no rite). */
export const slotEmpty = (slot: Slot) => slot.ability === null && !slot.rite;
/** `slot` holding only `ability` (any rite it held is gone). */
function withAbility(slot: Slot, ability: AbilityId | null): Slot {
  const { rite: _rite, ...rest } = slot;
  return { ...rest, ability };
}
export type Bar = { id: string; slots: Slot[]; rows: number; vertical: boolean; layout: Layout };
export const MAX_BARS = 4;
export const MAX_SLOTS = 12;
export function newBar(id: string, index = 0): Bar {
  return {
    id,
    slots: Array.from({ length: 12 }, (_, i) => ({
      id: `${id}-s${i + 1}`,
      ability: i < KIT_ABILITIES.length ? KIT_ABILITIES[i] : null,
    })),
    rows: 1,
    vertical: false,
    layout: barLayout(index),
  };
}
/** Places abilities a profile was never `offered` and has not placed (the
 * effect test spells of ADR 0064, and any ability added later): the kit and
 * effect spells on empty slots in bar order, crowd control on a small bar of
 * its own (two rows, bottom right) while there is room for one (else on
 * empty slots).
 * What finds no slot stays in the spellbook. */
export function offerAbilities(bars: Bar[], offered: readonly AbilityId[]): Bar[] {
  const placed = new Set(bars.flatMap((bar) => bar.slots.map((slot) => slot.ability)));
  const fresh = (group: readonly AbilityId[]) =>
    group.filter((ability) => !offered.includes(ability) && !placed.has(ability));
  const out = bars.map((bar) => ({ ...bar, slots: bar.slots.map((slot) => ({ ...slot })) }));
  const fill = (abilities: AbilityId[]) => {
    const empty = out.flatMap((bar) => bar.slots.filter(slotEmpty));
    for (const [index, ability] of abilities.entries()) {
      if (empty[index]) empty[index].ability = ability;
    }
  };
  fill(fresh([...KIT_ABILITIES, ...EFFECT_TEST_ABILITIES]));
  const control = fresh(CROWD_CONTROL_TEST_ABILITIES);
  if (control.length && out.length < MAX_BARS) {
    const taken = new Set(out.flatMap((bar) => [bar.id, ...bar.slots.map((slot) => slot.id)]));
    const clashes = (id: string) =>
      taken.has(id) || newBar(id).slots.some((slot) => taken.has(slot.id));
    let id = "bar-crowd-control";
    for (let n = 2; clashes(id); n += 1) id = `bar-crowd-control-${n}`;
    // A compact block of two rows in the bottom-right corner, clear of the
    // centred first bar on screens from 1280 px wide.
    const bar = newBar(id);
    bar.slots = bar.slots
      .slice(0, Math.max(control.length, 1))
      .map((slot, index) => ({ ...slot, ability: control[index] ?? null }));
    bar.rows = Math.min(2, bar.slots.length);
    // (A new profile puts it above the first: `placeBars`.)
    bar.layout = layout(1, 0.92, BAR_BACKGROUND);
    out.push(bar);
  } else {
    fill(control);
  }
  return out;
}
export type Placement = { ability: AbilityId; source?: string; copy?: boolean };
export function removeAssignment(bars: Bar[], source: string, ability: AbilityId): Bar[] {
  if (!bars.some((b) => b.slots.some((s) => s.id === source && s.ability === ability))) return bars;
  return bars.map((b) => ({
    ...b,
    slots: b.slots.map((s) => (s.id === source ? { ...s, ability: null } : s)),
  }));
}
export function place(bars: Bar[], destination: string, payload: Placement): Bar[] {
  const all = bars.flatMap((b) => b.slots);
  const to = all.find((s) => s.id === destination);
  const from = payload.source ? all.find((s) => s.id === payload.source) : undefined;
  if (
    !to ||
    !isAbilityId(payload.ability) ||
    (payload.source && (!from || from.ability !== payload.ability)) ||
    from === to
  )
    return bars;
  return bars.map((b) => ({
    ...b,
    slots: b.slots.map((s) =>
      s.id === destination
        ? withAbility(s, payload.ability)
        : s.id === from?.id && !payload.copy
          ? // A swap: the source takes what the destination held, a rite too.
            to.rite
            ? { ...withAbility(s, null), rite: to.rite }
            : withAbility(s, to.ability)
          : s,
    ),
  }));
}
/** Puts rite `riteId` in slot `slotId`, as dropping a spell there does
 * (whatever the slot held goes). Unchanged when there is no such slot. */
export function placeRiteInBars(bars: Bar[], slotId: string, riteId: string): Bar[] {
  if (!bars.some((b) => b.slots.some((s) => s.id === slotId))) return bars;
  return bars.map((b) => ({
    ...b,
    slots: b.slots.map((s) => (s.id === slotId ? { ...withAbility(s, null), rite: riteId } : s)),
  }));
}
/** Empties every slot of `bars` holding a rite `keep` rejects (a deleted
 * or unknown one). The same array when none does. */
export function removeRitesFromBars(bars: Bar[], keep: (riteId: string) => boolean): Bar[] {
  if (!bars.some((b) => b.slots.some((s) => s.rite && !keep(s.rite)))) return bars;
  return bars.map((b) => ({
    ...b,
    slots: b.slots.map((s) => (s.rite && !keep(s.rite) ? withAbility(s, null) : s)),
  }));
}
