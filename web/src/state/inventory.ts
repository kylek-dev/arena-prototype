// The logged-in account's level, wallets, items and the drop odds (ADR
// 0090), read from the door when the inventory opens.

import { parseInventory, type Inventory } from "../domain/rewards";
import { createStore } from "./store";

export type InventoryState = {
  status: "idle" | "loading" | "ready" | "unavailable";
  inventory: Inventory | null;
};
export const inventory = createStore<InventoryState>({ status: "idle", inventory: null });

/** Reads the inventory; a failed read keeps what is already shown. */
export async function loadInventory() {
  const shown = inventory.get();
  if (shown.status === "loading") return;
  inventory.set({ ...shown, status: "loading" });
  const failed = () =>
    inventory.set({
      status: shown.inventory ? "ready" : "unavailable",
      inventory: shown.inventory,
    });
  try {
    const answer = await fetch(new URL("/api/inventory", window.location.origin), {
      credentials: "same-origin",
      cache: "no-store",
    });
    const read = answer.ok ? parseInventory(await answer.json()) : null;
    if (read) inventory.set({ status: "ready", inventory: read });
    else failed();
  } catch {
    failed();
  }
}
