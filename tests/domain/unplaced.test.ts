import { describe, expect, it } from "vitest";
import type { SpellKey } from "../../web/src/domain/casting";
import { type Bar, newBar } from "../../web/src/domain/action-bars/model";
import { unplacedSpells } from "../../web/src/domain/action-bars/unplaced";
import { ownKit } from "../../web/src/domain/classes";
import { initial } from "../../web/src/domain/preferences/schema";
import { parseRite } from "../../web/src/domain/rites/language";
import type { SavedRite } from "../../web/src/domain/rites/types";

const KIT = new Set<SpellKey>(["pulse", "rift_bolt", "quell", "mend", "clout"] as SpellKey[]);

/** One bar whose first slots hold `abilities` and the rest nothing. */
function bar(abilities: (SpellKey | null)[], rites: Record<number, string> = {}): Bar {
  const out = newBar("bar-test");
  out.slots = out.slots.map((slot, index) => ({
    ...slot,
    ability: abilities[index] ?? null,
    ...(rites[index] ? { rite: rites[index], ability: null } : {}),
  }));
  return out;
}

const rite = (id: string, text: string): SavedRite => ({ id, name: id, text });
const sorted = (set: Set<SpellKey>) => [...set].sort();

describe("unplaced spells", () => {
  it("counts a spell a slot holds directly", () => {
    expect(sorted(unplacedSpells([bar(["pulse", "mend"])], [], KIT))).toEqual([
      "clout",
      "quell",
      "rift_bolt",
    ]);
  });

  it("counts a spell a rite's cast line names", () => {
    const rites = [rite("rite-a", "cast Quell at focus\ncast Clout when focus exists")];
    const result = unplacedSpells([bar([], { 0: "rite-a" })], rites, KIT);
    expect(sorted(result)).toEqual(["mend", "pulse", "rift_bolt"]);
  });

  it("counts every step of a rite's sequence", () => {
    const rites = [rite("rite-a", "sequence Pulse, Rift Bolt at target, Mend at me")];
    const result = unplacedSpells([bar([], { 0: "rite-a" })], rites, KIT);
    expect(sorted(result)).toEqual(["clout", "quell"]);
  });

  it("counts the lines that parse in a rite with errors", () => {
    const rites = [rite("rite-a", "cast Nonsense Spell\ncast Mend\nsequence Pulse,")];
    expect(parseRite(rites[0].text).errors.length).toBeGreaterThan(0);
    const result = unplacedSpells([bar([], { 0: "rite-a" })], rites, KIT);
    expect(result.has("mend" as SpellKey)).toBe(false);
    expect(result.has("quell" as SpellKey)).toBe(true);
  });

  it("does not count a rite no slot holds", () => {
    const rites = [rite("rite-a", "cast Quell"), rite("rite-b", "cast Mend")];
    const result = unplacedSpells([bar([], { 0: "rite-b" })], rites, KIT);
    expect(result.has("quell" as SpellKey)).toBe(true);
    expect(result.has("mend" as SpellKey)).toBe(false);
  });

  it("does not count a slot naming a rite that no longer exists", () => {
    expect(unplacedSpells([bar([], { 0: "rite-gone" })], [], KIT).size).toBe(KIT.size);
  });

  it("reads a shared name in a rite as the kit's own spell", () => {
    // Two classes have a Rift Bolt; the parser takes the first in data order.
    const kit = ownKit({ playerClass: "riftcaller" });
    expect(kit.has("riftcaller_rift_bolt" as SpellKey)).toBe(true);
    const result = unplacedSpells(
      [bar([], { 0: "rite-a" })],
      [rite("rite-a", "cast Rift Bolt")],
      kit,
    );
    expect(result.has("riftcaller_rift_bolt" as SpellKey)).toBe(false);
  });

  it("never lists a passive", () => {
    const kit = new Set<SpellKey>(["pulse", "brimming"] as SpellKey[]);
    expect(sorted(unplacedSpells([], [], kit))).toEqual(["pulse"]);
  });

  it("reads only the bars it is given, not other classes' saved bars", () => {
    const config = structuredClone(initial().profiles[0].config);
    config.bars = [bar(["pulse"])];
    config.classBars = { other: { bars: [bar(["quell", "mend", "clout"])], slots: {} } };
    expect(sorted(unplacedSpells(config.bars, config.rites, KIT))).toEqual([
      "clout",
      "mend",
      "quell",
      "rift_bolt",
    ]);
  });
});
