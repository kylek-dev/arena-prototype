// `/preview` (admin): sample reward, rank and party drop messages in the
// door's own wire format, so the in-game notices and chat lines can be
// checked without playing matches. The page shows them marked as a
// preview; nothing is sent or saved. Pure, so it is unit tested.

import type { Rarity } from "./rewards";
import { RARITIES } from "./rewards";

/** One shipped item of each rarity (crates/arena-world/src/economy/catalogue.json). */
const SAMPLE_ITEMS: Record<Rarity, object> = {
  common: { id: "dye-moss", name: "Moss Dye", kind: "dye", rarity: "common", spell: null },
  uncommon: {
    id: "banner-twin-spears",
    name: "Twin Spears Banner",
    kind: "banner",
    rarity: "uncommon",
    spell: null,
  },
  rare: {
    id: "look-mend-dawnlight",
    name: "Mend: Dawnlight",
    kind: "spell_look",
    rarity: "rare",
    spell: "Mend",
  },
  epic: {
    id: "look-quell-frostbind",
    name: "Quell: Frostbind",
    kind: "spell_look",
    rarity: "epic",
    spell: "Quell",
  },
  legendary: {
    id: "look-rift-bolt-starfall",
    name: "Rift Bolt: Starfall",
    kind: "spell_look",
    rarity: "legendary",
    spell: "Rift Bolt",
  },
};
const SALVAGE: Record<Rarity, number> = {
  common: 5,
  uncommon: 15,
  rare: 40,
  epic: 120,
  legendary: 400,
};

export const PREVIEW_USAGE =
  "/preview loot [rarity|none] [dup] · rank [placement|placed|up|down] · party [rarity] · all";

const isRarity = (word: string | undefined): word is Rarity =>
  !!word && (RARITIES as readonly string[]).includes(word);

function drop(rarity: Rarity, duplicate: boolean) {
  return { ...SAMPLE_ITEMS[rarity], duplicate };
}

function rewarded(rarity: Rarity | null, duplicate: boolean) {
  return {
    type: "rewarded",
    match_id: "00000000000000aa",
    experience: 350,
    before: { level: 1, into: 800, needed: 1000 },
    after: { level: 2, into: 150, needed: 1100 },
    marks: 140,
    glory: 30,
    materials: rarity && duplicate ? SALVAGE[rarity] : 0,
    first_win: true,
    streak: 2,
    glory_capped: false,
    wallet: { marks: 325, glory: 60, materials: 0, glory_this_week: 60, glory_cap: 1000 },
    drop: rarity ? drop(rarity, duplicate) : null,
  };
}

function standing(fields: {
  points: number | null;
  tier: string | null;
  division: number | null;
  played: number;
  wins: number;
  losses: number;
}) {
  return {
    mode: "1v1",
    ...fields,
    placements_left: Math.max(0, 5 - fields.played),
    draws: 0,
  };
}

function rated(kind: "placement" | "placed" | "up" | "down") {
  const unplaced = (played: number, wins: number) =>
    standing({ points: null, tier: null, division: null, played, wins, losses: played - wins });
  const [before, after, result] =
    kind === "placement"
      ? [unplaced(1, 1), unplaced(2, 2), "won"]
      : kind === "placed"
        ? [
            unplaced(4, 3),
            standing({
              points: 1340,
              tier: "vanguard",
              division: 3,
              played: 5,
              wins: 4,
              losses: 1,
            }),
            "won",
          ]
        : kind === "up"
          ? [
              standing({
                points: 1390,
                tier: "vanguard",
                division: 3,
                played: 8,
                wins: 6,
                losses: 2,
              }),
              standing({
                points: 1412,
                tier: "vanguard",
                division: 2,
                played: 9,
                wins: 7,
                losses: 2,
              }),
              "won",
            ]
          : [
              standing({
                points: 1305,
                tier: "vanguard",
                division: 3,
                played: 8,
                wins: 5,
                losses: 3,
              }),
              standing({
                points: 1286,
                tier: "sentinel",
                division: 1,
                played: 9,
                wins: 5,
                losses: 4,
              }),
              "lost",
            ];
  return { type: "rated", queue: "ranked_1v1", standing: result, before, after };
}

function partyDrop(rarity: Rarity) {
  return { type: "party_drop", from: "Wren#0007", drop: drop(rarity, false) };
}

/** The messages `/preview <args>` shows, or what is wrong with the args. */
export function previewMessages(args: string): { messages: object[] } | { error: string } {
  const [what, option, extra] = args.trim().toLowerCase().split(/\s+/);
  if (what === "loot" || what === "reward") {
    if (option === "none") return { messages: [rewarded(null, false)] };
    if (option !== undefined && !isRarity(option)) return { error: `Usage: ${PREVIEW_USAGE}` };
    return { messages: [rewarded(option ?? "epic", extra === "dup")] };
  }
  if (what === "rank") {
    const kind = option ?? "up";
    if (kind !== "placement" && kind !== "placed" && kind !== "up" && kind !== "down")
      return { error: `Usage: ${PREVIEW_USAGE}` };
    return { messages: [rated(kind)] };
  }
  if (what === "party") {
    if (option !== undefined && !isRarity(option)) return { error: `Usage: ${PREVIEW_USAGE}` };
    return { messages: [partyDrop(option ?? "legendary")] };
  }
  if (what === "all")
    return { messages: [rewarded("legendary", false), rated("up"), partyDrop("rare")] };
  return { error: `Usage: ${PREVIEW_USAGE}` };
}
