import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { parseMe } from "../../web/src/domain/account";
import { validateConfig } from "../../web/src/domain/preferences/schema";
import type { Inventory, Item } from "../../web/src/domain/rewards";
import { Inventory as InventoryPanel } from "../../web/src/features/rewards/Inventory";
import { InventoryWindow } from "../../web/src/features/rewards/InventoryWindow";
import { LOADING_ACCOUNT, type Account } from "../../web/src/runtime/account";
import { accountService } from "../../web/src/state/account";
import { setBagStorage } from "../../web/src/state/bags";
import { classChoice } from "../../web/src/state/class-choice";
import { clearInventory, infusionHands, inventory } from "../../web/src/state/inventory";
import { createStore } from "../../web/src/state/store";
import { inventoryTab } from "../../web/src/state/windows";
import { TooltipProvider } from "../../web/src/ui/Tooltip";
import { hitTarget } from "./drag-fixture";

const ACCOUNT = "00112233445566ff";
const item = (
  id: string,
  name: string,
  kind: Item["kind"],
  rarity: Item["rarity"],
  acquired: number,
  extra: Partial<Item> = {},
) => ({ id, name, kind, rarity, spell: null, acquired, ...extra });
const MOSS = item("dye-moss", "Moss Dye", "dye", "common", 10);
const GRIFFIN = item("banner-griffin", "Griffin Banner", "banner", "epic", 20);
const GILDED = item("dye-gilded", "Gilded Dye", "dye", "rare", 30);
const BOLD = item("title-the-bold", "the Bold", "title", "uncommon", 5, { position: "suffix" });
const VETERAN = item("title-arena-veteran", "Arena Veteran", "title", "rare", 6, {
  position: "prefix",
});
const EMBER = item("glow-ember-temper", "Ember Temper", "weapon_glow", "uncommon", 7);

const READ: Inventory = {
  level: { level: 4, into: 250, needed: 1300 },
  experience: 3550,
  wallet: { marks: 1240, glory: 90, materials: 45, gloryThisWeek: 60, gloryCap: 1000 },
  items: [MOSS, GRIFFIN, BOLD, VETERAN, EMBER],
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
  forge: [],
  equippedTitle: null,
};

/** A browser's localStorage, as a map the test reads. */
let stored: Map<string, string>;

function logIn(me: Record<string, unknown> = {}) {
  const parsed = parseMe({
    account: ACCOUNT,
    admin: false,
    login: true,
    handle: "Rook#0042",
    ...me,
  });
  accountService.set({
    state: createStore({ ...LOADING_ACCOUNT, status: "ready", me: parsed }),
  } as unknown as Account);
}

const view = () =>
  render(
    <TooltipProvider>
      <InventoryPanel />
    </TooltipProvider>,
  );
const slots = () => within(screen.getByRole("group", { name: "Bag slots" })).getAllByRole("button");
const slotNames = () => slots().map((slot) => slot.getAttribute("aria-label"));

/** A pointer drag from slot `from` to slot `to`, through production code;
 * jsdom has no hit testing, so the drop target is named. */
function drag(from: number, to: number) {
  fireEvent.pointerDown(slots()[from], { pointerId: 1, button: 0, clientX: 10, clientY: 10 });
  hitTarget(slots()[to]);
  fireEvent.pointerMove(document, { pointerId: 1, clientX: 60, clientY: 10 });
  fireEvent.pointerUp(document, { pointerId: 1, clientX: 60, clientY: 10 });
}

beforeEach(() => {
  stored = new Map();
  setBagStorage({
    getItem: (key) => stored.get(key) ?? null,
    setItem: (key, value) => void stored.set(key, value),
  });
  inventory.set({ status: "ready", inventory: READ });
  inventoryTab.set("bags");
  logIn();
  // Reads of the door keep the inventory set here.
  vi.spyOn(globalThis, "fetch").mockImplementation(async () => new Response(null, { status: 404 }));
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearInventory();
  accountService.set(null);
  setBagStorage(null);
});

it("shows the tabs, and the currencies under every one", () => {
  view();
  expect(screen.getAllByRole("tab")).toHaveLength(3);
  for (const tab of ["Bags", "Infusions", "Titles"]) {
    fireEvent.mouseDown(screen.getByRole("tab", { name: new RegExp(`^${tab}`) }));
    act(() => inventoryTab.set(tab.toLowerCase() as never));
    expect(screen.getByRole("tabpanel").querySelector("section, p")).toBeTruthy();
    expect(screen.getByLabelText("Currencies").textContent).toContain("Marks1,240");
    expect(screen.getByLabelText("Currencies").textContent).toContain("Materials45");
  }
  // Nothing a player reads says "weapon glow" any more.
  act(() => inventoryTab.set("infusions"));
  expect(document.body.textContent).not.toMatch(/weapon glow/i);
});

it("holds only physical items in the bags, oldest first, with their names and rarities", () => {
  view();
  const grid = screen.getByRole("group", { name: "Bag slots" });
  expect(slots()).toHaveLength(120);
  expect(slotNames().slice(0, 3)).toEqual([
    "Slot 1: Moss Dye, common dye",
    "Slot 2: Griffin Banner, epic banner",
    "Slot 3: empty",
  ]);
  // Titles and infusions are unlocks on their own tabs.
  expect(grid.textContent).not.toContain("the Bold");
  expect(within(grid).queryByRole("button", { name: /Ember Temper/ })).toBeNull();
  expect(slots()[1].className).toContain("rarity-epic");
  // Painted icons for the shipped dyes and banners.
  expect(slots()[0].querySelector("img.item-icon")).toBeTruthy();
  // Only the slot in focus is a tab stop.
  expect(slots().filter((slot) => slot.tabIndex === 0)).toHaveLength(1);
  // The arrangement is kept for the account.
  expect(JSON.parse(stored.get(`arena-bags:${ACCOUNT}`)!).slots.slice(0, 3)).toEqual([
    "dye-moss",
    "banner-griffin",
    null,
  ]);
});

it("moves an item to an empty slot and swaps it with an occupied one, by dragging", () => {
  view();
  drag(0, 5);
  expect(slotNames()[0]).toBe("Slot 1: empty");
  expect(slotNames()[5]).toBe("Slot 6: Moss Dye, common dye");
  expect(screen.getByRole("status").textContent).toBe("Moved Moss Dye to slot 6.");
  drag(1, 5);
  expect(slotNames()[1]).toBe("Slot 2: Moss Dye, common dye");
  expect(slotNames()[5]).toBe("Slot 6: Griffin Banner, epic banner");
  expect(screen.getByRole("status").textContent).toBe("Swapped Griffin Banner with Moss Dye.");
  // A press that never travels moves nothing; nor does an empty slot.
  fireEvent.pointerDown(slots()[1], { pointerId: 1, button: 0, clientX: 10, clientY: 10 });
  hitTarget(slots()[9]);
  fireEvent.pointerUp(document, { pointerId: 1, clientX: 11, clientY: 10 });
  drag(3, 9);
  expect(slotNames()[1]).toBe("Slot 2: Moss Dye, common dye");
  expect(slotNames()[9]).toBe("Slot 10: empty");
  expect(JSON.parse(stored.get(`arena-bags:${ACCOUNT}`)!).slots.slice(0, 6)).toEqual([
    null,
    "dye-moss",
    null,
    null,
    null,
    "banner-griffin",
  ]);
});

it("keeps the arrangement per account, fills a new item into the first gap, and clears a removed one", () => {
  stored.set(
    `arena-bags:${ACCOUNT}`,
    JSON.stringify({ version: 1, slots: [null, "banner-griffin", null, "dye-moss", "dye-gone"] }),
  );
  // Another account's arrangement is its own.
  stored.set("arena-bags:ffffffffffffffff", JSON.stringify({ version: 1, slots: ["dye-moss"] }));
  view();
  expect(slotNames().slice(0, 5)).toEqual([
    "Slot 1: empty",
    "Slot 2: Griffin Banner, epic banner",
    "Slot 3: empty",
    "Slot 4: Moss Dye, common dye",
    "Slot 5: empty",
  ]);
  // A new drop takes the first empty slot.
  act(() =>
    inventory.set({ status: "ready", inventory: { ...READ, items: [...READ.items, GILDED] } }),
  );
  expect(slotNames()[0]).toBe("Slot 1: Gilded Dye, rare dye");
  // An item the door stops listing leaves its slot.
  act(() =>
    inventory.set({
      status: "ready",
      inventory: { ...READ, items: READ.items.filter((i) => i.id !== GRIFFIN.id).concat(GILDED) },
    }),
  );
  expect(slotNames()[1]).toBe("Slot 2: empty");
  expect(JSON.parse(stored.get(`arena-bags:${ACCOUNT}`)!).slots.slice(0, 5)).toEqual([
    "dye-gilded",
    null,
    null,
    "dye-moss",
    null,
  ]);
  expect(stored.get("arena-bags:ffffffffffffffff")).toBe(
    JSON.stringify({ version: 1, slots: ["dye-moss"] }),
  );
});

it("moves and swaps from the keyboard: Enter picks up, the arrows choose, Enter puts down, Escape puts back", () => {
  view();
  const first = slots()[0];
  first.focus();
  fireEvent.keyDown(first, { key: "Enter" });
  expect(first.getAttribute("aria-pressed")).toBe("true");
  expect(screen.getByRole("status").textContent).toContain("Picked up Moss Dye");
  fireEvent.keyDown(first, { key: "ArrowDown" });
  expect(document.activeElement).toBe(slots()[8]);
  fireEvent.keyDown(slots()[8], { key: "ArrowRight" });
  expect(document.activeElement).toBe(slots()[9]);
  fireEvent.keyDown(slots()[9], { key: "Enter" });
  expect(slotNames()[9]).toBe("Slot 10: Moss Dye, common dye");
  expect(slotNames()[0]).toBe("Slot 1: empty");
  // Escape puts a picked-up item back where it was.
  fireEvent.keyDown(slots()[9], { key: " " });
  fireEvent.keyDown(slots()[9], { key: "ArrowUp" });
  fireEvent.keyDown(slots()[1], { key: "Escape" });
  expect(screen.getByRole("status").textContent).toBe("Put back.");
  expect(slotNames()[9]).toBe("Slot 10: Moss Dye, common dye");
  // Onto an item: a swap.
  fireEvent.keyDown(slots()[1], { key: "Enter" });
  fireEvent.keyDown(slots()[1], { key: "End" });
  fireEvent.keyDown(slots()[119], { key: "Home" });
  fireEvent.keyDown(slots()[0], { key: "ArrowDown" });
  fireEvent.keyDown(slots()[8], { key: "ArrowRight" });
  fireEvent.keyDown(slots()[9], { key: "Enter" });
  expect(slotNames()[1]).toBe("Slot 2: Moss Dye, common dye");
  expect(slotNames()[9]).toBe("Slot 10: Griffin Banner, epic banner");
});

it("keeps the places saved when there were 32 slots, and reaches the new ones", () => {
  const old: (string | null)[] = Array(32).fill(null);
  old[31] = MOSS.id;
  stored.set(`arena-bags:${ACCOUNT}`, JSON.stringify({ version: 1, slots: old }));
  view();
  expect(slotNames()[31]).toBe("Slot 32: Moss Dye, common dye");
  drag(31, 119);
  expect(slotNames()[119]).toBe("Slot 120: Moss Dye, common dye");
  expect(JSON.parse(stored.get(`arena-bags:${ACCOUNT}`)!).slots[119]).toBe(MOSS.id);
});

it("keeps the published drop rates behind one quiet button in the bags", () => {
  view();
  const toggle = screen.getByRole("button", { name: "Drop rates" });
  expect(toggle.getAttribute("aria-expanded")).toBe("false");
  expect(screen.queryByRole("region", { name: "Rarity of a drop" })).toBeNull();
  fireEvent.click(toggle);
  expect(screen.getByRole("region", { name: "Rarity of a drop" }).textContent).toContain(
    "Legendary0.5%",
  );
  fireEvent.click(toggle);
  expect(screen.queryByRole("region", { name: "Rarity of a drop" })).toBeNull();
});

it("scrolls a search's first match into view", () => {
  const scrolled: Element[] = [];
  Element.prototype.scrollIntoView = function () {
    scrolled.push(this);
  };
  view();
  drag(1, 100);
  fireEvent.change(screen.getByRole("searchbox", { name: "Search bags" }), {
    target: { value: "griffin" },
  });
  expect(scrolled).toEqual([slots()[100]]);
});

it("shows a stack's count when the door sends one", () => {
  inventory.set({
    status: "ready",
    inventory: { ...READ, items: [{ ...MOSS, count: 3 }] },
  });
  view();
  expect(slots()[0].querySelector(".bag-stack")?.textContent).toBe("3");
});

it("wears a title or none, each row showing it before or after the player's name", async () => {
  inventoryTab.set("titles");
  const posted: unknown[] = [];
  vi.mocked(globalThis.fetch).mockImplementation(async (url, init) => {
    if (new URL(String(url)).pathname === "/api/title" && init?.method === "POST") {
      const body = JSON.parse(String(init.body));
      posted.push(body);
      return Response.json({ equipped: body.id });
    }
    return new Response(null, { status: 404 });
  });
  view();
  const titles = screen.getByRole("region", { name: "Titles" });
  // The name as it reads says where a title stands.
  expect(titles.textContent).not.toMatch(/(before|after) the name/i);
  const choices = within(titles).getAllByRole("button");
  expect(choices.map((c) => c.querySelector(".title-choice-name")?.textContent)).toEqual([
    "None",
    "Arena Veteran Rook",
    "Rook the Bold",
    "Stormcaller Rook",
    "Rook the Unbroken",
    "Rook the Steady",
  ]);
  // Those not owned come last and cannot be chosen.
  expect(choices.map((c) => (c as HTMLButtonElement).disabled)).toEqual([
    false,
    false,
    false,
    true,
    true,
    true,
  ]);
  expect(choices[0].getAttribute("aria-pressed")).toBe("true");
  await act(async () => {
    fireEvent.click(within(titles).getByRole("button", { name: "the Bold: Rook the Bold" }));
  });
  expect(posted).toEqual([{ id: "title-the-bold" }]);
  expect(inventory.get().inventory?.equippedTitle).toBe("title-the-bold");
  await act(async () => {
    fireEvent.click(within(titles).getByRole("button", { name: /^Arena Veteran/ }));
  });
  await act(async () => {
    fireEvent.click(within(titles).getByRole("button", { name: /^None/ }));
  });
  expect(posted.at(-1)).toEqual({ id: null });
  expect(within(titles).getByRole("button", { name: /^None/ }).getAttribute("aria-pressed")).toBe(
    "true",
  );
});

it("shows titles with the display name, and says why the door refused", async () => {
  inventoryTab.set("titles");
  logIn({ display_name: "Rooky" });
  inventory.set({ status: "ready", inventory: { ...READ, equippedTitle: VETERAN.id } });
  vi.mocked(globalThis.fetch).mockImplementation(async () =>
    Response.json({ error: "not_owned" }, { status: 400 }),
  );
  view();
  const titles = screen.getByRole("region", { name: "Titles" });
  expect(
    within(titles).getByRole("button", { name: "Arena Veteran: Arena Veteran Rooky" }),
  ).toBeTruthy();
  await act(async () => {
    fireEvent.click(within(titles).getByRole("button", { name: /^the Bold/ }));
  });
  expect(within(titles).getByRole("status").textContent).toBe("You do not own that.");
  expect(inventory.get().inventory?.equippedTitle).toBe(VETERAN.id);
  // A guest is told to log in.
  vi.mocked(globalThis.fetch).mockImplementation(async () =>
    Response.json({ error: "not_logged_in" }, { status: 401 }),
  );
  await act(async () => {
    fireEvent.click(within(titles).getByRole("button", { name: /^None/ }));
  });
  expect(within(titles).getByRole("status").textContent).toBe(
    "Log in to use the forge, infusions and titles.",
  );
});

it("works against a door that has no titles yet", () => {
  inventoryTab.set("titles");
  const { equippedTitle: _, ...older } = READ;
  inventory.set({
    status: "ready",
    inventory: {
      ...older,
      items: [
        { ...BOLD, position: undefined },
        { ...VETERAN, position: undefined },
      ],
    },
  });
  view();
  const titles = screen.getByRole("region", { name: "Titles" });
  // Positions read off the names; none worn.
  expect(within(titles).getByRole("button", { name: /^the Bold/ }).textContent).toContain(
    "Rook the Bold",
  );
  expect(within(titles).getByRole("button", { name: /^Arena Veteran/ }).textContent).toContain(
    "Arena Veteran Rook",
  );
  expect(within(titles).getByRole("button", { name: /^None/ }).getAttribute("aria-pressed")).toBe(
    "true",
  );
});

it("tells a guest to log in instead of showing tabs", () => {
  accountService.set({
    state: createStore({
      ...LOADING_ACCOUNT,
      status: "ready",
      me: parseMe({ account: null, admin: false, login: true, handle: null }),
    }),
  } as unknown as Account);
  render(
    <TooltipProvider>
      <InventoryWindow />
    </TooltipProvider>,
  );
  expect(screen.queryByRole("tab")).toBeNull();
  expect(screen.getByText(/Log in from the launcher/)).toBeTruthy();
});

it("binds Character to U by default without taking a key a profile already uses", () => {
  expect(validateConfig({}).bindings.character[0]?.code).toBe("KeyU");
  const u = { code: "KeyU", ctrl: false, alt: false, shift: false, meta: false };
  const kept = validateConfig({ bindings: { jump: [u, null] } });
  expect(kept.bindings.jump[0]?.code).toBe("KeyU");
  expect(kept.bindings.character).toEqual([null, null]);
});

it("searches a tab: the bags dim what does not match, the lists leave it out", () => {
  view();
  const search = (tab: string, value: string) =>
    fireEvent.change(screen.getByRole("searchbox", { name: `Search ${tab}` }), {
      target: { value },
    });
  const names = slotNames();
  search("bags", "epic banner");
  expect(slotNames()).toEqual(names);
  expect(slots()[0].className).toContain("unmatched");
  expect(slots()[1].className).not.toContain("unmatched");
  expect(slots()[2].className).not.toContain("unmatched");
  search("bags", "zzz");
  expect(screen.getByText("Nothing in your bags matches “zzz”.")).toBeTruthy();
  // Another tab opens with everything shown.
  act(() => inventoryTab.set("infusions"));
  const infusions = () => screen.getByRole("tabpanel").textContent;
  expect(infusions()).toContain("Ember Temper");
  search("infusions", "zzz");
  expect(infusions()).not.toContain("Ember Temper");
  expect(infusions()).toContain("No infusion matches “zzz”.");
  search("infusions", "ember");
  expect(infusions()).toContain("Ember Temper");
});

it("keeps the rows as they are while the door answers, and sends one choice at a time", async () => {
  let answer = (_: Response) => {};
  const fetched = vi
    .spyOn(globalThis, "fetch")
    .mockImplementation(() => new Promise<Response>((resolve) => (answer = resolve)));
  inventoryTab.set("titles");
  view();
  const rows = () =>
    within(screen.getByRole("list", { name: "All titles" })).getAllByRole<HTMLButtonElement>(
      "button",
    );
  const enabled = () => rows().map((row) => !row.disabled);
  const before = enabled();
  fetched.mockClear();
  const other = rows().find((row) => !row.disabled && row.ariaPressed !== "true")!;
  fireEvent.click(other);
  expect(enabled()).toEqual(before);
  fireEvent.click(other);
  expect(fetched).toHaveBeenCalledTimes(1);
  await act(async () => answer(new Response(null, { status: 500 })));
  expect(enabled()).toEqual(before);
});

it("infuses both hands at once or one, and says which hand wears what", async () => {
  const sent: unknown[] = [];
  let refuse = false;
  vi.mocked(globalThis.fetch).mockImplementation(async (_, init) => {
    if (init?.method !== "POST") return new Response("{}");
    sent.push(JSON.parse(String(init.body)));
    return refuse
      ? new Response(JSON.stringify({ error: "rate_limited" }), { status: 429 })
      : new Response("{}");
  });
  logIn();
  const id = "nightblade";
  const before = classChoice.get();
  classChoice.set(id);
  infusionHands.set("both");
  inventoryTab.set("infusions");
  render(
    <TooltipProvider>
      <InventoryPanel />
    </TooltipProvider>,
  );
  const hands = within(screen.getByRole("group", { name: "Weapons to infuse" }));
  const row = (name: string) => screen.getByRole("button", { name });
  const press = (button: HTMLElement) => act(async () => void fireEvent.click(button));
  expect(hands.getByRole("button", { name: "Both hands" }).getAttribute("aria-pressed")).toBe(
    "true",
  );
  // The picker stands outside what scrolls.
  expect(document.querySelector(".infusion-list .infusion-hands")).toBeNull();
  await press(row("Ember Temper"));
  expect(sent).toEqual([
    { weapon: `${id}.main`, glow: EMBER.id },
    { weapon: `${id}.off`, glow: EMBER.id },
  ]);
  expect(row("Ember Temper").textContent).toContain("Both hands");
  expect(row("Ember Temper").getAttribute("aria-pressed")).toBe("true");
  // One hand alone; what the other wears stays.
  await press(hands.getByRole("button", { name: "Left hand" }));
  await press(row("None"));
  expect(sent.slice(2)).toEqual([{ weapon: `${id}.off`, glow: null }]);
  expect(row("Ember Temper").textContent).toContain("Right hand");
  // Both again: only the bare hand is asked for, and a refusal is told.
  await press(hands.getByRole("button", { name: "Both hands" }));
  expect(row("Ember Temper").getAttribute("aria-pressed")).toBe("false");
  refuse = true;
  await press(row("Ember Temper"));
  expect(sent.slice(3)).toEqual([{ weapon: `${id}.off`, glow: EMBER.id }]);
  expect(screen.getByText("Too many requests. Try again in a moment.")).toBeTruthy();
  expect(row("Ember Temper").textContent).toContain("Right hand");
  classChoice.set(before);
});
