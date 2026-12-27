// The logged-in account's level, wallets, items and the drop odds (ADR
// 0090), read from the door when the inventory opens or the player logs
// in; and the forge, the infusions (weapon glows) worn (ADR 0150) and the
// title worn (ADR 0153), changed here.

import {
  parseCrafted,
  parseInventory,
  parseTitleAnswer,
  refusalText,
  type Hand,
  type Inventory,
  type Item,
} from "../domain/rewards";
import { createStore } from "./store";

export type InventoryState = {
  status: "idle" | "loading" | "ready" | "unavailable";
  inventory: Inventory | null;
};
export const inventory = createStore<InventoryState>({ status: "idle", inventory: null });

/** The forge's, the infusion picker's and the title picker's last answer:
 * busy with an item, a weapon or `title`, what was made, or why not. */
export type ForgeState = {
  busy: string | null;
  made: Item | null;
  error: string | null;
};
export const forgeState = createStore<ForgeState>({ busy: null, made: null, error: null });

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

/** Forgets the inventory (logged out). */
export function clearInventory() {
  inventory.set({ status: "idle", inventory: null });
  forgeState.set({ busy: null, made: null, error: null });
}

async function post(path: string, body: unknown): Promise<{ ok: boolean; json: unknown }> {
  const answer = await fetch(new URL(path, window.location.origin), {
    method: "POST",
    credentials: "same-origin",
    cache: "no-store",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  let json: unknown = null;
  try {
    json = await answer.json();
  } catch {
    json = null;
  }
  // The limit by address answers without a body.
  if (answer.status === 429) json = { error: "rate_limited" };
  return { ok: answer.ok, json };
}

const errorCode = (json: unknown) => {
  const error = (json as { error?: unknown } | null)?.error;
  return typeof error === "string" ? error : null;
};

/** Makes `id` at the forge; on success it is owned and the wallets show
 * what is left. */
export async function craft(id: string) {
  if (forgeState.get().busy) return;
  forgeState.set({ busy: id, made: null, error: null });
  try {
    const { ok, json } = await post("/api/forge", { item: id });
    const crafted = ok ? parseCrafted(json) : null;
    if (!crafted) {
      forgeState.set({ busy: null, made: null, error: refusalText(errorCode(json)) });
      return;
    }
    const read = inventory.get().inventory;
    if (read)
      inventory.set({
        status: "ready",
        inventory: {
          ...read,
          wallet: crafted.wallet,
          items: [...read.items, { ...crafted.item, acquired: Math.floor(Date.now() / 1000) }],
        },
      });
    forgeState.set({ busy: null, made: crafted.item, error: null });
  } catch {
    forgeState.set({ busy: null, made: null, error: refusalText("offline") });
  }
}

/** The hands the Infusions tab dresses, kept while the page is open. */
export const infusionHands = createStore<Hand | "both">("both");

/** Wears `glow` on each of `weapons` (`<class id>.main` or `.off`), or none.
 * One the door refuses ends it; those before it keep what they got. */
export async function wearGlow(weapons: readonly string[], glow: string | null) {
  const worn = inventory.get().inventory?.glows ?? {};
  const [first, ...others] = weapons.filter((weapon) => (worn[weapon] ?? null) !== glow);
  if (!first || forgeState.get().busy) return;
  forgeState.set({ busy: first, made: null, error: null });
  for (const weapon of [first, ...others]) if (!(await wearOn(weapon, glow))) return;
  forgeState.set({ busy: null, made: null, error: null });
}

/** One weapon of `wearGlow`: whether the door took it, else says why not. */
async function wearOn(weapon: string, glow: string | null): Promise<boolean> {
  try {
    const { ok, json } = await post("/api/glows", { weapon, glow });
    if (!ok) {
      forgeState.set({ busy: null, made: null, error: refusalText(errorCode(json)) });
      return false;
    }
    const read = inventory.get().inventory;
    if (read) {
      const glows = { ...read.glows };
      if (glow) glows[weapon] = glow;
      else delete glows[weapon];
      inventory.set({ status: "ready", inventory: { ...read, glows } });
    }
    return true;
  } catch {
    forgeState.set({ busy: null, made: null, error: refusalText("offline") });
    return false;
  }
}

/** Wears the owned title `id`, or none (`null`), through `POST
 * /api/title`; the door answers the title now worn. */
export async function equipTitle(id: string | null) {
  if (forgeState.get().busy) return;
  forgeState.set({ busy: "title", made: null, error: null });
  try {
    const { ok, json } = await post("/api/title", { id });
    const equipped = ok ? parseTitleAnswer(json) : undefined;
    if (equipped === undefined) {
      forgeState.set({ busy: null, made: null, error: refusalText(errorCode(json)) });
      return;
    }
    const read = inventory.get().inventory;
    if (read) inventory.set({ status: "ready", inventory: { ...read, equippedTitle: equipped } });
    forgeState.set({ busy: null, made: null, error: null });
  } catch {
    forgeState.set({ busy: null, made: null, error: refusalText("offline") });
  }
}
