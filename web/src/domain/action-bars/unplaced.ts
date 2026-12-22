import type { SpellKey } from "../casting";
import { SPELLS } from "../../generated/spells.js";
import { parseRite } from "../rites/language";
import type { SavedRite } from "../rites/types";
import type { Bar } from "./model";

const ROWS = new Map(SPELLS.map((row) => [row.id as SpellKey, row]));

/** `spell` as `kit` has it: a spell named as one of the kit's (two classes
 * may share a name, and the parser takes the first in data order) is the
 * kit's; else `spell` itself (as `kitSpell` in runtime/rites.ts). */
function inKit(kit: ReadonlySet<SpellKey>, spell: SpellKey): SpellKey {
  if (kit.has(spell)) return spell;
  const name = ROWS.get(spell)?.name.toLowerCase();
  for (const own of kit) if (ROWS.get(own)?.name.toLowerCase() === name) return own;
  return spell;
}

/** The spells of `kit` that can be cast (never a passive) and that no slot
 * of `bars` holds, directly or through a rite: a slot holding a rite
 * places every spell its text names on a line that parses (cast lines and
 * each step of a sequence). A weapon attack slot holds its class's basic
 * spell, so it counts as that spell. */
export function unplacedSpells(
  bars: readonly Bar[],
  rites: readonly SavedRite[],
  kit: ReadonlySet<SpellKey>,
): Set<SpellKey> {
  const placed = new Set<SpellKey>();
  const texts = new Map(rites.map((rite) => [rite.id, rite.text]));
  for (const bar of bars) {
    for (const slot of bar.slots) {
      if (slot.ability) placed.add(slot.ability);
      const text = slot.rite ? texts.get(slot.rite) : undefined;
      if (text === undefined) continue;
      for (const line of parseRite(text).lines) {
        const steps = line.kind === "cast" ? [line.step] : line.steps;
        for (const step of steps) placed.add(inKit(kit, step.spell));
      }
    }
  }
  const out = new Set<SpellKey>();
  for (const spell of kit) if (!ROWS.get(spell)?.passive && !placed.has(spell)) out.add(spell);
  return out;
}
