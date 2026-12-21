import { expect, it } from "vitest";
import visualsToml from "../../assets/data/visuals.toml?raw";
import { parseMe, shownName } from "../../web/src/domain/account";
import {
  arrange,
  BAG_SLOTS,
  bagStorageKey,
  moveItem,
  parseBagSlots,
  physicalItems,
  storeBagSlots,
} from "../../web/src/domain/bags";
import { INFUSION_TINTS, itemIcon } from "../../web/src/domain/item-icons";
import {
  dropText,
  isPhysical,
  kindName,
  ownedTitles,
  parseInventory,
  parseItem,
  parseTitleAnswer,
  rewardChatLines,
  titledName,
  titlePosition,
  type Item,
} from "../../web/src/domain/rewards";

const item = (id: string, kind: Item["kind"], acquired = 1, name = id) => ({
  id,
  name,
  kind,
  rarity: "common" as const,
  spell: kind === "spell_look" ? "Rift Bolt" : null,
  acquired,
});

const INVENTORY = {
  level: { level: 2, into: 10, needed: 1100 },
  experience: 1010,
  wallet: { marks: 1, glory: 2, materials: 3, glory_this_week: 0, glory_cap: 1000 },
  items: [] as unknown[],
  catalogue_size: 28,
  odds: {
    drop_percent: 25,
    drop_win_percent: 35,
    guaranteed_after: 5,
    rarity_percent: { common: 60, uncommon: 25, rare: 11, epic: 3.5, legendary: 0.5 },
    epic_rise_percent: 0.5,
    epic_at_most: 198,
    epic_now_percent: 4,
  },
};

it("calls weapon glows Infusions wherever a player reads them", () => {
  expect(kindName("weapon_glow")).toBe("Infusion");
  const drop = {
    ...item("glow-hollow-star", "weapon_glow"),
    name: "Hollow Star",
    duplicate: false,
  };
  expect(dropText({ ...drop, rarity: "legendary" })).toBe("Legendary infusion: Hollow Star");
  const lines = rewardChatLines({
    type: "rewarded",
    matchId: "00000000000000ab",
    experience: 1,
    before: { level: 1, into: 0, needed: 1000 },
    after: { level: 1, into: 1, needed: 1000 },
    marks: 1,
    glory: 0,
    materials: 0,
    firstWin: false,
    streak: 0,
    gloryCapped: false,
    wallet: { marks: 1, glory: 0, materials: 0, gloryThisWeek: 0, gloryCap: 1000 },
    drop: { ...drop, rarity: "epic" },
  });
  expect(lines.at(-1)).toBe("You received Hollow Star (epic infusion).");
});

it("puts dyes and banners in the bags, and unlocks on tabs of their own", () => {
  expect(isPhysical("dye")).toBe(true);
  expect(isPhysical("banner")).toBe(true);
  expect(isPhysical("title")).toBe(false);
  expect(isPhysical("spell_look")).toBe(false);
  expect(isPhysical("weapon_glow")).toBe(false);
  const items = [
    item("dye-rust", "dye", 30),
    item("title-the-bold", "title", 1),
    item("banner-griffin", "banner", 10),
    item("dye-moss", "dye", 10),
    item("glow-rime-whisper", "weapon_glow", 2),
  ];
  // Oldest first; the same second by id.
  expect(physicalItems(items).map((i) => i.id)).toEqual(["banner-griffin", "dye-moss", "dye-rust"]);
});

it("fills new items into the first empty slot and keeps the player's arrangement", () => {
  const a = { id: "dye-a" };
  const b = { id: "dye-b" };
  const c = { id: "dye-c" };
  const fresh = arrange(null, [a, b]);
  expect(fresh).toHaveLength(BAG_SLOTS);
  expect(fresh.slice(0, 3)).toEqual(["dye-a", "dye-b", null]);
  // Moved to slot 6 and swapped back keep their places; a new item fills
  // the first gap.
  const moved = moveItem(fresh, 0, 5);
  expect(moved.slice(0, 6)).toEqual([null, "dye-b", null, null, null, "dye-a"]);
  expect(arrange(moved, [a, b, c]).slice(0, 6)).toEqual([
    "dye-c",
    "dye-b",
    null,
    null,
    null,
    "dye-a",
  ]);
  // Dropping onto an occupied slot swaps the two.
  expect(moveItem(moved, 5, 1).slice(0, 6)).toEqual([null, "dye-a", null, null, null, "dye-b"]);
  // An empty slot or the same slot moves nothing.
  expect(moveItem(moved, 0, 3)).toBe(moved);
  expect(moveItem(moved, 5, 5)).toBe(moved);
  expect(moveItem(moved, 5, 99)).toBe(moved);
});

it("clears an item the door no longer lists, and repeats or junk in storage", () => {
  const saved = ["dye-a", "dye-gone", "dye-a", "BAD ID", "dye-b"];
  expect(arrange(saved, [{ id: "dye-a" }, { id: "dye-b" }]).slice(0, 5)).toEqual([
    "dye-a",
    null,
    null,
    null,
    "dye-b",
  ]);
});

it("grows the bags by a row when full, and drops empty extra rows", () => {
  const many = Array.from({ length: BAG_SLOTS + 1 }, (_, i) => ({ id: `dye-${i}` }));
  const full = arrange(null, many);
  expect(full).toHaveLength(BAG_SLOTS + 8);
  expect(full[BAG_SLOTS]).toBe(`dye-${BAG_SLOTS}`);
  expect(arrange(full, many.slice(0, 3))).toHaveLength(BAG_SLOTS);
});

it("stores and reads an arrangement per account, refusing what it does not understand", () => {
  const slots = ["dye-a", null, "banner-b"];
  expect(parseBagSlots(storeBagSlots(slots))).toEqual(slots);
  expect(bagStorageKey("00112233445566ff")).toBe("arena-bags:00112233445566ff");
  for (const bad of [null, "", "{", "null", "[]", '{"version":2,"slots":[]}', '{"version":1}'])
    expect(parseBagSlots(bad), String(bad)).toBeNull();
  expect(parseBagSlots('{"version":1,"slots":[1,"dye-a",{}]}')).toEqual([null, "dye-a", null]);
});

it("reads titles' positions and the worn title defensively", () => {
  const title = (extra: object) => ({
    ...item("title-the-bold", "title"),
    name: "the Bold",
    ...extra,
  });
  expect(parseItem(title({ position: "suffix" }))?.position).toBe("suffix");
  expect(parseItem(title({ position: "sideways" }))?.position).toBeUndefined();
  // Only titles stand beside a name.
  expect(parseItem({ ...item("dye-moss", "dye"), position: "prefix" })?.position).toBeUndefined();
  // An older door: read off the name.
  expect(titlePosition({ name: "the Bold" })).toBe("suffix");
  expect(titlePosition({ name: "Stormcaller" })).toBe("prefix");
  expect(titlePosition({ name: "the Bold", position: "prefix" })).toBe("prefix");
  // `title.equipped`: absent, null, a title, or junk.
  expect(parseInventory(INVENTORY)?.equippedTitle).toBeNull();
  expect(parseInventory({ ...INVENTORY, title: { equipped: null } })?.equippedTitle).toBeNull();
  expect(
    parseInventory({ ...INVENTORY, title: { equipped: "title-the-bold" } })?.equippedTitle,
  ).toBe("title-the-bold");
  for (const junk of [7, "title-the-bold", { equipped: 3 }, { equipped: "No Way" }])
    expect(parseInventory({ ...INVENTORY, title: junk })?.equippedTitle).toBeNull();
  // The door's answer to `POST /api/title`.
  expect(parseTitleAnswer({ equipped: "title-the-bold" })).toBe("title-the-bold");
  expect(parseTitleAnswer({ equipped: null })).toBeNull();
  expect(parseTitleAnswer({})).toBeUndefined();
  expect(parseTitleAnswer({ equipped: 4 })).toBeUndefined();
  expect(parseTitleAnswer(null)).toBeUndefined();
});

it("words a name with its title before or after it", () => {
  expect(titledName("Rook", null)).toBe("Rook");
  expect(titledName("Rook", { name: "Arena Veteran", position: "prefix" })).toBe(
    "Arena Veteran Rook",
  );
  expect(titledName("Rook", { name: "the Bold", position: "suffix" })).toBe("Rook the Bold");
  expect(
    ownedTitles([
      item("title-b", "title", 1, "the Unbroken"),
      item("dye-a", "dye"),
      item("title-a", "title", 1, "Stormcaller"),
    ]).map((t) => t.name),
  ).toEqual(["Stormcaller", "the Unbroken"]);
});

it("shows the display name, or the handle before its number", () => {
  const me = { account: "00112233445566ff", admin: false, login: true, handle: "Rook#0042" };
  expect(shownName(parseMe(me))).toBe("Rook");
  expect(shownName(parseMe({ ...me, displayName: "Rook of Ash" }))).toBe("Rook of Ash");
  // Not understood: the handle stands in.
  expect(shownName(parseMe({ ...me, displayName: 12 }))).toBe("Rook");
  expect(shownName(parseMe({ ...me, displayName: "  " }))).toBe("Rook");
  expect(shownName(parseMe({ ...me, account: null, handle: null, displayName: "X" }))).toBeNull();
  expect(shownName(null)).toBeNull();
});

it("looks an item's icon up by its icon field, then its id", () => {
  const files = {
    "/assets/icons/items/dye-moss-128.webp": "moss1",
    "/assets/icons/items/dye-moss-256.webp": "moss2",
    "/assets/icons/infusions/glow-x-128.webp": "x1",
    "/assets/icons/infusions/glow-x-256.webp": "x2",
    "/assets/icons/infusions/glow-y-128.webp": "y1",
    "/assets/icons/infusions/glow-y-256.webp": "y2",
  };
  expect(itemIcon({ id: "dye-moss" }, files)).toEqual({ x1: "moss1", x2: "moss2" });
  // The catalogue names an infusion's icon by its path under assets/icons/.
  expect(itemIcon({ id: "glow-ember-temper", icon: "infusions/glow-x" }, files)).toEqual({
    x1: "x1",
    x2: "x2",
  });
  expect(itemIcon({ id: "glow-y" }, files)).toEqual({ x1: "y1", x2: "y2" });
  expect(itemIcon({ id: "glow-ember-temper", icon: "missing" }, files)).toBeUndefined();
  // The door's icon field is a path under assets/icons/, read defensively.
  const glow = item("glow-x", "weapon_glow");
  expect(parseItem({ ...glow, icon: "infusions/glow-x" })?.icon).toBe("infusions/glow-x");
  expect(parseItem({ ...glow, icon: "glow-x" })?.icon).toBe("glow-x");
  for (const junk of ["../secret", "a/b/c", "/abs", "Infusions/X", 7])
    expect(parseItem({ ...glow, icon: junk })?.icon, String(junk)).toBeUndefined();
  // The shipped dyes and banners have painted icons.
  for (const id of ["dye-moss", "dye-gilded", "banner-griffin", "banner-plain-pennant"])
    expect(itemIcon({ id }), id).toBeDefined();
});

it("draws an infusion's tile in the light visuals.toml gives it", () => {
  const toml = visualsToml;
  const tints = Object.fromEntries(
    [
      ...toml.matchAll(
        /\[glows\.([a-z0-9-]+)\]\s*\ntint = \{ core = "([^"]+)", glow = "([^"]+)", accent = "([^"]+)" \}/g,
      ),
    ].map(([, id, core, glow, accent]) => [id, { core, glow, accent }]),
  );
  expect(Object.keys(tints).length).toBeGreaterThan(0);
  expect(INFUSION_TINTS).toEqual(tints);
});
