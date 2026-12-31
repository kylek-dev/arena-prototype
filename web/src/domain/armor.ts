// The armor slots and the pieces worn in them, for the mirror (ADRs 0207,
// 0208). Looks only: no rule reads armor, and a hidden piece stays worn.
// Weapons are not armor and cannot be hidden.

export const armorSlots = [
  "head",
  "shoulders",
  "chest",
  "shirt",
  "wrists",
  "hands",
  "waist",
  "legs",
  "feet",
] as const;
export type ArmorSlot = (typeof armorSlots)[number];

export const armorSlotLabels: Record<ArmorSlot, string> = {
  head: "Head",
  shoulders: "Shoulders",
  chest: "Chest",
  shirt: "Shirt",
  wrists: "Wrists",
  hands: "Hands",
  waist: "Waist",
  legs: "Legs",
  feet: "Feet",
};

export const isArmorSlot = (value: unknown): value is ArmorSlot =>
  (armorSlots as readonly unknown[]).includes(value);

/** The slots a look hides, each once and in the slots' order. */
export const parseHiddenArmor = (value: unknown): ArmorSlot[] =>
  Array.isArray(value) ? armorSlots.filter((slot) => value.includes(slot)) : [];

interface ArmorSet {
  /** The kits it is made for (the engine's `worn_gear::SETS`). */
  kits: readonly string[];
  names: Record<ArmorSlot, string>;
}
const sets: Record<string, ArmorSet> = {
  gladiator: {
    kits: ["meshy-human-female", "meshy-human-male"],
    names: {
      head: "Pitwarden Helm",
      shoulders: "Pitwarden Shoulder Guards",
      chest: "Pitwarden Breastplate",
      shirt: "Red Leather Shirt",
      wrists: "Pitwarden Bracers",
      hands: "Pitwarden Gloves",
      waist: "Pitwarden War Belt",
      legs: "Padded Trousers",
      feet: "Pitwarden Greaves",
    },
  },
  nightblade: {
    kits: ["meshy-human-female"],
    names: {
      head: "Hushed Mask",
      shoulders: "Hushed Shoulder Guards",
      chest: "Hushed Jacket",
      shirt: "Hushed Shirt",
      wrists: "Hushed Bracers",
      hands: "Hushed Gloves",
      waist: "Hushed Belt",
      legs: "Hushed Leggings",
      feet: "Hushed Boots",
    },
  },
  sunwarden: {
    kits: ["meshy-human-female", "meshy-human-male"],
    names: {
      head: "Penitent Brow Band",
      shoulders: "Penitent Shoulder Guards",
      chest: "Penitent Mail",
      shirt: "Penitent Shirt",
      wrists: "Penitent Bracers",
      hands: "Penitent Gloves",
      waist: "Penitent Belt",
      legs: "Penitent Leggings",
      feet: "Penitent Boots",
    },
  },
  necromancer: {
    kits: ["meshy-human-female", "meshy-human-male"],
    names: {
      head: "Gravekeeper Circlet",
      shoulders: "Gravekeeper Shoulder Guards",
      chest: "Gravekeeper Coat",
      shirt: "Gravekeeper Shirt",
      wrists: "Gravekeeper Bracers",
      hands: "Gravekeeper Gloves",
      waist: "Gravekeeper Belt",
      legs: "Gravekeeper Leggings",
      feet: "Gravekeeper Boots",
    },
  },
  tidesinger: {
    kits: ["meshy-human-female", "meshy-human-male"],
    names: {
      head: "Tidewarden Circlet",
      shoulders: "Tidewarden Shoulder Guards",
      chest: "Tidewarden Mail",
      shirt: "Tidewarden Coat",
      wrists: "Tidewarden Bracers",
      hands: "Tidewarden Gloves",
      waist: "Tidewarden Belt",
      legs: "Tidewarden Leggings",
      feet: "Tidewarden Boots",
    },
  },
};

export interface ArmorPiece {
  /** Its picture's name under assets/icons/armor/. */
  icon: string;
  name: string;
}
export type WornArmor = Partial<Record<ArmorSlot, ArmorPiece>>;

/** What a body wears by the page's `?gear=` (a set, or `set-slot` for one
 * piece): armor is on trial and belongs to no account yet. */
export function wornArmor(request: string | null, kit: string): WornArmor {
  const worn: WornArmor = {};
  for (const word of (request ?? "").split(",")) {
    const [id = "", only] = word.trim().split("-");
    const set = Object.hasOwn(sets, id) ? sets[id] : undefined;
    if (!set?.kits.includes(kit)) continue;
    for (const slot of armorSlots)
      if (only === undefined || only === slot)
        worn[slot] = { icon: `${id}-${slot}`, name: set.names[slot] };
  }
  return worn;
}

const FILES = import.meta.glob("../../../assets/icons/armor/*-256.webp", {
  eager: true,
  query: "?url",
  import: "default",
}) as Record<string, string>;
export const armorIcon = (icon: string): string | undefined =>
  FILES[`../../../assets/icons/armor/${icon}-256.webp`];
/** The faint shape an empty slot shows. */
export const emptySlotIcon = (slot: ArmorSlot) => armorIcon(`gladiator-${slot}`);
