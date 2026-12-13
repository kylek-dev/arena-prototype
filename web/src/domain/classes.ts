// The class a player plays (ADR 0095, ADR 0097): the picker's groups and
// entries, the saved choice, and each class's kit, all from the generated
// class table. The server checks every choice; this only shows and sends it.

import {
  CLASSES,
  DEFAULT_CLASS,
  SPELLS,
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
 * of each in data order, then the test kit on its own. Empty groups are
 * left out, and so are test fixtures (ADR 0099): seats may play them, but
 * the picker does not offer them. */
export function classGroups(classes: readonly ClassRow[] = CLASSES): ClassGroup[] {
  const offered = classes.filter((row) => !row.fixture);
  const roster = offered.filter((row) => row.id !== TEST_CLASS);
  const groups: ClassGroup[] = ROLE_ORDER.map((role) => ({
    id: role,
    label: ROLE_LABELS[role],
    classes: roster.filter((row) => row.role === role),
  }));
  groups.push({
    id: "test",
    label: "Testing",
    classes: offered.filter((row) => row.id === TEST_CLASS),
  });
  return groups.filter((group) => group.classes.length > 0);
}

/** The name the picker shows: the data's, or "Test kit" for the test class. */
export function classLabel(row: Pick<ClassRow, "id" | "name">) {
  return row.id === TEST_CLASS ? "Test kit" : row.name;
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
 * may play that is not a test fixture (ADR 0099); the others show as "In
 * development". */
export function isSelectable(row: Pick<ClassRow, "playable" | "fixture">) {
  return row.playable && !row.fixture;
}

/** The class with data id `id`, if the table has it. */
export function classById(id: string | null | undefined, classes: readonly ClassRow[] = CLASSES) {
  return id ? classes.find((row) => row.id === id) : undefined;
}

/** The choice to start from: the saved one while it is still a class a
 * seat may play, else the default class (ADR 0095). */
export function initialClass(saved: unknown, classes: readonly ClassRow[] = CLASSES): string {
  const row = typeof saved === "string" ? classById(saved, classes) : undefined;
  return row && isSelectable(row) ? row.id : DEFAULT_CLASS;
}

/** Where the choice is kept on this device (ADR 0097). */
export const CLASS_KEY = "arena.class.v1";

/** The saved choice, checked; the default class without one. */
export function loadClassChoice(
  storage: Pick<Storage, "getItem"> | null,
  classes: readonly ClassRow[] = CLASSES,
): string {
  try {
    return initialClass(storage?.getItem(CLASS_KEY) ?? null, classes);
  } catch {
    // Storage can be unavailable (private modes).
    return DEFAULT_CLASS;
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
