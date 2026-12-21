import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { itemIcon } from "../../web/src/domain/item-icons";
import { defaultAppearance } from "../../web/src/domain/appearance";
import type { Inventory } from "../../web/src/domain/rewards";
import { Inventory as InventoryPanel } from "../../web/src/features/rewards/Inventory";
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
  catalogueSize: 28,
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
  inventoryTab.set("forge");
});

/** The inventory, with the tooltips' provider the page has. */
const InventoryView = () => (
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

it("forges an affordable glow, shows it and the Materials left, and refuses the rest", async () => {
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
  render(<InventoryView />);
  const forge = screen.getByRole("region", { name: "Forge" });
  const rows = within(forge).getAllByRole("listitem");
  expect(rows.map((row) => row.textContent)).toEqual([
    "Ember TemperUncommon60 MaterialsOwned",
    "Crimson OathEpic480 MaterialsForge",
    "Hollow StarLegendary1,600 MaterialsForge",
  ]);
  // Too poor for the legendary: its button is off.
  const star = within(rows[2]).getByRole("button", { name: "Forge" });
  expect(star).toHaveProperty("disabled", true);
  expect(star.getAttribute("title")).toBe("1,100 Materials short");
  await act(async () => {
    fireEvent.click(within(rows[1]).getByRole("button", { name: "Forge" }));
  });
  expect(posted).toEqual([["/api/forge", { item: CRIMSON.id }]]);
  expect(within(forge).getByRole("status").textContent).toBe(
    "Forged Crimson Oath. 20 Materials left.",
  );
  expect(inventory.get().inventory!.wallet.materials).toBe(20);
  expect(inventory.get().inventory!.items.map((item) => item.id)).toContain(CRIMSON.id);
  expect(within(forge).getAllByRole("listitem")[1].textContent).toContain("Owned");
});

it("says why the forge refused", async () => {
  door(() => [409, { error: "too_poor" }]);
  inventory.set({ status: "ready", inventory: { ...READ, wallet: { ...wallet, materials: 480 } } });
  render(<InventoryView />);
  const forge = screen.getByRole("region", { name: "Forge" });
  await act(async () => {
    fireEvent.click(within(forge).getAllByRole("button", { name: "Forge" })[0]);
  });
  expect(within(forge).getByRole("status").textContent).toBe("Not enough Materials.");
  expect(forgeState.get().busy).toBeNull();
});

it("wears an owned infusion in each hand of the class played, and the engine's spec carries it", async () => {
  const posted = door(() => [200, {}]);
  inventoryTab.set("infusions");
  render(<InventoryView />);
  const picker = screen.getByRole("region", { name: "Infusions" });
  expect(picker.textContent).toContain("Nightblade");
  const right = within(picker).getByRole("group", { name: "Right hand" });
  const left = within(picker).getByRole("group", { name: "Left hand" });
  // None and every owned infusion, as tiles; none worn yet.
  expect(
    within(right)
      .getAllByRole("button")
      .map((b) => [b.getAttribute("aria-label"), b.getAttribute("aria-pressed")]),
  ).toEqual([
    ["None", "true"],
    ["Ember Temper", "false"],
  ]);
  const before = readAppearance() as [number, string];
  expect(JSON.parse(before[1]).glows).toBeUndefined();
  await act(async () => {
    fireEvent.click(within(left).getByRole("button", { name: "Ember Temper" }));
  });
  expect(posted).toEqual([["/api/glows", { weapon: "nightblade.off", glow: EMBER.id }]]);
  expect(
    within(left).getByRole("button", { name: "Ember Temper" }).getAttribute("aria-pressed"),
  ).toBe("true");
  expect(left.textContent).toContain("Ember Temper");
  const after = readAppearance() as [number, string];
  expect(after[0]).toBeGreaterThan(before[0]);
  expect(JSON.parse(after[1]).glows).toEqual({ "nightblade.off": EMBER.id });
  expect(JSON.parse(after[1]).specs[0].glows).toEqual({ "nightblade.off": EMBER.id });
  await act(async () => {
    fireEvent.click(within(left).getByRole("button", { name: "None" }));
  });
  expect(posted[1]).toEqual(["/api/glows", { weapon: "nightblade.off", glow: null }]);
  expect(JSON.parse((readAppearance() as [number, string])[1]).glows).toBeUndefined();
  // The owned list names each one; never "weapon glow".
  expect(within(picker).getByRole("list", { name: "Owned infusions" }).textContent).toContain(
    "Ember Temper",
  );
  expect(picker.textContent).not.toMatch(/weapon glow/i);
});

it("offers one weapon for a class with one, and none for a caster", () => {
  inventoryTab.set("infusions");
  classChoice.set("gladiator");
  const { unmount } = render(<InventoryView />);
  const picker = screen.getByRole("region", { name: "Infusions" });
  expect(within(picker).getAllByRole("group")).toHaveLength(1);
  within(picker).getByRole("group", { name: "Weapon" });
  unmount();
  classChoice.set("riftcaller");
  render(<InventoryView />);
  expect(screen.getByRole("region", { name: "Infusions" }).textContent).toContain(
    "holds no weapon",
  );
});

it("shows an infusion's painted icon, or a tile in its own light until it has one", () => {
  inventoryTab.set("infusions");
  render(<InventoryView />);
  const hand = screen.getByRole("group", { name: "Right hand" });
  // The painted infusion icons (ADR 0150) may or may not have landed yet.
  if (itemIcon(EMBER)) {
    expect(hand.querySelector("img.item-icon")).not.toBeNull();
    return;
  }
  const tile = hand.querySelector(".infusion-tile") as HTMLElement;
  expect(tile.style.getPropertyValue("--tile-core")).toBe("var(--pal-gold-5)");
  expect(tile.style.getPropertyValue("--tile-glow")).toBe("var(--pal-ember-4)");
});
