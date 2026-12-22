import { describe, expect, it } from "vitest";
import type { SpellRow } from "../../web/src/generated/spells";
import {
  advance,
  chooseLine,
  currentStep,
  describeUnit,
  parseRite,
  RITE_GUIDE,
  recordPress,
} from "../../web/src/domain/rites/language";
import {
  MAX_RITE_LINES,
  MAX_RITE_TEXT,
  MAX_SEQUENCE_STEPS,
  type ParsedRite,
  RITE_UNITS,
  type RiteLine,
  type RiteUnit,
} from "../../web/src/domain/rites/types";

function ok(text: string): RiteLine[] {
  const parsed = parseRite(text);
  expect(parsed.errors).toEqual([]);
  return parsed.lines;
}

function one(text: string): RiteLine {
  const lines = ok(text);
  expect(lines).toHaveLength(1);
  return lines[0];
}

function errorsOf(text: string, spells?: readonly SpellRow[]) {
  return parseRite(text, spells).errors;
}

describe("rite language: cast", () => {
  it("reads a plain cast", () => {
    expect(one("cast Vein Hook")).toEqual({
      kind: "cast",
      step: { spell: "vein_hook", unit: null },
      when: [],
      line: 1,
    });
  });

  it("is case-insensitive and ignores apostrophes, hyphens and extra spaces", () => {
    expect(one("CAST   vein   HOOK").kind).toBe("cast");
    const guard = one("cast champions guard at me");
    expect(guard.kind === "cast" && guard.step).toEqual({
      spell: "champions_guard",
      unit: "self",
    });
    const pleaser = one("Cast crowd pleaser");
    expect(pleaser.kind === "cast" && pleaser.step.spell).toBe("crowd_pleaser");
    const straight = one("cast Champion's Guard");
    expect(straight.kind === "cast" && straight.step.spell).toBe("champions_guard");
  });

  it("reads a unit and conditions", () => {
    expect(one("cast Shoulder the Wound at focus when focus exists")).toEqual({
      kind: "cast",
      step: { spell: "shoulder_the_wound", unit: "focus" },
      when: [{ kind: "exists", unit: "focus" }],
      line: 1,
    });
  });

  it("takes 'if' as 'when'", () => {
    const line = one("cast Vein Hook if in combat");
    expect(line.when).toEqual([{ kind: "inCombat" }]);
  });

  it("numbers lines by the text's lines, skipping notes and blanks", () => {
    const lines = ok("# my rite\n\ncast Vein Hook at arena1\n  \ncast Vein Hook");
    expect(lines.map((line) => line.line)).toEqual([3, 5]);
  });
});

describe("rite language: units", () => {
  const cases: [string, RiteUnit][] = [
    ["target", "target"],
    ["focus", "focus"],
    ["me", "self"],
    ["myself", "self"],
    ["self", "self"],
    ["player", "self"],
    ["arena1", "arena1"],
    ["arena 2", "arena2"],
    ["ARENA3", "arena3"],
    ["party1", "party1"],
    ["party 2", "party2"],
  ];
  for (const [written, unit] of cases) {
    it(`reads "${written}" as ${unit}`, () => {
      const line = one(`cast Vein Hook at ${written}`);
      expect(line.kind === "cast" && line.step.unit).toBe(unit);
    });
  }

  it("refuses a unit it does not know, listing the units", () => {
    const [error] = errorsOf("cast Vein Hook at arena4");
    expect(error.line).toBe(1);
    expect(error.message).toContain('"arena4" is not a unit');
    expect(error.message).toContain("arena1");
    expect(error.message).toContain("party2");
    expect(errorsOf("cast Vein Hook at party 3")[0].message).toContain("is not a unit");
    expect(errorsOf("cast Vein Hook at")[0].message).toContain('Name a unit after "at"');
  });

  it("describes units in plain words", () => {
    expect(describeUnit("arena2")).toBe("arena 2");
    expect(describeUnit("focus")).toBe("your focus");
    expect(describeUnit("target")).toBe("your target");
    expect(describeUnit("self")).toBe("you");
    expect(describeUnit("party1")).toBe("party 1");
  });
});

describe("rite language: conditions", () => {
  it("reads every condition form and joins them with 'and'", () => {
    const line = one(
      "cast Vein Hook at arena 1 when in combat and arena 1 exists and no focus and party2 is missing",
    );
    expect(line.when).toEqual([
      { kind: "inCombat" },
      { kind: "exists", unit: "arena1" },
      { kind: "missing", unit: "focus" },
      { kind: "missing", unit: "party2" },
    ]);
    expect(one("cast Vein Hook when out of combat").when).toEqual([{ kind: "outOfCombat" }]);
    expect(one("cast Vein Hook when no arena 3").when).toEqual([
      { kind: "missing", unit: "arena3" },
    ]);
    expect(one("cast Vein Hook when me exists").when).toEqual([{ kind: "exists", unit: "self" }]);
  });

  it("refuses a condition it does not know", () => {
    const [error] = errorsOf("cast Vein Hook when raining");
    expect(error.message).toContain('"raining"');
    expect(error.message).toContain("in combat");
    expect(errorsOf("cast Vein Hook when focus")[0].message).toContain('"exists" or "is missing"');
    expect(errorsOf("cast Vein Hook when")[0].message).toContain("Write a condition");
    expect(errorsOf("cast Vein Hook when no dog")[0].message).toContain('"dog" is not a unit');
    expect(errorsOf("cast Vein Hook when in combat or focus exists")).toHaveLength(1);
  });
});

describe("rite language: sequence", () => {
  it("reads steps with units", () => {
    expect(one("sequence Vein Hook at arena2, Shoulder the Wound at me, Vein Hook")).toEqual({
      kind: "sequence",
      steps: [
        { spell: "vein_hook", unit: "arena2" },
        { spell: "shoulder_the_wound", unit: "self" },
        { spell: "vein_hook", unit: null },
      ],
      resetAfterMs: null,
      resetOutOfCombat: false,
      when: [],
      line: 1,
    });
  });

  it("reads both reset clauses in either order, then conditions", () => {
    const a = one(
      "sequence Vein Hook, Shoulder the Wound reset after 5 seconds reset out of combat when in combat",
    );
    const b = one(
      "sequence Vein Hook, Shoulder the Wound, reset out of combat, reset after 5s if in combat",
    );
    for (const line of [a, b]) {
      expect(line.kind).toBe("sequence");
      if (line.kind !== "sequence") continue;
      expect(line.resetAfterMs).toBe(5000);
      expect(line.resetOutOfCombat).toBe(true);
      expect(line.when).toEqual([{ kind: "inCombat" }]);
    }
    const decimal = one("sequence Vein Hook reset after 1.5 sec");
    expect(decimal.kind === "sequence" && decimal.resetAfterMs).toBe(1500);
    const capped = one("sequence Vein Hook reset after 60s");
    expect(capped.kind === "sequence" && capped.resetAfterMs).toBe(60_000);
  });

  it("refuses a bad reset time", () => {
    for (const bad of ["0 seconds", "-2 seconds", "61 seconds", "soon", "5 minutes", ""]) {
      const errors = errorsOf(`sequence Vein Hook reset after ${bad}`);
      expect(errors, bad).toHaveLength(1);
      expect(errors[0].message, bad).toMatch(/seconds/);
    }
    expect(errorsOf("sequence Vein Hook reset later")[0].message).toContain("reset out of combat");
  });

  it("refuses an empty sequence and too many steps", () => {
    expect(errorsOf("sequence")[0].message).toContain("at least one spell");
    expect(errorsOf("sequence reset after 5s")[0].message).toContain("at least one spell");
    const many = Array(MAX_SEQUENCE_STEPS + 1)
      .fill("Vein Hook")
      .join(", ");
    expect(errorsOf(`sequence ${many}`)[0].message).toContain(`at most ${MAX_SEQUENCE_STEPS}`);
    const enough = Array(MAX_SEQUENCE_STEPS).fill("Vein Hook").join(", ");
    expect(errorsOf(`sequence ${enough}`)).toEqual([]);
  });
});

describe("rite language: errors", () => {
  it("suggests cast or sequence for an unknown command", () => {
    expect(errorsOf("cats Vein Hook")[0].message).toContain('Did you mean "cast"');
    expect(errorsOf("sequense Vein Hook")[0].message).toContain('Did you mean "sequence"');
    expect(errorsOf("Vein Hook at focus")[0].message).toContain('Did you mean "cast Vein Hook"');
    const [error] = errorsOf("jump");
    expect(error.message).toContain('"jump" is not a command');
    expect(error.message).toContain('"cast" or "sequence"');
  });

  it("suggests the closest spell when close, nothing when far", () => {
    expect(errorsOf("cast Vein Hok")[0].message).toBe(
      'No spell is called "vein hok". Did you mean Vein Hook?',
    );
    expect(errorsOf("cast Sholder the Wond at me")[0].message).toContain(
      "Did you mean Shoulder the Wound?",
    );
    expect(errorsOf("cast Zzzzzzzzzzzzzzzz")[0].message).toBe(
      'No spell is called "zzzzzzzzzzzzzzzz".',
    );
    expect(errorsOf("cast")[0].message).toContain("Name a spell");
  });

  it("keeps reading after a bad line", () => {
    const parsed = parseRite("cast Nope\ncast Vein Hook\nfly\ncast Vein Hook at me");
    expect(parsed.errors.map((error) => error.line)).toEqual([1, 3]);
    expect(parsed.lines.map((line) => line.line)).toEqual([2, 4]);
  });

  it("refuses words left over after a command", () => {
    expect(errorsOf("cast Vein Hook now")[0].message).toContain('"now"');
  });

  it("refuses too many lines and too much text", () => {
    const lines = Array(MAX_RITE_LINES + 2)
      .fill("cast Vein Hook")
      .join("\n");
    const parsed = parseRite(lines);
    expect(parsed.lines).toHaveLength(MAX_RITE_LINES);
    expect(parsed.errors).toEqual([
      {
        line: MAX_RITE_LINES + 1,
        message: `A rite can have at most ${MAX_RITE_LINES} lines of commands.`,
      },
    ]);
    // Notes do not count.
    const noted = `${"# note\n".repeat(20)}${Array(MAX_RITE_LINES).fill("cast Vein Hook").join("\n")}`;
    expect(parseRite(noted).errors).toEqual([]);

    const long = `cast Vein Hook\n# ${"x".repeat(MAX_RITE_TEXT)}`;
    const tooLong = parseRite(long).errors;
    expect(tooLong).toHaveLength(1);
    expect(tooLong[0].line).toBe(2);
    expect(tooLong[0].message).toContain(`${MAX_RITE_TEXT} characters`);
  });
});

describe("rite language: spell names", () => {
  const row = (id: string, name: string) => ({ id, name }) as unknown as SpellRow;

  it("matches the longest known name, even one holding 'at' or 'when'", () => {
    const spells = [
      row("strike", "Strike"),
      row("strike_at_dawn", "Strike at Dawn"),
      row("when_stars_fall", "When Stars Fall"),
    ];
    const parsed = parseRite(
      "cast Strike at Dawn at focus\ncast Strike at focus\ncast when stars fall when in combat",
      spells,
    );
    expect(parsed.errors).toEqual([]);
    expect(parsed.lines.map((line) => line.kind === "cast" && line.step)).toEqual([
      { spell: "strike_at_dawn", unit: "focus" },
      { spell: "strike", unit: "focus" },
      { spell: "when_stars_fall", unit: null },
    ]);
  });

  it("accepts any spell in the data, whatever the kit", () => {
    expect(one("cast Rift Bolt").kind).toBe("cast");
  });
});

describe("chooseLine", () => {
  const rite: ParsedRite = parseRite(
    [
      "cast Vein Hook at focus when focus exists and in combat",
      "cast Shoulder the Wound at party1 when out of combat and no target",
      "cast Vein Hook at target when target exists",
    ].join("\n"),
  );

  const state = (inCombat: boolean, units: RiteUnit[]) => ({
    inCombat,
    exists: (unit: RiteUnit) => units.includes(unit),
  });

  it("picks the first line whose conditions all hold", () => {
    expect(chooseLine(rite, state(true, ["focus", "target"]))?.index).toBe(0);
    expect(chooseLine(rite, state(false, ["focus"]))?.index).toBe(1);
    expect(chooseLine(rite, state(false, ["focus", "target"]))?.index).toBe(2);
    expect(chooseLine(rite, state(true, ["target"]))?.line.line).toBe(3);
    expect(chooseLine(rite, state(true, []))).toBeNull();
  });

  it("a line without conditions always holds", () => {
    const always = parseRite("cast Vein Hook when in combat\ncast Vein Hook at me");
    expect(chooseLine(always, state(false, []))?.index).toBe(1);
  });

  it("asks only about units and combat, never about spells being ready", () => {
    const asked: RiteUnit[] = [];
    const watched = {
      inCombat: true,
      exists: (unit: RiteUnit) => {
        asked.push(unit);
        return true;
      },
    };
    // Only RiteState's two members exist to be read: no cooldown can be seen.
    expect(Object.keys(watched).sort()).toEqual(["exists", "inCombat"]);
    expect(chooseLine(rite, watched)?.index).toBe(0);
    expect(asked).toEqual(["focus"]);
  });

  it("returns null for an empty rite", () => {
    expect(chooseLine(parseRite(""), state(true, ["target"]))).toBeNull();
  });
});

describe("sequence progress", () => {
  const seq = one(
    "sequence Vein Hook, Shoulder the Wound, Vein Hook reset after 4 seconds reset out of combat",
  );
  const plain = one("sequence Vein Hook, Shoulder the Wound");
  const cast = one("cast Vein Hook");

  it("advance wraps to the first step after the last", () => {
    expect(advance(seq, 0)).toBe(1);
    expect(advance(seq, 1)).toBe(2);
    expect(advance(seq, 2)).toBe(0);
    expect(advance(cast, 0)).toBe(0);
  });

  it("starts at the first step and keeps its place", () => {
    expect(currentStep(seq, undefined, 1000, true)).toBe(0);
    expect(currentStep(plain, { step: 1, lastPressAt: 0 }, 1_000_000, false)).toBe(1);
    expect(currentStep(cast, { step: 1, lastPressAt: 0 }, 0, true)).toBe(0);
    // A step past the end (the rite was edited) starts over.
    expect(currentStep(plain, { step: 5, lastPressAt: 0 }, 0, true)).toBe(0);
  });

  it("resets after the time without a press", () => {
    const progress = { step: 2, lastPressAt: 10_000, inCombat: true };
    expect(currentStep(seq, progress, 13_999, true)).toBe(2);
    expect(currentStep(seq, progress, 14_000, true)).toBe(0);
  });

  it("resets out of combat", () => {
    expect(currentStep(seq, { step: 1, lastPressAt: 0 }, 100, false)).toBe(0);
    expect(currentStep(seq, { step: 1, lastPressAt: 0, inCombat: true }, 100, false)).toBe(0);
    // Pressed out of combat, still out of combat: no combat was left.
    expect(currentStep(seq, { step: 1, lastPressAt: 0, inCombat: false }, 100, false)).toBe(1);
    expect(currentStep(seq, { step: 1, lastPressAt: 0 }, 100, true)).toBe(1);
  });

  it("recordPress moves to the next step and notes the time and combat", () => {
    expect(recordPress(seq, 2, 500, true)).toEqual({
      step: 0,
      lastPressAt: 500,
      inCombat: true,
    });
  });
});

describe("RITE_GUIDE", () => {
  it("names every unit and condition", () => {
    for (const unit of RITE_UNITS) {
      const written = unit === "self" ? "me" : unit;
      expect(RITE_GUIDE, unit).toContain(written);
    }
    for (const word of ["myself", "self", "player", "arena 1", "party 1"]) {
      expect(RITE_GUIDE).toContain(word);
    }
    for (const condition of ["in combat", "out of combat", "exists", "no <unit>", "is missing"]) {
      expect(RITE_GUIDE).toContain(condition);
    }
  });

  it("explains that a failed press does not fall through", () => {
    expect(RITE_GUIDE).toContain(
      "If the chosen line's spell can't be cast right now, the press fails — later lines are not tried and nothing is queued.",
    );
  });

  it("its examples parse cleanly", () => {
    const examples = RITE_GUIDE.split("EXAMPLES")[1].split("Limits:")[0];
    const parsed = parseRite(examples);
    expect(parsed.errors).toEqual([]);
    expect(parsed.lines.length).toBeGreaterThanOrEqual(3);
  });
});
