// Rewards and loot (ADR 0090): what the front door says a match paid (the
// queue's `rewarded` message) and what an account owns (`GET
// /api/inventory`), and how the interface words them. Pure, so it is unit
// tested without a server.

import { matches } from "./search";

export type Rarity = "common" | "uncommon" | "rare" | "epic" | "legendary";
export const RARITIES: readonly Rarity[] = ["common", "uncommon", "rare", "epic", "legendary"];
const RARITY_NAMES: Record<Rarity, string> = {
  common: "Common",
  uncommon: "Uncommon",
  rare: "Rare",
  epic: "Epic",
  legendary: "Legendary",
};
export type ItemKind = "dye" | "banner" | "title" | "spell_look" | "weapon_glow";
/** What a kind is to the player: its name, whether it is an object carried
 * in the bags (ADR 0153) rather than an unlock shown on a tab of its own,
 * and a line for its tooltip. A future kind (gear, a consumable) declares
 * itself physical here and the bags take it. The weapon glow's player name
 * is "Infusion" (the user's choice of 2026-12-21); code and data keep
 * "glow". */
const KINDS: Record<ItemKind, { name: string; physical: boolean; about: string }> = {
  dye: {
    name: "Dye",
    physical: true,
    about: "A dye for your fighter's gear. Wearing a dye comes in a later update.",
  },
  banner: {
    name: "Banner",
    physical: true,
    about: "A banner to fly as your own. Flying a banner comes in a later update.",
  },
  title: {
    name: "Title",
    physical: false,
    about: "A title worn with your name. Choose one on the Titles tab.",
  },
  spell_look: {
    name: "Spell look",
    physical: false,
    about: "A new look for one of your spells.",
  },
  weapon_glow: {
    name: "Infusion",
    physical: false,
    about: "Light infused into a weapon. Choose one per hand on the Infusions tab.",
  },
};

export type TitlePosition = "prefix" | "suffix";
export type Item = {
  id: string;
  name: string;
  kind: ItemKind;
  rarity: Rarity;
  /** The spell a spell look restyles. */
  spell: string | null;
  /** The painted icon when the door names one, a path under
   * `assets/icons/` without size or extension (`infusions/<id>`); otherwise
   * the item's own id is looked up (`domain/item-icons`). */
  icon?: string;
  /** Where a title stands beside the name ("Arena Veteran Rook", "Rook
   * the Bold"); titles only. */
  position?: TitlePosition;
  /** How many are held, for a stackable item; 1 when the door says none. */
  count?: number;
};
export type Drop = Item & { duplicate: boolean };
export type Level = { level: number; into: number; needed: number };
export type Wallet = {
  marks: number;
  glory: number;
  materials: number;
  gloryThisWeek: number;
  gloryCap: number;
};
/** What one match paid. */
export type Reward = {
  type: "rewarded";
  matchId: string;
  experience: number;
  before: Level;
  after: Level;
  marks: number;
  glory: number;
  materials: number;
  firstWin: boolean;
  streak: number;
  gloryCapped: boolean;
  wallet: Wallet;
  drop: Drop | null;
};
export type Odds = {
  dropPercent: number;
  dropWinPercent: number;
  guaranteedAfter: number;
  rarityPercent: Record<Rarity, number>;
  epicRisePercent: number;
  epicAtMost: number;
  epicNowPercent: number;
};
export type Inventory = {
  level: Level;
  experience: number;
  wallet: Wallet;
  items: (Item & { acquired: number })[];
  odds: Odds;
  /** The weapon glow worn on each weapon (`<class id>.main` or `.off`),
   * ADR 0150. */
  glows: Record<string, string>;
  /** What the forge makes, with its price in Materials (ADR 0150). */
  forge: ForgeItem[];
  /** The title worn, or none; `null` too from a door that has no titles
   * yet. */
  equippedTitle?: string | null;
};
export type ForgeItem = Item & { materials: number };
export type Hand = "main" | "off";

const WEAPON = /^[a-z][a-z0-9_]{0,31}\.(main|off)$/;
const GLOW = /^glow-[a-z0-9-]{1,58}$/;

/** The worn glows; `{}` when absent (an older door), `null` when malformed. */
function parseGlows(raw: unknown): Record<string, string> | null {
  if (raw === undefined) return {};
  const v = object(raw);
  if (!v) return null;
  const glows: Record<string, string> = {};
  for (const [weapon, glow] of Object.entries(v)) {
    if (!WEAPON.test(weapon) || typeof glow !== "string" || !GLOW.test(glow)) return null;
    glows[weapon] = glow;
  }
  return glows;
}

const count = (value: unknown): value is number =>
  Number.isSafeInteger(value) && (value as number) >= 0;
const percent = (value: unknown): value is number =>
  typeof value === "number" && Number.isFinite(value) && value >= 0 && value <= 100;
const object = (raw: unknown): Record<string, unknown> | null =>
  raw && typeof raw === "object" && !Array.isArray(raw) ? (raw as Record<string, unknown>) : null;

export const isRarity = (value: unknown): value is Rarity =>
  typeof value === "string" && (RARITIES as readonly string[]).includes(value);

export function parseLevel(raw: unknown): Level | null {
  const v = object(raw);
  if (!v || !count(v.level) || v.level < 1 || !count(v.into) || !count(v.needed)) return null;
  if (v.needed < 1 || v.into >= v.needed) return null;
  return { level: v.level, into: v.into, needed: v.needed };
}

export function parseWallet(raw: unknown): Wallet | null {
  const v = object(raw);
  if (!v) return null;
  const { marks, glory, materials, glory_this_week, glory_cap } = v;
  if (![marks, glory, materials, glory_this_week, glory_cap].every(count)) return null;
  return {
    marks: marks as number,
    glory: glory as number,
    materials: materials as number,
    gloryThisWeek: glory_this_week as number,
    gloryCap: glory_cap as number,
  };
}

const ITEM_ID = /^[a-z0-9-]{1,64}$/;
/** An icon path under assets/icons/: one or two id-like parts. */
const ICON_PATH = /^(?:[a-z0-9-]{1,64}\/)?[a-z0-9-]{1,64}$/;

/** Where a title stands: the door's `position`, or from an older door,
 * read off the name (a title starting "the" follows the name). */
export function titlePosition(item: Pick<Item, "name" | "position">): TitlePosition {
  if (item.position) return item.position;
  return /^the\s/i.test(item.name) ? "suffix" : "prefix";
}

export function parseItem(raw: unknown): Item | null {
  const v = object(raw);
  if (!v || typeof v.id !== "string" || !ITEM_ID.test(v.id)) return null;
  if (typeof v.name !== "string" || !v.name || v.name.length > 80) return null;
  if (typeof v.kind !== "string" || !(v.kind in KINDS) || !isRarity(v.rarity)) return null;
  const spell = v.spell ?? null;
  if (spell !== null && (typeof spell !== "string" || spell.length > 40)) return null;
  if ((spell !== null) !== (v.kind === "spell_look")) return null;
  const item: Item = { id: v.id, name: v.name, kind: v.kind as ItemKind, rarity: v.rarity, spell };
  // Optional fields from newer doors; a value not understood is left out
  // rather than refusing the whole item.
  if (typeof v.icon === "string" && ICON_PATH.test(v.icon)) item.icon = v.icon;
  if (v.kind === "title" && (v.position === "prefix" || v.position === "suffix"))
    item.position = v.position;
  if (Number.isSafeInteger(v.count) && (v.count as number) > 1 && (v.count as number) <= 9999)
    item.count = v.count as number;
  return item;
}

/** The worn title from `GET /api/inventory`'s `title`; `null` when none,
 * absent (an older door) or not understood. */
export function parseEquippedTitle(raw: unknown): string | null {
  const equipped = object(raw)?.equipped;
  return typeof equipped === "string" && ITEM_ID.test(equipped) ? equipped : null;
}

/** `POST /api/title`'s answer: the title now worn; `undefined` when not
 * understood. */
export function parseTitleAnswer(raw: unknown): string | null | undefined {
  const v = object(raw);
  if (!v || !("equipped" in v)) return undefined;
  if (v.equipped === null) return null;
  return typeof v.equipped === "string" && ITEM_ID.test(v.equipped) ? v.equipped : undefined;
}

/** A drop as the door sends it: an item and whether it was already owned. */
export function parseDrop(raw: unknown): Drop | null {
  const item = parseItem(raw);
  const duplicate = object(raw)?.duplicate;
  return item && typeof duplicate === "boolean" ? { ...item, duplicate } : null;
}

/** The queue's `rewarded` message; `null` when not understood. */
export function parseRewarded(raw: unknown): Reward | null {
  const v = object(raw);
  if (!v || v.type !== "rewarded") return null;
  if (typeof v.match_id !== "string" || !/^[0-9a-f]{16}$/.test(v.match_id)) return null;
  const before = parseLevel(v.before);
  const after = parseLevel(v.after);
  const wallet = parseWallet(v.wallet);
  if (!before || !after || !wallet) return null;
  if (![v.experience, v.marks, v.glory, v.materials, v.streak].every(count)) return null;
  if (typeof v.first_win !== "boolean" || typeof v.glory_capped !== "boolean") return null;
  let drop: Drop | null = null;
  if (v.drop !== null && v.drop !== undefined) {
    drop = parseDrop(v.drop);
    if (!drop) return null;
  }
  return {
    type: "rewarded",
    matchId: v.match_id,
    experience: v.experience as number,
    before,
    after,
    marks: v.marks as number,
    glory: v.glory as number,
    materials: v.materials as number,
    firstWin: v.first_win,
    streak: v.streak as number,
    gloryCapped: v.glory_capped,
    wallet,
    drop,
  };
}

function parseOdds(raw: unknown): Odds | null {
  const v = object(raw);
  const rarity = object(v?.rarity_percent);
  if (!v || !rarity) return null;
  if (!RARITIES.every((name) => percent(rarity[name]))) return null;
  const { drop_percent, drop_win_percent, epic_rise_percent, epic_now_percent } = v;
  if (![drop_percent, drop_win_percent, epic_rise_percent, epic_now_percent].every(percent))
    return null;
  if (!count(v.guaranteed_after) || !count(v.epic_at_most)) return null;
  return {
    dropPercent: drop_percent as number,
    dropWinPercent: drop_win_percent as number,
    guaranteedAfter: v.guaranteed_after,
    rarityPercent: Object.fromEntries(RARITIES.map((name) => [name, rarity[name]])) as Record<
      Rarity,
      number
    >,
    epicRisePercent: epic_rise_percent as number,
    epicAtMost: v.epic_at_most,
    epicNowPercent: epic_now_percent as number,
  };
}

/** `GET /api/inventory`'s answer; `null` when not understood. */
export function parseInventory(raw: unknown): Inventory | null {
  const v = object(raw);
  if (!v || !Array.isArray(v.items) || v.items.length > 10_000) return null;
  const level = parseLevel(v.level);
  const wallet = parseWallet(v.wallet);
  const odds = parseOdds(v.odds);
  const glows = parseGlows(v.glows);
  const forge = parseForge(v.forge);
  if (!level || !wallet || !odds || !glows || !forge || !count(v.experience)) return null;
  const items: Inventory["items"] = [];
  for (const raw of v.items) {
    const item = parseItem(raw);
    const acquired = object(raw)?.acquired;
    if (!item || !count(acquired)) return null;
    items.push({ ...item, acquired });
  }
  return {
    level,
    experience: v.experience,
    wallet,
    items,
    odds,
    glows,
    forge,
    equippedTitle: parseEquippedTitle(v.title),
  };
}

/** The forge's list; `[]` when absent (an older door), `null` when malformed. */
function parseForge(raw: unknown): ForgeItem[] | null {
  if (raw === undefined) return [];
  if (!Array.isArray(raw) || raw.length > 1_000) return null;
  const items: ForgeItem[] = [];
  for (const entry of raw) {
    const item = parseItem(entry);
    const materials = object(entry)?.materials;
    if (!item || !count(materials) || materials === 0) return null;
    items.push({ ...item, materials });
  }
  return items;
}

/** `POST /api/forge`'s answer: the item made and the wallets after. */
export function parseCrafted(raw: unknown): { item: Item; wallet: Wallet } | null {
  const v = object(raw);
  const item = parseItem(v?.item);
  const wallet = parseWallet(v?.wallet);
  return item && wallet ? { item, wallet } : null;
}

/** The forge's list as its window shows it: the owned ones first, each part
 * from the cheapest up. */
export function forgeOrder(items: ForgeItem[], owned: ReadonlySet<string>): ForgeItem[] {
  return [...items].sort(
    (a, b) =>
      Number(owned.has(b.id)) - Number(owned.has(a.id)) ||
      a.materials - b.materials ||
      a.name.localeCompare(b.name),
  );
}

/** A forge item as a row shows it: owned, affordable, or how far short. */
export function forgeRow(
  item: ForgeItem,
  owned: ReadonlySet<string>,
  materials: number,
): { state: "owned" | "ready" | "short"; text: string; short?: number } {
  const price = `${item.materials.toLocaleString("en-US")} Materials`;
  if (owned.has(item.id)) return { state: "owned", text: price };
  if (materials >= item.materials) return { state: "ready", text: price };
  return { state: "short", text: price, short: item.materials - materials };
}

const REFUSALS: Record<string, string> = {
  too_poor: "Not enough Materials.",
  already_owned: "You own it already.",
  not_craftable: "The forge does not make that.",
  unknown_item: "That item no longer exists.",
  not_owned: "You do not own that.",
  no_such_weapon: "That class holds no such weapon.",
  not_a_glow: "That is not an infusion.",
  not_a_title: "That is not a title.",
  not_logged_in: "Log in to use the forge, infusions and titles.",
  rate_limited: "Too many requests. Try again in a moment.",
  offline: "The server could not be reached.",
};
/** What a refused forge, infusion or title request means to the player. */
export const refusalText = (code: string | null) =>
  (code && REFUSALS[code]) ?? "That did not work. Try again.";

/** The weapon key a glow is worn on (`<class id>.<hand>`). */
export const weaponKey = (classId: string, hand: Hand) => `${classId}.${hand}`;
/** The hand's name as the picker labels it. */
export const handName = (hand: Hand, hands: readonly Hand[]) =>
  hands.length === 1 ? "Weapon" : hand === "main" ? "Right hand" : "Left hand";

export const rarityName = (rarity: Rarity) => RARITY_NAMES[rarity];
export const kindName = (kind: ItemKind) => KINDS[kind].name;
/** A line about the kind, for an item's tooltip. */
export const kindAbout = (kind: ItemKind) => KINDS[kind].about;
/** Whether a search for `query` finds `item`: by name, rarity or kind. */
export const itemMatches = (query: string, item: Item) =>
  matches(query, item.name, rarityName(item.rarity), kindName(item.kind), item.spell);
/** Whether items of `kind` are objects carried in the bags (ADR 0153). */
export const isPhysical = (kind: ItemKind) => KINDS[kind].physical;
/** The owned titles, by name. */
export const ownedTitles = <T extends Item>(items: readonly T[]) =>
  items.filter((item) => item.kind === "title").sort((a, b) => a.name.localeCompare(b.name));
/** How `name` reads wearing `title` ("Arena Veteran Rook", "Rook the
 * Bold"), or bare with none. */
export function titledName(name: string, title: Pick<Item, "name" | "position"> | null) {
  if (!title) return name;
  return titlePosition(title) === "prefix" ? `${title.name} ${name}` : `${name} ${title.name}`;
}
/** Epic and legendary drops get the bigger moment. */
export const isBigDrop = (rarity: Rarity) => rarity === "epic" || rarity === "legendary";

const grouped = (value: number) => value.toLocaleString("en-US");

/** "Level 4 · 250 / 1,300" */
export function levelText(level: Level) {
  return `Level ${level.level} · ${grouped(level.into)} / ${grouped(level.needed)}`;
}

/** The share of the way to the next level, 0 to 1. */
export const levelShare = (level: Level) => Math.min(1, level.into / level.needed);

/** The lines a rewards screen lists, in order. */
export function rewardLines(reward: Reward): string[] {
  const lines = [`+${grouped(reward.experience)} experience`];
  if (reward.after.level > reward.before.level) lines.push(`Level up: ${reward.after.level}`);
  lines.push(`+${grouped(reward.marks)} Marks`);
  if (reward.glory > 0 || reward.gloryCapped)
    lines.push(
      reward.gloryCapped
        ? `+${grouped(reward.glory)} Glory (weekly cap of ${grouped(reward.wallet.gloryCap)} reached)`
        : `+${grouped(reward.glory)} Glory`,
    );
  if (reward.firstWin) lines.push("First win of the day");
  if (reward.streak >= 2) lines.push(`${reward.streak} wins in a row`);
  return lines;
}

/** What a drop was: "Epic spell look: Rift Bolt: Verdant Flame". */
export function dropText(drop: Drop) {
  return `${rarityName(drop.rarity)} ${kindName(drop.kind).toLowerCase()}: ${drop.name}`;
}

/** What became of a duplicate. */
export function duplicateText(drop: Drop, materials: number) {
  return drop.duplicate ? `Already owned: salvaged into ${grouped(materials)} Materials.` : null;
}

/** The published odds, in groups of a name and its value. */
export function oddsTable(
  odds: Odds,
): { title: string; rows: { name: string; value: string; rarity?: Rarity }[] }[] {
  const share = (value: number) =>
    `${value.toLocaleString("en-US", { maximumFractionDigits: 2 })}%`;
  return [
    {
      title: "Chance per queue match",
      rows: [
        { name: "Any match", value: share(odds.dropPercent) },
        { name: "Win", value: share(odds.dropWinPercent) },
        { name: "Guaranteed after", value: `${odds.guaranteedAfter} matches without a drop` },
      ],
    },
    {
      title: "Rarity of a drop",
      rows: RARITIES.map((rarity) => ({
        name: rarityName(rarity),
        value: share(odds.rarityPercent[rarity]),
        rarity,
      })),
    },
    {
      title: "Epic or legendary",
      rows: [
        { name: "Share of your drops now", value: share(odds.epicNowPercent) },
        { name: "Every match without one", value: `+${share(odds.epicRisePercent)}` },
        { name: "Guaranteed within", value: `${odds.epicAtMost} matches` },
      ],
    },
  ];
}

/** "Moss Dye (common dye)": a drop named for a chat line. */
function dropName(drop: Drop) {
  return `${drop.name} (${rarityName(drop.rarity).toLowerCase()} ${kindName(drop.kind).toLowerCase()})`;
}

/** The chat lines a reward adds to its player's own chat, in order. */
export function rewardChatLines(reward: Reward): string[] {
  const paid = [`+${grouped(reward.experience)} experience`, `+${grouped(reward.marks)} Marks`];
  if (reward.glory > 0) paid.push(`+${grouped(reward.glory)} Glory`);
  const bonuses = [
    reward.firstWin ? "first win of the day" : null,
    reward.streak >= 2 ? `${reward.streak} wins in a row` : null,
  ].filter((bonus) => bonus !== null);
  const lines = [`Rewards: ${paid.join(", ")}${bonuses.length ? ` (${bonuses.join(", ")})` : ""}.`];
  if (reward.after.level > reward.before.level)
    lines.push(`Level up! You reached level ${reward.after.level}.`);
  if (reward.drop)
    lines.push(
      reward.drop.duplicate
        ? `You received ${dropName(reward.drop)}, already owned: salvaged into ${grouped(reward.materials)} Materials.`
        : `You received ${dropName(reward.drop)}.`,
    );
  return lines;
}

/** The chat line a party member's drop adds. */
export function partyDropText(from: string, drop: Drop) {
  return `${from} received ${dropName(drop)}.`;
}
