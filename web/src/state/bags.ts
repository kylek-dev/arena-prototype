// The bags' arrangement (ADR 0153), kept per account in this browser's
// localStorage like the action bar layout (`state/config`), under
// `arena-bags:<account id>`. The door does not store it: the arrangement is
// a preference, and items it no longer lists simply leave their slots.

import {
  arrange,
  bagStorageKey,
  moveItem,
  parseBagSlots,
  sameSlots,
  storeBagSlots,
  type BagSlots,
} from "../domain/bags";
import type { Item } from "../domain/rewards";
import { createStore } from "./store";

type BagStorage = Pick<Storage, "getItem" | "setItem">;

function defaultStorage(): BagStorage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}
let storage: BagStorage | null = defaultStorage();
/** Swaps the storage (tests); `null` keeps arrangements in memory only. */
export function setBagStorage(next: BagStorage | null) {
  storage = next;
  bagLayouts.set({});
}

/** The arrangements read or changed this session, by account id (`""`
 * without one, never stored). */
export const bagLayouts = createStore<Record<string, BagSlots>>({});

function saved(account: string): BagSlots | null {
  const known = bagLayouts.get()[account];
  if (known) return known;
  if (!account || !storage) return null;
  try {
    return parseBagSlots(storage.getItem(bagStorageKey(account)));
  } catch {
    return null;
  }
}

/** The slots `items` (physical, oldest first) sit in for `account`. */
export function bagSlotsFor(account: string, items: readonly Pick<Item, "id">[]): BagSlots {
  return arrange(saved(account), items);
}

/** Keeps `slots` as `account`'s arrangement, and stores it. */
export function keepBagSlots(account: string, slots: BagSlots) {
  const known = saved(account);
  if (known && sameSlots(known, slots)) {
    if (!bagLayouts.get()[account]) bagLayouts.set({ ...bagLayouts.get(), [account]: known });
    return;
  }
  bagLayouts.set({ ...bagLayouts.get(), [account]: slots });
  if (!account || !storage) return;
  try {
    storage.setItem(bagStorageKey(account), storeBagSlots(slots));
  } catch {
    // Full or blocked storage: the arrangement lasts for this session.
  }
}

/** Moves the item in slot `from` to slot `to` (swapping), and keeps it. */
export function moveBagItem(
  account: string,
  items: readonly Pick<Item, "id">[],
  from: number,
  to: number,
) {
  const slots = bagSlotsFor(account, items);
  const next = moveItem(slots, from, to);
  if (next !== slots) keepBagSlots(account, next);
}
