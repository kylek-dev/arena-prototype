// Character customization (ADR 0040). The build writes a manifest of kits
// (one per body); this module turns the player's choices into the render spec
// the engine applies: visible part nodes, material tints/textures, a morph.
// Presentation only: nothing here affects combat.

import { parseHiddenArmor, type ArmorSlot } from "./armor";
import { palette, type PaletteId } from "./palette";

export interface KitOption {
  id: string;
  label: string;
  nodes: string[];
  /** Body regions the piece hides (outfit pieces only). */
  covers?: string[];
  /** Morph target weights the option sets on the kit's `morphNodes` (face presets). */
  weights?: number[];
  /** Retired options whose wearers get this one (ADR 0188). */
  replaces?: string[];
}
export interface MaterialVariant {
  id: string;
  label: string;
  texture: string | null;
}
export interface KitMaterial {
  tint?: "skin" | "hair" | "brows" | "facialHair" | "eyes";
  variants?: MaterialVariant[];
  /** Another material whose chosen variant this one's follows, by id (the undead head's skin follows the body's). */
  follows?: string;
}
export interface Kit {
  id: string;
  ancestry: string;
  body: string;
  path: string;
  /** Its rest body's lowest sole and bare crown as built (m); the engine scales it to its
   * race and sex's height (`[body.heights]` in assets/data/visuals/shared.toml). */
  sole: number;
  top: number;
  license: string;
  regions: string[];
  groups: Record<string, KitOption[]>;
  materials: Record<string, KitMaterial>;
  morph: string | null;
  /** Nodes that carry the face presets' morph targets. */
  morphNodes?: string[];
  /** Which target of a morph node each of an option's `weights` sets (ADR 0184); a node not named has them first, in order. */
  faceTargets?: Record<string, number[]>;
  /** The morph target that folds the ears flat under a helmet (ADR 0129): set to 1 while the head slot is worn. */
  earFold?: { node: string; target: number };
  /** The body's muscle (ADR 0181): the morph target of each node it shapes. A kit without it has no slider. */
  build?: { label: string; nodes: Record<string, number> };
  eyes: string;
}

export type Rgb = readonly [number, number, number];
export interface Swatch {
  id: string;
  label: string;
  /** The on-screen colour, from the closed palette (docs/palette.json). */
  color: PaletteId;
  /** sRGB multiplier over the source atlas that lands on `color`. */
  rgb: Rgb;
}

/** sRGB channels (0..1) of a palette swatch. */
export function srgb(id: PaletteId): Rgb {
  const hex = palette[id];
  return [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16) / 255) as unknown as Rgb;
}

/** The swatches a kit's colour offers, in the order the customizer shows them. */
export interface ColorSet {
  options: Swatch[];
  /** Ids this set does not offer (retired, or another body's), and the nearest it does. */
  aliases: Record<string, string>;
}

/** The swatch a saved colour id shows in a set; `undefined` for an id nobody knows. */
export const swatchOf = (set: ColorSet, id: string): Swatch | undefined =>
  set.options.find((s) => s.id === id) ?? set.options.find((s) => s.id === set.aliases[id]);

// Average sRGB colour of each tintable atlas over the surface that shows it
// (measured on the kits, ADR 0181). A swatch's tint is its palette colour
// divided by the atlas, so the tinted atlas reads as that palette colour and
// the customizer can show the swatch itself.
export const skinAtlas: Rgb = [0.86, 0.62, 0.48];
export const hairAtlas: Rgb = [0.8, 0.8, 0.78];
/** Average of the grey iris texture of kits whose eye colour is a tint. */
export const irisAtlas: Rgb = [0.59, 0.59, 0.59];
const toLinear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const toSrgb = (c: number) => (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055);
// The engine multiplies in linear light, so the division is done there: divided
// as sRGB, the dark shades came out darker than their swatches.
const tone =
  (atlas: Rgb) =>
  (id: string, label: string, color: PaletteId): Swatch => ({
    id,
    label,
    color,
    rgb: srgb(color).map(
      (c, i) => Math.round(toSrgb(toLinear(c) / toLinear(atlas[i])) * 1000) / 1000,
    ) as unknown as Rgb,
  });
// As every tint was made until ADR 0181 (sRGB division, two decimals), for the
// colours that must come out exactly as they did then.
const toneAsBefore =
  (atlas: Rgb) =>
  (id: string, label: string, color: PaletteId): Swatch => ({
    id,
    label,
    color,
    rgb: srgb(color).map((c, i) => Math.round((c / atlas[i]) * 100) / 100) as unknown as Rgb,
  });
const skin = tone(skinAtlas);
const keptSkin = toneAsBefore(skinAtlas);
const hair = tone(hairAtlas);
const iris = tone(irisAtlas);

// Fair to deep. The first three are the tones of before ADR 0181, unchanged, as the user prefers them.
export const skinTones: Swatch[] = [
  keptSkin("porcelain", "Porcelain", "skin-porcelain"),
  keptSkin("fair", "Fair", "skin-fair"),
  keptSkin("natural", "Natural", "skin-natural"),
  skin("tan", "Tan", "skin-tan"),
  skin("bronze", "Bronze", "skin-bronze"),
  skin("brown", "Brown", "skin-brown"),
  skin("mahogany", "Mahogany", "skin-mahogany"),
  skin("deep", "Deep", "skin-deep"),
  skin("ebony", "Ebony", "skin-ebony"),
];
export const skinSet: ColorSet = {
  options: skinTones,
  // Tones no longer offered, and the nearest that is.
  aliases: { olive: "tan", honey: "natural", ivory: "natural" },
};

// The human hair atlases are near-white greys meant to be tinted: blacks and
// browns, reds, blondes, then greys to white. An unknown id shows the untinted
// atlas.
export const hairColors: Swatch[] = [
  hair("black", "Black", "hair-black"),
  hair("espresso", "Darkest brown", "hair-espresso"),
  hair("dark-brown", "Dark brown", "hair-dark-brown"),
  hair("brown", "Brown", "hair-brown"),
  hair("light-brown", "Light brown", "hair-light-brown"),
  hair("chestnut", "Chestnut", "hair-chestnut"),
  hair("auburn", "Auburn", "hair-auburn"),
  hair("ginger", "Ginger", "hair-ginger"),
  hair("strawberry", "Strawberry blonde", "hair-strawberry"),
  hair("dark-blonde", "Dark blonde", "hair-dark-blonde"),
  hair("blonde", "Blonde", "hair-blonde"),
  hair("light-blonde", "Light blonde", "hair-light-blonde"),
  hair("platinum", "Platinum", "hair-platinum"),
  hair("dark-grey", "Dark gray", "hair-dark-grey"),
  hair("grey", "Gray", "hair-grey"),
  hair("silver", "Silver", "hair-silver"),
  hair("white", "White", "hair-white"),
];
const naturalHair: ColorSet = {
  options: hairColors,
  // The fantasy shades humans had until ADR 0181, and an even older "natural".
  aliases: {
    crimson: "auburn",
    violet: "dark-grey",
    azure: "grey",
    emerald: "grey",
    natural: "silver",
  },
};

// The undead keep the hair of before ADR 0181 to the last digit: its shades, its
// fantasy colours and its sRGB division by the atlas average of that time.
const grave = toneAsBefore([0.78, 0.78, 0.76]);
export const graveHairColors: Swatch[] = [
  grave("black", "Black", "grave-hair-black"),
  grave("dark-brown", "Dark brown", "grave-hair-dark-brown"),
  grave("brown", "Brown", "grave-hair-brown"),
  grave("chestnut", "Chestnut", "grave-hair-chestnut"),
  grave("auburn", "Auburn", "grave-hair-auburn"),
  grave("ginger", "Ginger", "grave-hair-ginger"),
  grave("strawberry", "Strawberry blonde", "grave-hair-strawberry"),
  grave("blonde", "Blonde", "grave-hair-blonde"),
  grave("platinum", "Platinum", "grave-hair-platinum"),
  grave("grey", "Gray", "grave-hair-grey"),
  grave("white", "White", "grave-hair-white"),
  grave("crimson", "Crimson", "ember-3"),
  grave("violet", "Violet", "arcane-4"),
  grave("azure", "Azure", "sky-4"),
  grave("emerald", "Emerald", "leaf-4"),
];
const graveHair: ColorSet = {
  options: graveHairColors,
  // A living body's shades, on a character turned undead.
  aliases: {
    espresso: "dark-brown",
    "light-brown": "brown",
    "dark-blonde": "blonde",
    "light-blonde": "blonde",
    "dark-grey": "grey",
    silver: "grey",
  },
};

/** The hair, brow and beard colours of a kit. */
export const hairSet = (kit: Kit): ColorSet =>
  kit.ancestry === "undead" ? graveHair : naturalHair;

// Eye colours for kits whose iris is tinted; the ids match the eye texture
// variants of the other kits, so one saved choice works on every kit. Dull:
// brighter swatches made the eyes glow in game.
export const eyeColors: Swatch[] = [
  iris("dark-brown", "Dark brown", "eye-dark-brown"),
  iris("brown", "Brown", "eye-brown"),
  iris("amber", "Amber brown", "eye-amber"),
  iris("hazel", "Hazel", "eye-hazel"),
  iris("green", "Green", "eye-green"),
  iris("blue", "Blue", "eye-blue"),
  iris("light-blue", "Light blue", "eye-light-blue"),
  iris("grey", "Gray", "eye-grey"),
];
export const eyeSet: ColorSet = { options: eyeColors, aliases: { violet: "blue" } };

// Equipment slots a kit may offer. "torso", "arms", "legs" and "feet" are the
// outfit pieces of the Quaternius kits; the rest are the armour slots of ADR 0053.
export const outfitSlots = [
  "head",
  "shoulders",
  "back",
  "chest",
  "torso",
  "shirt",
  "tabard",
  "arms",
  "bracers",
  "gloves",
  "belt",
  "legs",
  "pants",
  "feet",
  "boots",
] as const;
export const featureGroups = ["face", "hair", "brows", "beard", "horns"] as const;
export type Group = (typeof outfitSlots)[number] | (typeof featureGroups)[number];
export const groupLabels: Record<Group, string> = {
  face: "Face",
  hair: "Hairstyle",
  brows: "Eyebrows",
  beard: "Facial hair",
  horns: "Horns",
  head: "Head",
  shoulders: "Shoulders",
  back: "Back",
  chest: "Chest",
  torso: "Torso",
  shirt: "Shirt",
  tabard: "Tabard",
  arms: "Arms & hands",
  bracers: "Bracers",
  gloves: "Gloves",
  belt: "Belt",
  legs: "Legs",
  pants: "Pants",
  feet: "Feet",
  boots: "Boots",
};

export interface Appearance {
  version: 1;
  body: string;
  ancestry: string;
  groups: Partial<Record<Group, string>>;
  skinTone: string;
  hairColor: string;
  /** Beard and stubble colour; follows the hair colour until chosen separately. */
  facialHairColor: string;
  /** Eyebrow colour (ADR 0181); follows the hair colour until chosen separately. */
  browColor: string;
  eyes: string;
  /** Chosen texture variant per kit material slot. */
  variants: Record<string, string>;
  /** Race "Size" morph, 0..1. */
  build: number;
  /** Muscle in percent, a whole number 0..100 (ADR 0181): 0 is the body as built. */
  muscle: number;
  /** Armor slots whose piece is worn but not seen (ADR 0207). Kept on this device: nobody else sees armor yet, so a relayed look has none. */
  hiddenArmor?: readonly ArmorSlot[];
}

// The finished human male (ADR 0053) with its swept-back hair. The outfit ids
// are the Quaternius kits'; a kit without them shows none.
export const defaultAppearance: Appearance = {
  version: 1,
  body: "male",
  ancestry: "human",
  groups: {
    hair: "Hair_SweptBack",
    brows: "Brows_Natural",
    beard: "none",
    horns: "none",
    head: "none",
    shoulders: "Ranger",
    torso: "Ranger",
    arms: "Ranger",
    legs: "Ranger",
    feet: "Ranger",
  },
  skinTone: "natural",
  hairColor: "auburn",
  facialHairColor: "auburn",
  browColor: "auburn",
  eyes: "brown",
  variants: {},
  build: 0,
  muscle: 0,
  hiddenArmor: [],
};

/** Muscle as a look holds it: whole and within its range; 0 for anything that is no number. */
export const boundedMuscle = (value: unknown) =>
  typeof value === "number" && Number.isFinite(value)
    ? Math.min(100, Math.max(0, Math.round(value)))
    : 0;

const isGroup = (key: string): key is Group =>
  (outfitSlots as readonly string[]).includes(key) ||
  (featureGroups as readonly string[]).includes(key);

export function parseAppearance(value: unknown): Appearance | null {
  if (!value || typeof value !== "object") return null;
  const v = value as Record<string, unknown>;
  const text = (x: unknown) => typeof x === "string" && x.length > 0 && x.length < 64;
  if (
    v.version !== 1 ||
    !text(v.body) ||
    !text(v.ancestry) ||
    !text(v.skinTone) ||
    !text(v.hairColor) ||
    !text(v.eyes) ||
    typeof v.build !== "number" ||
    !Number.isFinite(v.build) ||
    !v.groups ||
    typeof v.groups !== "object" ||
    !v.variants ||
    typeof v.variants !== "object"
  )
    return null;
  const groups: Appearance["groups"] = {};
  for (const [key, choice] of Object.entries(v.groups as Record<string, unknown>))
    if (isGroup(key) && text(choice)) groups[key] = choice as string;
  const variants: Record<string, string> = {};
  for (const [key, choice] of Object.entries(v.variants as Record<string, unknown>))
    if (text(key) && text(choice)) variants[key] = choice as string;
  return {
    version: 1,
    body: v.body as string,
    ancestry: v.ancestry as string,
    groups,
    skinTone: v.skinTone as string,
    hairColor: v.hairColor as string,
    // Looks saved or sent before facial hair had its own colour use the hair colour.
    facialHairColor: (text(v.facialHairColor) ? v.facialHairColor : v.hairColor) as string,
    // Likewise the brows, which wore the hair colour until ADR 0181.
    browColor: (text(v.browColor) ? v.browColor : v.hairColor) as string,
    eyes: v.eyes as string,
    variants,
    build: Math.min(1, Math.max(0, v.build)),
    muscle: boundedMuscle(v.muscle),
    hiddenArmor: parseHiddenArmor(v.hiddenArmor),
  };
}

export function selectKit(kits: Kit[], appearance: Appearance): Kit | undefined {
  return (
    kits.find((k) => k.ancestry === appearance.ancestry && k.body === appearance.body) ??
    kits.find((k) => k.ancestry === "human" && k.body === appearance.body) ??
    kits[0]
  );
}

/**
 * The chosen option in a group. A look naming a retired option gets the one that replaced it. A look
 * naming no option, or one this kit lacks (such as another
 * body's hairstyle), gets the kit's default: the default look's option where the kit has it, else
 * for hair the kit's first style (so a female look does not start bald on the male's swept-back
 * hair), then "none", then the group's first option.
 */
export function chosen(kit: Kit, appearance: Appearance, group: Group): KitOption | undefined {
  const options = kit.groups[group];
  if (!options?.length) return undefined;
  const find = (id: string | undefined) =>
    id === undefined
      ? undefined
      : (options.find((o) => o.id === id) ?? options.find((o) => o.replaces?.includes(id)));
  return (
    find(appearance.groups[group]) ??
    find(defaultAppearance.groups[group]) ??
    (group === "hair" ? options.find((o) => o.id !== "none") : undefined) ??
    find("none") ??
    options[0]
  );
}

export function chosenVariant(kit: Kit, appearance: Appearance, material: string) {
  const variants = kit.materials[material]?.variants;
  if (!variants?.length) return undefined;
  const wanted = material === "Eyes" ? appearance.eyes : appearance.variants[material];
  const fallback = material === "Eyes" ? kit.eyes : undefined;
  return (
    variants.find((v) => v.id === wanted) ?? variants.find((v) => v.id === fallback) ?? variants[0]
  );
}

const untinted: Rgb = [1, 1, 1];

function tintOf(kit: Kit, material: KitMaterial, look: Appearance): Rgb {
  const hairs = hairSet(kit);
  switch (material.tint) {
    case "skin":
      return (swatchOf(skinSet, look.skinTone) ?? swatchOf(skinSet, "natural"))?.rgb ?? untinted;
    case "hair":
      return swatchOf(hairs, look.hairColor)?.rgb ?? untinted;
    case "brows":
      return swatchOf(hairs, look.browColor)?.rgb ?? untinted;
    case "facialHair":
      return swatchOf(hairs, look.facialHairColor)?.rgb ?? untinted;
    case "eyes":
      return (swatchOf(eyeSet, look.eyes) ?? swatchOf(eyeSet, kit.eyes))?.rgb ?? untinted;
    default:
      return untinted;
  }
}

export interface RenderSpec {
  kit: { id: string; path: string; sole: number; top: number; ancestry: string; body: string };
  parts: [string, boolean][];
  materials: { name: string; tint: Rgb; texture: string | null }[];
  morph: { node: string; weight: number } | null;
  /** Morph target weights per node (face presets); empty when the kit has none. */
  morphs: { node: string; weights: number[] }[];
  /** Single morph targets set beside those (the muscle): the node's others are left alone. */
  shapes: { node: string; target: number; weight: number }[];
  hidden_gear: readonly ArmorSlot[];
}

export function renderSpec(kit: Kit, appearance: Appearance): RenderSpec {
  const shown = new Set<string>();
  const covered = new Set<string>();
  const all = new Set<string>(kit.regions);
  for (const [group, options] of Object.entries(kit.groups)) {
    for (const option of options) for (const node of option.nodes) all.add(node);
    if (!isGroup(group)) continue;
    const option = chosen(kit, appearance, group);
    for (const node of option?.nodes ?? []) shown.add(node);
    for (const region of option?.covers ?? []) covered.add(region);
  }
  // A hood or helmet is drawn over the head; hair would poke through it, and the ears fold flat under it.
  const headWorn = !!kit.groups.head && chosen(kit, appearance, "head")?.id !== "none";
  if (headWorn)
    for (const option of kit.groups.hair ?? []) for (const node of option.nodes) shown.delete(node);
  for (const region of kit.regions) if (!covered.has(region)) shown.add(region);
  const materials = Object.entries(kit.materials).map(([name, material]) => ({
    name,
    tint: tintOf(kit, material, appearance),
    texture: material.follows
      ? (material.variants?.find(
          (v) => v.id === chosenVariant(kit, appearance, material.follows!)?.id,
        )?.texture ?? null)
      : (chosenVariant(kit, appearance, name)?.texture ?? null),
  }));
  return {
    kit: {
      id: kit.id,
      path: kit.path,
      sole: kit.sole,
      top: kit.top,
      ancestry: kit.ancestry,
      body: kit.body,
    },
    parts: [...all].sort().map((node) => [node, shown.has(node)]),
    materials,
    morph: kit.morph ? { node: kit.morph, weight: appearance.build } : null,
    morphs: morphWeights(kit, appearance, headWorn),
    shapes: muscleTargets(kit).map(([node, target]) => ({
      node,
      target,
      weight: boundedMuscle(appearance.muscle) / 100,
    })),
    hidden_gear: appearance.hiddenArmor ?? [],
  };
}

/** The most nodes a kit's muscle may shape, and targets a node may have (the engine's `MAX_SHAPES`, `MAX_TARGETS`). */
const MAX_SHAPES = 64;
const MAX_TARGETS = 256;

/** The nodes a kit's muscle shapes, each with its morph target; none for a kit without (or a malformed entry). */
export function muscleTargets(kit: Kit): [string, number][] {
  const nodes = kit.build?.nodes;
  if (!nodes || typeof nodes !== "object") return [];
  return Object.entries(nodes)
    .filter(([, target]) => Number.isInteger(target) && target >= 0 && target < MAX_TARGETS)
    .slice(0, MAX_SHAPES);
}

/** A kit whose skin takes the shared skin tones (the undead's complexions are textures instead). */
export const tintsSkin = (kit: Kit) =>
  Object.values(kit.materials).some((material) => material.tint === "skin");

/** A kit's tinted iris means its eye colours are the shared swatches, not textures. */
export const tintsEyes = (kit: Kit) =>
  Object.values(kit.materials).some((material) => material.tint === "eyes");

/** The face preset's weights on every morph node, and the ear fold (on while a head piece is worn). */
function morphWeights(kit: Kit, appearance: Appearance, headWorn: boolean) {
  const weights = chosen(kit, appearance, "face")?.weights;
  const morphs: RenderSpec["morphs"] = [];
  if (kit.morphNodes?.length && weights?.every((w) => Number.isFinite(w))) {
    const bounded = weights.slice(0, 16).map((w) => Math.min(1, Math.max(0, w)));
    for (const node of kit.morphNodes) {
      const targets = kit.faceTargets?.[node];
      if (!Array.isArray(targets)) {
        morphs.push({ node, weights: [...bounded] });
        continue;
      }
      const placed: number[] = [];
      targets.slice(0, bounded.length).forEach((target, nth) => {
        if (!Number.isInteger(target) || target < 0 || target >= 16) return;
        while (placed.length <= target) placed.push(0);
        placed[target] = bounded[nth];
      });
      morphs.push({ node, weights: placed });
    }
  }
  const fold = kit.earFold;
  if (!fold || typeof fold.node !== "string" || !Number.isInteger(fold.target)) return morphs;
  if (fold.target < 0 || fold.target >= 16) return morphs;
  let entry = morphs.find((m) => m.node === fold.node);
  if (!entry) morphs.push((entry = { node: fold.node, weights: [] }));
  while (entry.weights.length <= fold.target) entry.weights.push(0);
  entry.weights[fold.target] = headWorn ? 1 : 0;
  return morphs;
}

export function parseKits(value: unknown): Kit[] {
  if (!Array.isArray(value)) return [];
  return value.filter(
    (k): k is Kit =>
      !!k &&
      typeof k === "object" &&
      typeof k.id === "string" &&
      typeof k.path === "string" &&
      typeof k.ancestry === "string" &&
      typeof k.body === "string" &&
      Number.isFinite(k.sole) &&
      Number.isFinite(k.top) &&
      Array.isArray(k.regions) &&
      !!k.groups &&
      typeof k.groups === "object" &&
      !!k.materials &&
      typeof k.materials === "object",
  );
}

const pick = <T>(list: readonly T[], random: () => number) =>
  list[Math.floor(random() * list.length) % list.length];

/** A random but coherent look within the installed kits. */
export function randomAppearance(kits: Kit[], random = Math.random): Appearance {
  const kit = pick(kits, random);
  const groups: Appearance["groups"] = {};
  for (const [group, options] of Object.entries(kit.groups))
    if (isGroup(group)) groups[group] = pick(options, random).id;
  // Mostly dressed: an outfit set is chosen as a whole, hood rarely.
  const outfits = (kit.groups.torso ?? []).filter((o) => o.id !== "none").map((o) => o.id);
  if (outfits.length) {
    const outfit = pick(outfits, random);
    for (const slot of outfitSlots)
      if (kit.groups[slot]?.some((o) => o.id === outfit))
        groups[slot] = slot === "head" && random() > 0.2 ? "none" : outfit;
  }
  const variants: Record<string, string> = {};
  for (const [name, material] of Object.entries(kit.materials))
    if (material.variants?.length && name !== "Eyes")
      variants[name] = pick(material.variants, random).id;
  return {
    version: 1,
    body: kit.body,
    ancestry: kit.ancestry,
    groups,
    skinTone: pick(skinTones, random).id,
    ...randomHair(kit, random),
    eyes: pick(
      tintsEyes(kit)
        ? eyeColors.map((c) => c.id)
        : (kit.materials.Eyes?.variants?.map((v) => v.id) ?? [kit.eyes]),
      random,
    ),
    variants,
    build: kit.morph ? Math.round(random() * 10) / 10 : 0,
    muscle: muscleTargets(kit).length ? Math.round(random() * 20) * 5 : 0,
    hiddenArmor: [],
  };
}

// A natural shade (the undead's fantasy ones come last); brows and beard match the hair.
function randomHair(kit: Kit, random: () => number) {
  const shades = kit.ancestry === "undead" ? graveHairColors.slice(0, 11) : hairColors;
  const hairColor = pick(shades, random).id;
  return { hairColor, facialHairColor: hairColor, browColor: hairColor };
}

/** Deterministic PRNG (mulberry32) for stable, distinct practice opponent looks. */
function seededRandom(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Coherent, varied looks for non-player practice slots (`1..=5`). */
export function practiceAppearances(kits: Kit[], count = 5, seed = 0x51a7_2026): Appearance[] {
  if (!kits.length) return [];
  const random = seededRandom(seed);
  return Array.from({ length: count }, () => randomAppearance(kits, random));
}

/** A match's looks relay has one look per seat (2, 4 or 6); a hub world's
 * (ADR 0057) one per engine actor, up to 64. */
const validRosterCount = (count: number) =>
  [2, 4, 6].includes(count) || (count >= 1 && count <= 64);

/** Parses `onAppearances` relayed from Rust (`null` when not in a network match,
 * otherwise an even-length `2 | 4 | 6` array of validated looks or `null` fallbacks). */
export function parseNetworkAppearances(raw: unknown): (Appearance | null)[] | null {
  if (raw === null || raw === undefined) return null;
  if (!Array.isArray(raw) || !validRosterCount(raw.length)) return null;
  return raw.map((entry) => parseAppearance(entry));
}

/** Resolves render specs for every fighter slot (`0..6`) against the local kit catalog.
 * Unknown kits, parts, colors, or variants safely fall back to catalog defaults.
 * With `ownLookLive` (a hub world, ADR 0057 amended 2026-12-17) the player's
 * own fighter, local actor 0 of a relay, shows `localLook` as it changes
 * rather than waiting for the server's relay; a match shows the look each
 * seat locked on joining. */
export function resolveRosterSpecs(
  kits: Kit[],
  localLook: Appearance,
  practiceLooks: readonly Appearance[],
  remoteLooks: readonly (Appearance | null)[] | null,
  ownLookLive = false,
): RenderSpec[] {
  if (!kits.length) return [];
  const resolveOne = (look: Appearance): RenderSpec | null => {
    const kit = selectKit(kits, look);
    return kit ? renderSpec(kit, look) : null;
  };
  if (remoteLooks !== null) {
    return remoteLooks
      .map((look, actor) => (ownLookLive && actor === 0 ? localLook : look))
      .map((look) => resolveOne(look ?? defaultAppearance))
      .filter((spec): spec is RenderSpec => spec !== null);
  }
  const specs: RenderSpec[] = [];
  const own = resolveOne(localLook);
  if (own) specs.push(own);
  for (let i = 0; i < 5; i += 1) {
    const spec = resolveOne(practiceLooks[i] ?? defaultAppearance);
    if (spec) specs.push(spec);
  }
  return specs;
}
