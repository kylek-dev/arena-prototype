import { SPELLS as SPELL_ROWS } from "../../generated/spells.js";
import { classById, resourceLabel } from "../classes";

/** What a refused cast of `spell` lacks, by name ("Not enough Heat"): what
 * it costs or spends whole, else its class's first resource, which a spell
 * without a cost may still have to hold. */
export function missingResource(spell: string): string {
  const row = SPELL_ROWS.find((each) => each.id === spell);
  const id =
    (row && row.resource !== "None" ? row.resource : undefined) ??
    row?.spendAll?.resource ??
    classById(row?.class)?.resources[0]?.id;
  return `Not enough ${id ? resourceLabel(id) : "resource"}`;
}
