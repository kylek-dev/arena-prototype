import { describe, expect, it } from "vitest";
import { adaptSnapshot } from "../../web/src/bridge/snapshot";
import { defaultConfig, validateConfig } from "../../web/src/domain/preferences/schema";
import { teamSnapshot } from "../ui/fixtures";

/** A 3v3 practice snapshot whose actor 1 carries `patch`. */
function withOpponent(patch: object) {
  const valid = { ...teamSnapshot(3), maxHealth: 100 };
  return {
    ...valid,
    roster: valid.roster?.map((unit, index) => (index === 1 ? { ...unit, ...patch } : unit)),
  };
}

describe("arena frame snapshot fields", () => {
  it("carries each unit's diminished kinds, and leaves them out from older engines", () => {
    const dr = [
      { category: "stun", next: 50, ms: 12_345 },
      { category: "fear", next: 25, ms: 400 },
      { category: "root", next: 0, ms: 19_000 },
    ];
    expect(adaptSnapshot(withOpponent({ dr })).roster?.[1].dr).toEqual(dr);
    expect(adaptSnapshot(withOpponent({ dr: [] })).roster?.[1].dr).toEqual([]);
    expect(adaptSnapshot(withOpponent({})).roster?.[1].dr).toBeUndefined();
  });

  it("drops a kind it does not know and refuses a malformed row", () => {
    const known = { category: "silence", next: 50, ms: 1 };
    expect(
      adaptSnapshot(withOpponent({ dr: [{ category: "slow", next: 50, ms: 1 }, known] }))
        .roster?.[1].dr,
    ).toEqual([known]);
    for (const dr of [
      {},
      [{ category: "stun", next: -1, ms: 1 }],
      [{ category: "stun", next: 101, ms: 1 }],
      [{ category: "stun", next: 50, ms: -5 }],
      [{ category: "stun", next: 50, ms: 1.5 }],
      [{ category: 3, next: 50, ms: 1 }],
      [{ category: "stun", next: 50 }],
      [known, known],
      [null],
    ])
      expect(() => adaptSnapshot(withOpponent({ dr }))).toThrow("Invalid diminishing returns");
  });

  it("carries the actor a cast is aimed at; -1 means none", () => {
    expect(adaptSnapshot(withOpponent({ castTarget: 0 })).roster?.[1].castTarget).toBe(0);
    expect(adaptSnapshot(withOpponent({ castTarget: 4 })).roster?.[1].castTarget).toBe(4);
    expect(adaptSnapshot(withOpponent({ castTarget: -1 })).roster?.[1].castTarget).toBeUndefined();
    expect(adaptSnapshot(withOpponent({})).roster?.[1].castTarget).toBeUndefined();
    for (const castTarget of [-2, 1.5, "0", null])
      expect(() => adaptSnapshot(withOpponent({ castTarget }))).toThrow("Invalid cast target");
  });

  it("names cast targets by default, and keeps a saved choice", () => {
    expect(defaultConfig().arenaCastTarget).toBe(true);
    expect(validateConfig({ ...defaultConfig(), arenaCastTarget: false }).arenaCastTarget).toBe(
      false,
    );
    expect(validateConfig({ ...defaultConfig(), arenaCastTarget: "no" }).arenaCastTarget).toBe(
      true,
    );
  });
});
