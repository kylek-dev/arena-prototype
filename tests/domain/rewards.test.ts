import { expect, it } from "vitest";
import {
  byRarity,
  dropText,
  duplicateText,
  isBigDrop,
  levelText,
  oddsLines,
  parseInventory,
  parseRewarded,
  rewardLines,
} from "../../web/src/domain/rewards";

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
  expect(byRarity(read.items).map(([rarity, items]) => [rarity, items.map((i) => i.name)])).toEqual(
    [
      ["legendary", ["Stormcaller"]],
      ["common", ["Ash Grey Dye", "Moss Dye"]],
    ],
  );
  expect(oddsLines(read.odds)).toEqual([
    "Each finished queue match: a 25% chance of a drop, 35% after a win.",
    "A drop is certain after 5 matches in a row without one.",
    "A drop is Common 60%, Uncommon 25%, Rare 11%, Epic 3.5%, Legendary 0.5%.",
    "The epic or legendary chance rises by 0.5% with every match without one, so one comes within 198 matches. Yours is 14% now.",
  ]);
  for (const bad of [
    { ...raw, items: [{ ...raw.items[0], acquired: -1 }] },
    { ...raw, odds: { ...ODDS, drop_percent: 101 } },
    { ...raw, odds: { ...ODDS, rarity_percent: { common: 60 } } },
    { ...raw, level: null },
  ])
    expect(parseInventory(bad)).toBeNull();
});
