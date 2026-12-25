// The bags (ADR 0153): a grid of slots holding the account's physical
// items (dyes and banners today; any kind that declares itself physical
// in `domain/rewards`), arranged by the player like the action bars. The
// door lists what is owned; the arrangement is the player's own and is kept
// in this browser per account (`state/bags`). Pure, so it is unit tested.

import { isPhysical, type Item } from "./rewards";

/** Slots in a row, and the rows there always are (ADR 0192). An arrangement
 * saved when there were fewer keeps its places and gains the rest. */
export const BAG_COLUMNS = 8;
export const BAG_ROWS = 15;
export const BAG_SLOTS = BAG_COLUMNS * BAG_ROWS;
/** The most slots ever kept, so a stored layout cannot grow without end. */
const MAX_SLOTS = 1_000;

/** Each slot's item id, or `null` when empty. */
export type BagSlots = (string | null)[];

const ITEM_ID = /^[a-z0-9-]{1,64}$/;

/** The physical items of `items`, oldest first (the order new ones fill
 * the bags in), then by id for items acquired in the same second. */
export function physicalItems<T extends Item & { acquired?: number }>(items: readonly T[]): T[] {
  return items
    .filter((item) => isPhysical(item.kind))
    .sort((a, b) => (a.acquired ?? 0) - (b.acquired ?? 0) || (a.id < b.id ? -1 : 1));
}

/** The slots `items` sit in, from the saved arrangement: an item keeps its
 * saved slot; one the door no longer lists leaves its slot empty; a new
 * one takes the first empty slot. The bags grow by whole rows when full,
 * so no item is ever left out. */
export function arrange(saved: BagSlots | null, items: readonly Pick<Item, "id">[]): BagSlots {
  const owned = new Set(items.map((item) => item.id));
  const slots: BagSlots = [];
  const placed = new Set<string>();
  for (const id of saved ?? []) {
    // A slot whose item is gone, or a repeat of one already placed, is empty.
    if (id && owned.has(id) && !placed.has(id)) {
      slots.push(id);
      placed.add(id);
    } else slots.push(null);
  }
  while (slots.length < BAG_SLOTS) slots.push(null);
  for (const { id } of items) {
    if (placed.has(id)) continue;
    let free = slots.indexOf(null);
    if (free < 0) {
      free = slots.length;
      for (let i = 0; i < BAG_COLUMNS; i += 1) slots.push(null);
    }
    slots[free] = id;
    placed.add(id);
  }
  // Rows past those that hold nothing go again.
  while (slots.length > BAG_SLOTS && slots.slice(-BAG_COLUMNS).every((id) => id === null))
    slots.length -= BAG_COLUMNS;
  return slots;
}

/** Moves the item in slot `from` to slot `to`, swapping with what was
 * there (the action bar's feel); the same slots when nothing moves. */
export function moveItem(slots: BagSlots, from: number, to: number): BagSlots {
  if (from === to || !slots[from] || to < 0 || to >= slots.length) return slots;
  const next = [...slots];
  [next[from], next[to]] = [next[to], next[from]];
  return next;
}

export const sameSlots = (a: BagSlots, b: BagSlots) =>
  a.length === b.length && a.every((id, i) => id === b[i]);

/** A stored arrangement; `null` when absent or not understood (the bags
 * then fill in acquisition order). */
export function parseBagSlots(raw: string | null): BagSlots | null {
  if (!raw) return null;
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    return null;
  }
  if (!value || typeof value !== "object") return null;
  const { version, slots } = value as { version?: unknown; slots?: unknown };
  if (version !== 1 || !Array.isArray(slots)) return null;
  if (slots.length > MAX_SLOTS) return null;
  return slots.map((id) => (typeof id === "string" && ITEM_ID.test(id) ? id : null));
}

/** The arrangement as stored. */
export const storeBagSlots = (slots: BagSlots) => JSON.stringify({ version: 1, slots });

/** The storage key of an account's arrangement. */
export const bagStorageKey = (account: string) => `arena-bags:${account}`;
