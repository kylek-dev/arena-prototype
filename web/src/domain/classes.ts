// The class a player plays (ADR 0095, ADR 0097): the picker's groups and
// entries, the saved choice, and each class's kit, all from the generated
// class table. The server checks every choice; this only shows and sends it.

import {
  CLASSES,
  DEFAULT_CLASS,
  PLAYER_DEFAULT_CLASS,
  SPELLS,
  type AttackRow,
  type ClassRow,
  type SpellKey,
} from "../generated/spells.js";

export type ClassRole = ClassRow["role"];

/** The class of effect test spells (ADR 0064), shown apart as the "Test kit". */
export const TEST_CLASS = "test";

const ROLE_LABELS: Record<ClassRole, string> = {
  melee: "Melee",
  caster: "Caster",
  healer: "Healer",
};
const ROLE_ORDER: readonly ClassRole[] = ["melee", "caster", "healer"];

/** One heading of the picker: a role's roster classes, or the test kit. */
export type ClassGroup = {
  id: ClassRole | "test";
  label: string;
  classes: readonly ClassRow[];
};

/** The picker's groups: Melee, Caster and Healer with the roster classes
 * of each in data order, then, for a custom lobby (`custom`), the classes
 * kept for custom matches (`customOnly`: the test kit) on their own. Empty
 * groups are left out, and so are test fixtures (ADR 0099): seats may play
 * them, but the picker does not offer them. Outside a custom lobby the
 * custom-only classes are left out too (slice 4.1). */
export function classGroups(classes: readonly ClassRow[] = CLASSES, custom = false): ClassGroup[] {
  const offered = classes.filter((row) => !row.fixture);
  const roster = offered.filter((row) => !row.customOnly);
  const groups: ClassGroup[] = ROLE_ORDER.map((role) => ({
    id: role,
    label: ROLE_LABELS[role],
    classes: roster.filter((row) => row.role === role),
  }));
  if (custom)
    groups.push({
      id: "test",
      label: "Testing",
      classes: offered.filter((row) => row.customOnly),
    });
  return groups.filter((group) => group.classes.length > 0);
}

/** The name the picker shows: the data's, or "Test kit" for the test class. */
export function classLabel(row: Pick<ClassRow, "id" | "name">) {
  return row.id === TEST_CLASS ? "Test kit" : row.name;
}

/** The class name a unit's frame and tooltip show for data id `id` (the
 * data's `name`, as the picker labels it), or `null` when the engine names
 * no class or the table has none by that id. */
export function unitClassName(
  id: string | null | undefined,
  classes: readonly ClassRow[] = CLASSES,
): string | null {
  const row = classById(id, classes);
  return row ? classLabel(row) : null;
}

/** A resource's name as players read it: `LifeEssence` → `Life Essence`. */
export function resourceLabel(id: string) {
  return id.replace(/([a-z])([A-Z])/g, "$1 $2");
}

/** The role and resource line: `Caster · Mana and Toxicity`. */
export function roleLine(row: Pick<ClassRow, "role" | "resources">) {
  const names = row.resources.map((resource) => resourceLabel(resource.id));
  const resources =
    names.length < 2
      ? names.join("")
      : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
  return resources ? `${ROLE_LABELS[row.role]} · ${resources}` : ROLE_LABELS[row.role];
}

/** Whether the picker lets a player choose the class: only a class a seat
 * may play that is not a test fixture (ADR 0099), and outside a custom
 * lobby (`custom` false) not one kept for custom matches either (slice
 * 4.1); the unplayable ones show as "In development". The server checks
 * the same (`CombatData::is_offered`, `is_offered_in_custom`). */
export function isSelectable(
  row: Pick<ClassRow, "playable" | "fixture" | "customOnly">,
  custom = false,
) {
  return row.playable && !row.fixture && (custom || !row.customOnly);
}

/** The class with data id `id`, if the table has it. */
export function classById(id: string | null | undefined, classes: readonly ClassRow[] = CLASSES) {
  return id ? classes.find((row) => row.id === id) : undefined;
}

/** The choice to start from: the saved one while it is still a class the
 * picker offers outside custom lobbies, else the player default (the
 * Gladiator, proposed; slice 4.1). A saved test kit, the old default, is
 * not kept: it plays in custom lobbies only. */
export function initialClass(saved: unknown, classes: readonly ClassRow[] = CLASSES): string {
  const row = typeof saved === "string" ? classById(saved, classes) : undefined;
  return row && isSelectable(row) ? row.id : PLAYER_DEFAULT_CLASS;
}

/** Where the choice is kept on this device (ADR 0097). */
export const CLASS_KEY = "arena.class.v1";

/** The saved choice, checked; the player default without one. */
export function loadClassChoice(
  storage: Pick<Storage, "getItem"> | null,
  classes: readonly ClassRow[] = CLASSES,
): string {
  try {
    return initialClass(storage?.getItem(CLASS_KEY) ?? null, classes);
  } catch {
    // Storage can be unavailable (private modes).
    return PLAYER_DEFAULT_CLASS;
  }
}

/** Keeps the choice; `false` when it could not be saved. */
export function saveClassChoice(storage: Pick<Storage, "setItem"> | null, id: string) {
  try {
    if (!storage) return false;
    storage.setItem(CLASS_KEY, id);
    return true;
  } catch {
    return false;
  }
}

/** The spells a fighter of class `id` may cast, in kit order (ADR 0095);
 * empty for a class the table does not have. */
export function kitOf(
  id: string | null | undefined,
  classes: readonly ClassRow[] = CLASSES,
): readonly SpellKey[] {
  const row = classById(id, classes);
  if (!row) return [];
  const byIndex = new Map(SPELLS.map((spell) => [spell.index, spell.id] as const));
  return row.kit.flatMap((index) => {
    const key = byIndex.get(index);
    return key ? [key] : [];
  });
}

/** The data id of the class with wire index `index`, if any. */
export function classIdOfIndex(index: unknown, classes: readonly ClassRow[] = CLASSES) {
  return Number.isInteger(index) ? classes.find((row) => row.index === index)?.id : undefined;
}

const kits = new Map<string, ReadonlySet<SpellKey>>();
/** The spells the player may cast (ADR 0097): its class's kit, from the
 * engine's report of its class; the default class's kit until one is
 * reported. The action bars and spellbook show only these. */
export function ownKit(state: { playerClass?: string } | null | undefined): ReadonlySet<SpellKey> {
  const id = state?.playerClass ?? DEFAULT_CLASS;
  let kit = kits.get(id);
  if (!kit) {
    kit = new Set(kitOf(id));
    kits.set(id, kit);
  }
  return kit;
}

// ---- The class guide (ADR 0124) ------------------------------------------

/** The classes the guide lists, in the picker's order: the classes the
 * picker shows (the roster, in development or not, and the test kit),
 * never a test fixture (ADR 0099). */
export function guideClasses(classes: readonly ClassRow[] = CLASSES): readonly ClassRow[] {
  // Every class a seat may be offered, the test kit (custom lobbies) too.
  return classGroups(classes, true).flatMap((group) => group.classes);
}

/** Whether the guide lists the class with data id `id`. */
export function hasGuide(id: string | null | undefined, classes: readonly ClassRow[] = CLASSES) {
  return !!id && guideClasses(classes).some((row) => row.id === id);
}

/** The class `step` places from `id` in the guide's order, wrapping round;
 * the first listed when `id` is not listed. */
export function stepGuideClass(
  id: string,
  step: 1 | -1,
  classes: readonly ClassRow[] = CLASSES,
): string | undefined {
  const listed = guideClasses(classes);
  if (listed.length === 0) return undefined;
  const at = listed.findIndex((row) => row.id === id);
  if (at < 0) return listed[0].id;
  return listed[(at + step + listed.length) % listed.length].id;
}

/** One part of how to play, with its heading, in the guide's order. */
export const GUIDE_STEPS = [
  { key: "opener", label: "Opener" },
  { key: "burst", label: "Burst window" },
  { key: "defensive", label: "Defensive trade" },
  { key: "reset", label: "Reset" },
] as const;

/** The lists of points, with their headings, in the guide's order. */
export const GUIDE_LISTS = [
  { key: "strengths", label: "Strengths" },
  { key: "weaknesses", label: "Weaknesses" },
  { key: "counterplay", label: "How to beat it" },
] as const;

/** What the guide says above its text about the kit it describes: a class
 * in development, or a playable class whose guide is not yet checked
 * against its kit, reads from the plan in its class file; null once
 * checked. */
export function guideNotice(row: Pick<ClassRow, "playable" | "guide">): string | null {
  if (!row.playable) return "This guide describes the planned kit.";
  if (!row.guide.checked)
    return "This guide describes the planned kit; the abilities below are what the class plays today.";
  return null;
}

/** The class whose guide tells about engine actor `actor` (ADR 0124): its
 * class from the roster, or its owner's for a summon; none for a unit
 * hidden from the reader (ADR 0112), one the roster does not have, or a
 * class the guide does not list (a test fixture). */
export function actorGuideClass(
  view: {
    roster?: readonly { actor: number; classId?: string; hidden?: boolean }[];
    summons?: readonly { actor: number; owner: number }[];
  } | null,
  actor: number,
  classes: readonly ClassRow[] = CLASSES,
): string | null {
  const owner = view?.summons?.find((unit) => unit.actor === actor)?.owner ?? actor;
  const unit = view?.roster?.find((entry) => entry.actor === owner);
  if (!unit || unit.hidden || !hasGuide(unit.classId, classes)) return null;
  return unit.classId ?? null;
}

// ---- The attack input (ADR 0125) ------------------------------------------

/** What class `id`'s attack input does: its weapon swings, or a basic
 * spell is cast; `null` for a class whose data does not say. */
export function attackOf(
  id: string | null | undefined,
  classes: readonly ClassRow[] = CLASSES,
): AttackRow | null {
  return classById(id, classes)?.attack ?? null;
}

/** The basic spell the action bar's attack slot holds: the default
 * class's (Pulse). For a class with a weapon that slot is its weapon
 * attack instead. */
export function attackSpell(classes: readonly ClassRow[] = CLASSES): SpellKey | null {
  const attack = attackOf(DEFAULT_CLASS, classes);
  return attack && "spell" in attack ? attack.spell : null;
}

/** Whether the player's attack input swings a weapon (ADR 0125): its
 * class's, from the engine's report; the default class's until one is
 * reported. */
export function attacksWithWeapon(
  state: { playerClass?: string } | null | undefined,
  classes: readonly ClassRow[] = CLASSES,
): boolean {
  const attack = attackOf(state?.playerClass ?? DEFAULT_CLASS, classes);
  return !!attack && "weapon" in attack;
}

/** The painted icon id of the player's weapon attack (`attack.icon_id`),
 * if its class names one; `null` otherwise or for a caster. */
export function weaponAttackIcon(
  state: { playerClass?: string } | null | undefined,
  classes: readonly ClassRow[] = CLASSES,
): string | null {
  const attack = attackOf(state?.playerClass ?? DEFAULT_CLASS, classes);
  return attack && "weapon" in attack ? (attack.icon ?? null) : null;
}

/** Whether a slot holding `ability` is the player's weapon attack: the
 * attack slot (holding the basic spell) of a class with a weapon. */
export function isWeaponAttackSlot(
  state: { playerClass?: string } | null | undefined,
  ability: string | null | undefined,
  classes: readonly ClassRow[] = CLASSES,
): boolean {
  return !!ability && ability === attackSpell(classes) && attacksWithWeapon(state, classes);
}
