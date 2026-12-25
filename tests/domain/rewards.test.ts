import { expect, it } from "vitest";
import { listed } from "../../web/src/domain/collection";
import {
  dropText,
  duplicateText,
  forgeRow,
  handName,
  parseCrafted,
  refusalText,
  weaponKey,
  isBigDrop,
  levelText,
  oddsTable,
  parseDrop,
  parseInventory,
  parseRewarded,
  partyDropText,
  rewardChatLines,
  rewardLines,
} from "../../web/src/domain/rewards";
import { parseQueueMessage } from "../../web/src/domain/matchmaking";
import { previewMessages } from "../../web/src/domain/progress-preview";
import { ratingChangeText } from "../../web/src/domain/ranked";

const level = (level: number, into: number, needed: number) => ({ level, into, needed });
const wallet = { marks: 140, glory: 30, materials: 0, glory_this_week: 30, glory_cap: 1000 };
export const REWARDED = {
  type: "rewarded",
  match_id: "00000000000000ab",
  experience: 350,
  before: level(1, 900, 1000),
  after: level(2, 250, 1100),
  marks: 140,
  glory: 30,
  materials: 0,
  first_win: true,
  streak: 3,
  glory_capped: false,
  wallet,
  drop: {
    id: "look-rift-bolt-starfall",
    name: "Rift Bolt: Starfall",
    kind: "spell_look",
    rarity: "legendary",
    spell: "Rift Bolt",
    duplicate: false,
  },
};
const ODDS = {
  drop_percent: 25,
  drop_win_percent: 35,
  guaranteed_after: 5,
  rarity_percent: { common: 60, uncommon: 25, rare: 11, epic: 3.5, legendary: 0.5 },
  epic_rise_percent: 0.5,
  epic_at_most: 198,
  epic_now_percent: 14,
  legendary_of_epic: 8,
};

it("parses a match's reward strictly", () => {
  const reward = parseRewarded(REWARDED)!;
  expect(reward).toMatchObject({
    matchId: "00000000000000ab",
    experience: 350,
    after: { level: 2, into: 250 },
    firstWin: true,
    wallet: { marks: 140, gloryThisWeek: 30, gloryCap: 1000 },
    drop: {
      name: "Rift Bolt: Starfall",
      rarity: "legendary",
      spell: "Rift Bolt",
      duplicate: false,
    },
  });
  expect(parseRewarded({ ...REWARDED, drop: null })?.drop).toBeNull();
  for (const bad of [
    { ...REWARDED, match_id: "ab" },
    { ...REWARDED, experience: -1 },
    { ...REWARDED, after: level(2, 1100, 1100) },
    { ...REWARDED, wallet: { ...wallet, marks: "lots" } },
    { ...REWARDED, drop: { ...REWARDED.drop, rarity: "mythic" } },
    { ...REWARDED, drop: { ...REWARDED.drop, spell: null } },
    { ...REWARDED, drop: { ...REWARDED.drop, duplicate: undefined } },
    { ...REWARDED, first_win: "yes" },
  ])
    expect(parseRewarded(bad)).toBeNull();
});

it("words a reward and its drop", () => {
  const reward = parseRewarded(REWARDED)!;
  expect(rewardLines(reward)).toEqual([
    "+350 experience",
    "Level up: 2",
    "+140 Marks",
    "+30 Glory",
    "First win of the day",
    "3 wins in a row",
  ]);
  const capped = parseRewarded({
    ...REWARDED,
    glory: 0,
    glory_capped: true,
    first_win: false,
    streak: 0,
  })!;
  expect(rewardLines(capped)).toContain("+0 Glory (weekly cap of 1,000 reached)");
  expect(rewardLines(capped)).not.toContain("First win of the day");
  const unranked = parseRewarded({ ...REWARDED, glory: 0, streak: 1 })!;
  expect(rewardLines(unranked).some((line) => line.includes("Glory"))).toBe(false);
  expect(dropText(reward.drop!)).toBe("Legendary spell look: Rift Bolt: Starfall");
  expect(isBigDrop("legendary") && isBigDrop("epic") && !isBigDrop("rare")).toBe(true);
  expect(duplicateText(reward.drop!, 0)).toBeNull();
  expect(duplicateText({ ...reward.drop!, duplicate: true }, 400)).toBe(
    "Already owned: salvaged into 400 Materials.",
  );
  expect(levelText(reward.after)).toBe("Level 2 · 250 / 1,100");
});

it("reads an inventory and words the published odds", () => {
  const raw = {
    level: level(3, 50, 1200),
    experience: 2150,
    wallet,
    items: [
      { id: "dye-moss", name: "Moss Dye", kind: "dye", rarity: "common", spell: null, acquired: 5 },
      {
        id: "dye-ash-grey",
        name: "Ash Grey Dye",
        kind: "dye",
        rarity: "common",
        spell: null,
        acquired: 9,
      },
      {
        id: "title-stormcaller",
        name: "Stormcaller",
        kind: "title",
        rarity: "legendary",
        spell: null,
        acquired: 7,
      },
    ],
    catalogue_size: 24,
    odds: ODDS,
  };
  const read = parseInventory(raw)!;
  expect(read.items).toHaveLength(3);
  // One list: the owned ones from the rarest down, then every other one.
  const list = listed(read.items);
  expect(list.slice(0, 3).map((item) => item.name)).toEqual([
    "Stormcaller",
    "Ash Grey Dye",
    "Moss Dye",
  ]);
  expect(list.slice(0, 3).every((item) => item.owned)).toBe(true);
  expect(list.slice(3).some((item) => item.owned)).toBe(false);
  expect(new Set(list.map((item) => item.id)).size).toBe(list.length);
  expect(
    oddsTable(read.odds).map((group) => [group.title, ...group.rows.map((r) => [r.name, r.value])]),
  ).toEqual([
    [
      "Chance per queue match",
      ["Any match", "25%"],
      ["Win", "35%"],
      ["Guaranteed after", "5 matches without a drop"],
    ],
    [
      "Rarity of a drop",
      ["Common", "60%"],
      ["Uncommon", "25%"],
      ["Rare", "11%"],
      ["Epic", "3.5%"],
      ["Legendary", "0.5%"],
    ],
    [
      "Epic or legendary",
      ["Share of your drops now", "14%"],
      ["Every match without one", "+0.5%"],
      ["Guaranteed within", "198 matches"],
    ],
  ]);
  for (const bad of [
    { ...raw, items: [{ ...raw.items[0], acquired: -1 }] },
    { ...raw, odds: { ...ODDS, drop_percent: 101 } },
    { ...raw, odds: { ...ODDS, rarity_percent: { common: 60 } } },
    { ...raw, level: null },
  ])
    expect(parseInventory(bad)).toBeNull();
  expect(read.glows).toEqual({});
});

it("reads a weapon glow drop and the glows worn on each weapon", () => {
  const glow = {
    id: "glow-crimson-oath",
    name: "Crimson Oath",
    kind: "weapon_glow",
    rarity: "epic",
    spell: null,
    acquired: 4,
  };
  const raw = {
    level: level(3, 50, 1200),
    experience: 2150,
    wallet,
    items: [glow],
    catalogue_size: 28,
    odds: ODDS,
    glows: { "nightblade.main": "glow-crimson-oath", "nightblade.off": "glow-crimson-oath" },
  };
  const read = parseInventory(raw)!;
  expect(read.items[0]).toMatchObject({ kind: "weapon_glow", rarity: "epic" });
  expect(read.glows["nightblade.off"]).toBe("glow-crimson-oath");
  expect(parseDrop({ ...glow, duplicate: false })).toMatchObject({ kind: "weapon_glow" });
  for (const glows of [
    { nightblade: "glow-crimson-oath" },
    { "nightblade.main": "dye-moss" },
    { "nightblade.main": 3 },
    ["glow-crimson-oath"],
  ])
    expect(parseInventory({ ...raw, glows })).toBeNull();
  // A spell look must name its spell, and nothing else may.
  expect(parseInventory({ ...raw, items: [{ ...glow, spell: "Rift Bolt" }] })).toBeNull();
});

it("words a reward and a party member's drop for the chat", () => {
  const reward = parseRewarded(REWARDED)!;
  expect(rewardChatLines(reward)).toEqual([
    "Rewards: +350 experience, +140 Marks, +30 Glory (first win of the day, 3 wins in a row).",
    "Level up! You reached level 2.",
    "You received Rift Bolt: Starfall (legendary spell look).",
  ]);
  const dye = { id: "dye-moss", name: "Moss Dye", kind: "dye", rarity: "common", spell: null };
  const duplicate = parseRewarded({
    ...REWARDED,
    after: level(1, 950, 1000),
    first_win: false,
    streak: 0,
    glory: 0,
    materials: 5,
    drop: { ...dye, duplicate: true },
  })!;
  expect(rewardChatLines(duplicate)).toEqual([
    "Rewards: +350 experience, +140 Marks.",
    "You received Moss Dye (common dye), already owned: salvaged into 5 Materials.",
  ]);
  expect(partyDropText("Wren#0007", parseDrop({ ...dye, duplicate: false })!)).toBe(
    "Wren#0007 received Moss Dye (common dye).",
  );
  expect(parseDrop({ ...dye })).toBeNull();
});

it("previews every kind of notice in the door's own format", () => {
  const kinds = (args: string) => {
    const shown = previewMessages(args);
    if ("error" in shown) throw new Error(shown.error);
    return shown.messages.map(
      (message) => parseQueueMessage(JSON.stringify(message))?.type ?? "unparsed",
    );
  };
  for (const rarity of ["common", "uncommon", "rare", "epic", "legendary", "none"])
    expect(kinds(`loot ${rarity}`)).toEqual(["rewarded"]);
  expect(kinds("loot rare dup")).toEqual(["rewarded"]);
  for (const kind of ["placement", "placed", "up", "down"])
    expect(kinds(`rank ${kind}`)).toEqual(["rated"]);
  expect(kinds("party epic")).toEqual(["party_drop"]);
  expect(kinds("all")).toEqual(["rewarded", "rated", "party_drop"]);
  for (const bad of ["", "loot shiny", "rank sideways", "party none", "coins"])
    expect("error" in previewMessages(bad), bad).toBe(true);
  // The rank samples move the way they say.
  const rank = (kind: string) => {
    const shown = previewMessages(`rank ${kind}`);
    const message =
      "messages" in shown ? parseQueueMessage(JSON.stringify(shown.messages[0])) : null;
    return message?.type === "rated" ? ratingChangeText(message.before, message.after) : null;
  };
  expect(rank("placement")).toBe("Placement match 2 of 5 played.");
  expect(rank("placed")).toBe("Placed in Vanguard III with 1340 points.");
  expect(rank("up")).toBe("+22 points · Up to Vanguard II (1412).");
  expect(rank("down")).toBe("−19 points · Down to Sentinel I (1286).");
});

it("lists the forge's glows with their price and whether each is owned or affordable", () => {
  const forge = [
    {
      id: "glow-ember-temper",
      name: "Ember Temper",
      kind: "weapon_glow",
      rarity: "uncommon",
      spell: null,
      materials: 60,
    },
    {
      id: "glow-hollow-star",
      name: "Hollow Star",
      kind: "weapon_glow",
      rarity: "legendary",
      spell: null,
      materials: 1600,
    },
  ];
  const raw = {
    level: level(3, 50, 1200),
    experience: 2150,
    wallet: { ...wallet, materials: 200 },
    items: [{ ...forge[0], materials: undefined, acquired: 4 }],
    catalogue_size: 28,
    odds: ODDS,
    glows: {},
    forge,
  };
  const read = parseInventory(raw)!;
  expect(read.forge.map((item) => [item.id, item.materials])).toEqual([
    ["glow-ember-temper", 60],
    ["glow-hollow-star", 1600],
  ]);
  const owned = new Set(read.items.map((item) => item.id));
  expect(forgeRow(read.forge[0], owned, 200)).toEqual({ state: "owned", text: "60 Materials" });
  expect(forgeRow(read.forge[1], owned, 200)).toEqual({
    state: "short",
    text: "1,600 Materials",
    short: 1400,
  });
  expect(forgeRow(read.forge[1], new Set(), 1600).state).toBe("ready");
  for (const bad of [
    [{ ...forge[0], materials: 0 }],
    [{ ...forge[0], materials: -1 }],
    [{ ...forge[0], kind: "sword" }],
    { glow: forge[0] },
  ])
    expect(parseInventory({ ...raw, forge: bad })).toBeNull();
  // An older door sends no forge.
  expect(parseInventory({ ...raw, forge: undefined })!.forge).toEqual([]);
});

it("reads what the forge made and words every refusal", () => {
  const made = parseCrafted({
    item: {
      id: "glow-crimson-oath",
      name: "Crimson Oath",
      kind: "weapon_glow",
      rarity: "epic",
      spell: null,
    },
    wallet: { ...wallet, materials: 20 },
  })!;
  expect(made.item.name).toBe("Crimson Oath");
  expect(made.wallet.materials).toBe(20);
  expect(parseCrafted({ item: null, wallet })).toBeNull();
  expect(refusalText("too_poor")).toBe("Not enough Materials.");
  expect(refusalText("not_owned")).toBe("You do not own that.");
  expect(refusalText("not_a_glow")).toBe("That is not an infusion.");
  expect(refusalText(null)).toBe("That did not work. Try again.");
  expect(refusalText("something_new")).toBe("That did not work. Try again.");
});

it("names each hand a class wears a glow in and lists the glows owned", () => {
  expect(weaponKey("nightblade", "off")).toBe("nightblade.off");
  expect(handName("main", ["main"])).toBe("Weapon");
  expect(handName("main", ["main", "off"])).toBe("Right hand");
  expect(handName("off", ["main", "off"])).toBe("Left hand");
  const items = [
    {
      id: "glow-rime-whisper",
      name: "Rime Whisper",
      kind: "weapon_glow" as const,
      rarity: "rare" as const,
      spell: null,
    },
    {
      id: "dye-moss",
      name: "Moss Dye",
      kind: "dye" as const,
      rarity: "common" as const,
      spell: null,
    },
    {
      id: "glow-crimson-oath",
      name: "Crimson Oath",
      kind: "weapon_glow" as const,
      rarity: "epic" as const,
      spell: null,
    },
  ];
  const glows = listed(items, "weapon_glow");
  expect(glows.slice(0, 2).map((item) => item.id)).toEqual([
    "glow-crimson-oath",
    "glow-rime-whisper",
  ]);
  expect(glows.every((item) => item.kind === "weapon_glow")).toBe(true);
});
