import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { itemIcon } from "../../web/src/domain/item-icons";
import { defaultAppearance } from "../../web/src/domain/appearance";
import type { Inventory } from "../../web/src/domain/rewards";
import { Inventory as InventoryPanel } from "../../web/src/features/rewards/Inventory";
import { ForgeWindow } from "../../web/src/features/rewards/ForgeWindow";
import { appearance, characterKits, readAppearance } from "../../web/src/state/appearance";
import { classChoice } from "../../web/src/state/class-choice";
import { clearInventory, forgeState, inventory } from "../../web/src/state/inventory";
import { inventoryTab } from "../../web/src/state/windows";
import { TooltipProvider } from "../../web/src/ui/Tooltip";
import { humanKit } from "../domain/kit-fixture";

const glow = (id: string, name: string, rarity: "uncommon" | "epic" | "legendary") => ({
  id,
  name,
  kind: "weapon_glow" as const,
  rarity,
  spell: null,
});
const EMBER = glow("glow-ember-temper", "Ember Temper", "uncommon");
const CRIMSON = glow("glow-crimson-oath", "Crimson Oath", "epic");
const STAR = glow("glow-hollow-star", "Hollow Star", "legendary");
const wallet = { marks: 0, glory: 0, materials: 500, gloryThisWeek: 0, gloryCap: 1000 };
const READ: Inventory = {
  level: { level: 2, into: 10, needed: 1100 },
  experience: 1010,
  wallet,
  items: [{ ...EMBER, acquired: 1 }],
  odds: {
    dropPercent: 25,
    dropWinPercent: 35,
    guaranteedAfter: 5,
    rarityPercent: { common: 60, uncommon: 25, rare: 11, epic: 3.5, legendary: 0.5 },
    epicRisePercent: 0.5,
    epicAtMost: 198,
    epicNowPercent: 3.5,
  },
  glows: {},
  forge: [
    { ...EMBER, materials: 60 },
    { ...CRIMSON, materials: 480 },
    { ...STAR, materials: 1600 },
  ],
};

beforeEach(() => {
  characterKits.set([humanKit(), humanKit("male")]);
  appearance.set({ ...defaultAppearance });
  classChoice.set("nightblade");
  inventory.set({ status: "ready", inventory: READ });
  inventoryTab.set("infusions");
});

/** The Inventory window's content, on its Infusions tab. */
const InfusionsView = () => (
  <TooltipProvider>
    <InventoryPanel />
  </TooltipProvider>
);
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearInventory();
});

/** A door that answers each POST with `answer(path, body)`; GETs keep the
 * inventory set above. */
function door(answer: (path: string, body: unknown) => [number, unknown]) {
  const posted: [string, unknown][] = [];
  vi.spyOn(globalThis, "fetch").mockImplementation(async (url, init) => {
    const path = new URL(String(url)).pathname;
    if (init?.method !== "POST") return new Response(null, { status: 404 });
    const body = JSON.parse(String(init.body));
    posted.push([path, body]);
    const [status, json] = answer(path, body);
    return new Response(JSON.stringify(json), {
      status,
      headers: { "content-type": "application/json" },
    });
  });
  return posted;
}

const forgeWindow = async () => {
  // Its own read of the inventory settles before the test goes on.
  await act(async () => {
    render(<ForgeWindow />, { wrapper: TooltipProvider });
  });
  return within(screen.getByRole("dialog", { name: "Forge" }));
};

it("forges the chosen infusion, shows the Materials left, and refuses the rest", async () => {
  const posted = door((_, body) =>
    (body as { item: string }).item === CRIMSON.id
      ? [
          200,
          {
            item: CRIMSON,
            wallet: { ...wallet, materials: 20, glory_this_week: 0, glory_cap: 1000 },
          },
        ]
      : [409, { error: "too_poor" }],
  );
  const forge = await forgeWindow();
  const make = () => forge.getByRole("button", { name: "Forge" });
  // What it owns first, each row saying its price or that it is owned once.
  expect(forge.getAllByRole("listitem").map((row) => row.textContent)).toEqual([
    "Ember TemperUncommonOwned",
    "Crimson OathEpic480",
    "Hollow StarLegendary1,600",
  ]);
  expect(make()).toHaveProperty("disabled", true);
  fireEvent.click(forge.getByRole("button", { name: "Hollow Star, 1,600 Materials" }));
  expect(make()).toHaveProperty("disabled", true);
  expect(forge.getByRole("status").textContent).toBe("1,100 more Materials needed");
  fireEvent.click(forge.getByRole("button", { name: "Ember Temper, owned" }));
  expect(make()).toHaveProperty("disabled", true);
  fireEvent.click(forge.getByRole("button", { name: "Crimson Oath, 480 Materials" }));
  await act(async () => {
    fireEvent.click(make());
  });
  expect(posted).toEqual([["/api/forge", { item: CRIMSON.id }]]);
  expect(forge.getByRole("status").textContent).toBe("Forged Crimson Oath");
  expect(inventory.get().inventory!.wallet.materials).toBe(20);
  expect(inventory.get().inventory!.items.map((item) => item.id)).toContain(CRIMSON.id);
  expect(forge.getByRole("button", { name: "Crimson Oath, owned" })).toBeTruthy();
  expect(make()).toHaveProperty("disabled", true);
});

it("says why the forge refused", async () => {
  door(() => [409, { error: "too_poor" }]);
  const forge = await forgeWindow();
  fireEvent.click(forge.getByRole("button", { name: "Crimson Oath, 480 Materials" }));
  await act(async () => {
    fireEvent.click(forge.getByRole("button", { name: "Forge" }));
  });
  expect(forge.getByRole("status").textContent).toBe("Not enough Materials.");
  expect(forgeState.get().busy).toBeNull();
});

it("finds an infusion by name", async () => {
  door(() => [404, {}]);
  const forge = await forgeWindow();
  fireEvent.change(forge.getByRole("searchbox"), { target: { value: "hollow" } });
  expect(forge.getAllByRole("listitem")).toHaveLength(1);
});

it("lists every infusion once, owned first and then by rarity, and wears one on the weapon chosen", async () => {
  const posted = door(() => [200, {}]);
  inventoryTab.set("infusions");
  render(<InfusionsView />);
  const picker = screen.getByRole("region", { name: "Infusions" });
  const hands = within(within(picker).getByRole("group", { name: "Weapons to infuse" }));
  expect(hands.getAllByRole("button").map((b) => b.textContent)).toEqual([
    "Both hands",
    "Right hand",
    "Left hand",
  ]);
  const choose = (name: string) => fireEvent.click(hands.getByRole("button", { name }));
  const list = within(picker).getByRole("list", { name: "All infusions" });
  const rows = within(list).getAllByRole("button");
  expect(rows.slice(0, 2).map((b) => b.getAttribute("aria-label"))).toEqual([
    "None",
    "Ember Temper",
  ]);
  expect(rows[0].getAttribute("aria-pressed")).toBe("true");
  // Then all it does not have, the rarest first, none of which can be worn.
  const missing = rows.slice(2);
  expect(missing.every((b) => (b as HTMLButtonElement).disabled)).toBe(true);
  expect(missing.map((b) => b.getAttribute("aria-label"))).toContain("Hollow Star, not owned");
  const rarities = ["Legendary", "Epic", "Rare", "Uncommon", "Common"];
  const order = missing.map((b) =>
    rarities.indexOf(b.querySelector(".choice-words .choice-detail")!.textContent!),
  );
  expect(order).toEqual([...order].sort((a, b) => a - b));
  const before = readAppearance() as [number, string];
  expect(JSON.parse(before[1]).glows).toBeUndefined();
  choose("Left hand");
  const ember = within(picker).getByRole("button", { name: "Ember Temper" });
  await act(async () => {
    fireEvent.click(ember);
  });
  expect(posted).toEqual([["/api/glows", { weapon: "nightblade.off", glow: EMBER.id }]]);
  expect(ember.getAttribute("aria-pressed")).toBe("true");
  expect(ember.textContent).toContain("Left hand");
  const after = readAppearance() as [number, string];
  expect(after[0]).toBeGreaterThan(before[0]);
  expect(JSON.parse(after[1]).glows).toEqual({ "nightblade.off": EMBER.id });
  expect(JSON.parse(after[1]).specs[0].glows).toEqual({ "nightblade.off": EMBER.id });
  // The other hand still wears none.
  choose("Right hand");
  expect(ember.getAttribute("aria-pressed")).toBe("false");
  choose("Left hand");
  await act(async () => {
    fireEvent.click(within(picker).getByRole("button", { name: "None" }));
  });
  expect(posted[1]).toEqual(["/api/glows", { weapon: "nightblade.off", glow: null }]);
  expect(JSON.parse((readAppearance() as [number, string])[1]).glows).toBeUndefined();
  expect(picker.textContent).not.toMatch(/weapon glow/i);
});

it("says so when infusions are changed too quickly", async () => {
  // The limit by address answers without a body.
  door(() => [429, null]);
  inventoryTab.set("infusions");
  render(<InfusionsView />);
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name: "Ember Temper" }));
  });
  expect(document.body.textContent).toContain("Too many requests. Try again in a moment.");
});

it("offers one weapon for a class with one, and none for a caster", () => {
  inventoryTab.set("infusions");
  classChoice.set("gladiator");
  const { unmount } = render(<InfusionsView />);
  const picker = screen.getByRole("region", { name: "Infusions" });
  // Nothing to choose between.
  expect(within(picker).queryByRole("group")).toBeNull();
  expect(within(picker).getByRole("button", { name: "None" })).toHaveProperty("disabled", false);
  unmount();
  classChoice.set("riftcaller");
  render(<InfusionsView />);
  const caster = screen.getByRole("region", { name: "Infusions" });
  expect(caster.textContent).toContain("has no weapon");
  expect(within(caster).getByRole("button", { name: "Ember Temper" })).toHaveProperty(
    "disabled",
    true,
  );
});

it("shows an infusion's painted icon, or a tile in its own light until it has one", () => {
  inventoryTab.set("infusions");
  render(<InfusionsView />);
  const hand = screen.getByRole("button", { name: "Ember Temper" });
  // The painted infusion icons (ADR 0150) may or may not have landed yet.
  if (itemIcon(EMBER)) {
    expect(hand.querySelector("img.item-icon")).not.toBeNull();
    return;
  }
  const tile = hand.querySelector(".infusion-tile") as HTMLElement;
  expect(tile.style.getPropertyValue("--tile-core")).toBe("var(--pal-gold-5)");
  expect(tile.style.getPropertyValue("--tile-glow")).toBe("var(--pal-ember-4)");
});
