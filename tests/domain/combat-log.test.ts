// The combat log and death recap (ADR 0123): the feed's checks, one line
// per event kind, filters, the ring's cap and order, and the recap's maths.
// Spell names and schools come from the generated tables, so renaming or
// retuning a spell never breaks these.
import { describe, expect, it } from "vitest";
import {
  appendLog,
  DEFAULT_FILTER,
  deathRecap,
  EMPTY_LOG,
  type LogEvent,
  type LogUnits,
  lineText,
  linesOf,
  passes,
  RECAP_TOP_SOURCES,
  validateCombatLog,
} from "../../web/src/domain/combat-log";
import { SPELLS } from "../../web/src/generated/spells.js";

const name = (id: string) => SPELLS.find((row) => row.id === id)?.name as string;
const school = (id: string) => SPELLS.find((row) => row.id === id)?.school as string;

// The reader is actor 0; Riven (1) and Brin (3) its enemies, Tamsin (2) its
// teammate.
const units: LogUnits = {
  names: new Map([
    [0, "Alder"],
    [1, "Riven"],
    [2, "Tamsin"],
    [3, "Brin"],
    [6, "Hound"],
  ]),
  player: 0,
};
const spectator: LogUnits = { ...units, player: null };

let nextId = 1;
// The event shape whose kinds include `T` (several kinds share one shape).
type EventOf<T> = LogEvent extends infer E
  ? E extends LogEvent
    ? T extends E["kind"]
      ? E
      : never
    : never
  : never;
function ev<T extends LogEvent["kind"]>(
  kind: T,
  fields: Omit<EventOf<T>, "id" | "tick" | "kind"> & { tick?: number },
): LogEvent {
  const { tick = 100, ...rest } = fields as { tick?: number };
  return { id: nextId++, tick, kind, ...rest } as LogEvent;
}
const text = (event: LogEvent, reader = units) => lineText(event, reader);

describe("the feed", () => {
  it("accepts well-formed entries and refuses anything else", () => {
    const hit = ev("hit", {
      actor: 1,
      target: 0,
      amount: 2400,
      source: "spell",
      spell: "rift_bolt",
    });
    expect(validateCombatLog([hit])).toEqual([hit]);
    const bad: unknown[] = [
      { ...hit, spell: "no_such_spell" },
      { ...hit, actor: 64 },
      { ...hit, amount: -1 },
      { ...hit, source: "auto" }, // an auto attack names no spell
      { ...hit, kind: "jumped" },
      { ...hit, id: 0 },
      {
        id: 9,
        tick: 1,
        kind: "died",
        actor: 0,
        killer: null,
        source: "spell",
        spell: "pulse",
        health: null,
      },
      {
        id: 9,
        tick: 1,
        kind: "died",
        actor: 0,
        killer: null,
        source: null,
        spell: null,
        health: -1,
      },
      {
        id: 9,
        tick: 1,
        kind: "control",
        actor: 1,
        target: 0,
        spell: "clout",
        control: "stun",
        ticks: 30,
        dr: null,
      },
    ];
    for (const entry of bad)
      expect(() => validateCombatLog([entry]), JSON.stringify(entry)).toThrow();
    expect(() => validateCombatLog([hit, hit])).toThrow();
    expect(() => validateCombatLog(new Array(129).fill(hit))).toThrow();
    expect(() => validateCombatLog("nope")).toThrow();
  });
});

describe("a line for each kind", () => {
  it("names blows with their spell, school, amount and absorb", () => {
    const hit = ev("hit", {
      actor: 0,
      target: 1,
      amount: 2400,
      source: "spell",
      spell: "haft_strike",
    });
    expect(text(hit)).toBe(
      `Your ${name("haft_strike")} hits Riven for 2,400 (${school("haft_strike")})`,
    );
    expect(lineText(hit, units, { absorbed: 600 })).toBe(
      `Your ${name("haft_strike")} hits Riven for 2,400 (${school("haft_strike")}) (600 absorbed)`,
    );
    const pulse = ev("hit", {
      actor: 1,
      target: 0,
      amount: 400,
      source: "periodic",
      spell: "blight",
    });
    expect(text(pulse)).toBe(
      `${name("blight")} (Riven) hits you for 400 (${school("blight")}, over time)`,
    );
    const swing = ev("hit", { actor: 3, target: 2, amount: 900, source: "auto", spell: null });
    expect(text(swing)).toBe("Auto attack (Brin) hits Tamsin for 900 (Weapon)");
    // A spectator is nobody: every unit by name.
    expect(text(hit, spectator)).toBe(
      `${name("haft_strike")} (Alder) hits Riven for 2,400 (${school("haft_strike")})`,
    );
  });

  it("names heals, shields, immunities and parries", () => {
    // A critical strike says so (ADR 0168).
    const swing = ev("hit", { actor: 3, target: 2, amount: 900, source: "auto", spell: null });
    expect(text({ ...swing, critical: true } as LogEvent)).toContain(" critically hits ");
    expect(text({ ...swing, critical: false } as LogEvent)).toContain(" hits ");
    expect(
      text(
        ev("heal", {
          actor: 2,
          target: 0,
          amount: 2700,
          source: "spell",
          spell: "mend",
          critical: true,
        }),
      ),
    ).toContain(" critically heals you for ");
    expect(
      text(ev("heal", { actor: 2, target: 0, amount: 1800, source: "spell", spell: "mend" })),
    ).toBe(`${name("mend")} (Tamsin) heals you for 1,800`);
    expect(
      text(ev("heal", { actor: 0, target: 2, amount: 300, source: "periodic", spell: "mend" })),
    ).toBe(`Your ${name("mend")} heals Tamsin for 300 (over time)`);
    expect(
      text(
        ev("absorb", {
          actor: 1,
          target: 0,
          amount: 600,
          source: "spell",
          spell: "rift_bolt",
          shield: "test_ward",
          shieldCaster: 2,
        }),
      ),
    ).toBe(`${name("test_ward")} (Tamsin) absorbs 600 of ${name("rift_bolt")} (Riven) on you`);
    expect(text(ev("immune", { actor: 0, target: 1, source: "spell", spell: "rift_bolt" }))).toBe(
      `Riven is immune to your ${name("rift_bolt")}`,
    );
    expect(text(ev("parry", { actor: 1, target: 0, source: "auto", spell: null }))).toBe(
      "You parry Auto attack (Riven)",
    );
  });

  it("names crowd control with its diminishing step, breaks and resists", () => {
    const stun = ev("control", {
      actor: 1,
      target: 0,
      spell: "thornbind",
      control: "root",
      ticks: 90,
      dr: { step: 1, of: 3 },
    });
    expect(text(stun)).toBe(`${name("thornbind")} (Riven) roots you for 3 s (Root DR 1/3)`);
    expect(
      text(
        ev("control", {
          actor: 0,
          target: 1,
          spell: "clout",
          control: "stun",
          ticks: 45,
          dr: { step: 2, of: 3 },
        }),
      ),
    ).toBe(`Your ${name("clout")} stuns Riven for 1.5 s (Stun DR 2/3)`);
    expect(
      text(
        ev("controlBroken", {
          actor: 1,
          target: 0,
          spell: "slumber",
          control: "incapacitate",
          by: 2,
        }),
      ),
    ).toBe(`Damage from Tamsin breaks ${name("slumber")} (Riven) on you`);
    expect(
      text(
        ev("controlResisted", {
          actor: 0,
          target: 1,
          spell: "clout",
          control: "stun",
          reason: "diminished",
        }),
      ),
    ).toBe(`Riven is immune to your ${name("clout")} (Stun DR)`);
  });

  it("names interrupts with the locked school, dispels, moves and summons", () => {
    expect(
      text(ev("interrupt", { actor: 1, target: 0, spell: "quell", stopped: "mend", ticks: 120 })),
    ).toBe(
      `${name("quell")} (Riven) interrupts your ${name("mend")} (${school("mend")} locked 4 s)`,
    );
    expect(
      text(
        ev("dispel", {
          actor: 0,
          target: 2,
          spell: "test_rinse",
          stripped: "blight",
          auraCaster: 1,
        }),
      ),
    ).toBe(`Your ${name("test_rinse")} removes ${name("blight")} (Riven) from Tamsin`);
    expect(
      text(ev("displaced", { actor: 1, target: 0, spell: "test_shove", move: "knockback" })),
    ).toBe(`${name("test_shove")} (Riven) knocks you back`);
    expect(text(ev("displaced", { actor: 0, target: 0, spell: "test_rush", move: "charge" }))).toBe(
      `You charge with ${name("test_rush")}`,
    );
    expect(text(ev("displaced", { actor: 1, target: 1, spell: "test_rush", move: "dash" }))).toBe(
      `Riven dashes with ${name("test_rush")}`,
    );
    expect(
      text(ev("displaceResisted", { actor: 1, target: 0, spell: "test_shove", reason: "rooted" })),
    ).toBe(`You hold against ${name("test_shove")} (Riven) (rooted)`);
    expect(text(ev("summoned", { actor: 1, target: 6, spell: "test_raise" }))).toBe(
      `${name("test_raise")} (Riven) summons Hound`,
    );
  });

  it("names links moving blows and spreads as the kits say them", () => {
    expect(
      text(
        ev("transfer", {
          actor: 1,
          from: 0,
          to: 2,
          amount: 300,
          transfer: "redirected",
          spell: "test_kinbond",
        }),
      ),
    ).toBe(`Your ${name("test_kinbond")} moves 300 damage to Tamsin`);
    expect(
      text(
        ev("transfer", {
          actor: 1,
          from: 2,
          to: 6,
          amount: 120,
          transfer: "redirected",
          spell: null,
        }),
      ),
    ).toBe("Hound guards 120 damage for Tamsin");
    expect(text(ev("spread", { actor: 1, from: 0, to: 2, spell: "test_fever" }))).toBe(
      `${name("test_fever")} spreads from you to Tamsin`,
    );
  });

  it("names auras landing, refreshing, ending and cleared by death", () => {
    const dot = { kind: "damageOverTime", control: null, debuff: true } as const;
    const buff = { kind: "movement", control: null, debuff: false } as const;
    expect(
      text(ev("auraApplied", { actor: 1, target: 0, spell: "blight", aura: dot, ticks: 540 })),
    ).toBe(`You suffer ${name("blight")} (Riven) (18 s)`);
    expect(
      text(ev("auraApplied", { actor: 0, target: 2, spell: "hobble", aura: buff, ticks: 180 })),
    ).toBe(`Tamsin gains your ${name("hobble")} (6 s)`);
    expect(
      text(ev("auraRefreshed", { actor: 1, target: 0, spell: "blight", aura: dot, ticks: 540 })),
    ).toBe(`${name("blight")} (Riven) is refreshed on you (18 s)`);
    expect(
      text(
        ev("auraRemoved", { actor: 1, target: 0, spell: "blight", aura: dot, reason: "expired" }),
      ),
    ).toBe(`${name("blight")} (Riven) fades from you`);
    expect(
      text(ev("auraCleared", { actor: 1, target: 0, spell: "blight", aura: dot, ticks: 90 })),
    ).toBe(`${name("blight")} (Riven) is cleared from you by death (3 s left)`);
    // A control aura's own events say no more than its control's.
    const held = { kind: "control", control: "stun", debuff: true } as const;
    expect(
      text(ev("auraApplied", { actor: 1, target: 0, spell: "clout", aura: held, ticks: 30 })),
    ).toBeNull();
    expect(
      text(
        ev("auraRemoved", { actor: 1, target: 0, spell: "clout", aura: held, reason: "broken" }),
      ),
    ).toBeNull();
    expect(
      text(
        ev("auraRemoved", { actor: 1, target: 0, spell: "blight", aura: dot, reason: "dispelled" }),
      ),
    ).toBeNull();
  });

  it("names deaths with their killing blow and the auras they cleared", () => {
    expect(
      text(ev("died", { actor: 0, killer: 1, source: "spell", spell: "rift_bolt", health: null })),
    ).toBe(`You die. Killing blow: ${name("rift_bolt")} (Riven)`);
    expect(
      text(ev("died", { actor: 3, killer: null, source: null, spell: null, health: null })),
    ).toBe("Brin dies");
  });
});

describe("batches", () => {
  it("fold a blow's absorb into its hit and a death's cleared auras into its line", () => {
    const dot = { kind: "damageOverTime", control: null, debuff: true } as const;
    const events = [
      ev("absorb", {
        actor: 1,
        target: 0,
        amount: 600,
        source: "spell",
        spell: "rift_bolt",
        shield: "test_ward",
        shieldCaster: 2,
      }),
      ev("hit", { actor: 1, target: 0, amount: 2400, source: "spell", spell: "rift_bolt" }),
      ev("died", { actor: 0, killer: 1, source: "spell", spell: "rift_bolt", health: null }),
      ev("auraCleared", { actor: 1, target: 0, spell: "blight", aura: dot, ticks: 90 }),
    ];
    // Shuffled input gives the same lines: ordered by tick, then id.
    const lines = linesOf([...events].reverse(), units);
    expect(lines.map((line) => line.text)).toEqual([
      `${name("rift_bolt")} (Riven) hits you for 2,400 (${school("rift_bolt")}) (600 absorbed)`,
      `You die. Killing blow: ${name("rift_bolt")} (Riven). Cleared: ${name("blight")}`,
    ]);
    expect(lines.map((line) => line.tone)).toEqual(["in", "in"]);
    expect(lines.map((line) => line.category)).toEqual(["damage", "deaths"]);
    // An absorb with no hit after it (shields took it whole) has its own line.
    const whole = linesOf([events[0]], units);
    expect(whole).toHaveLength(1);
    expect(whole[0].text).toContain("absorbs 600");
  });
});

describe("filters", () => {
  const lines = linesOf(
    [
      ev("hit", { actor: 1, target: 0, amount: 1, source: "spell", spell: "rift_bolt" }),
      ev("heal", { actor: 2, target: 2, amount: 1, source: "spell", spell: "mend" }),
      ev("control", {
        actor: 0,
        target: 3,
        spell: "clout",
        control: "stun",
        ticks: 30,
        dr: { step: 1, of: 3 },
      }),
      ev("died", { actor: 3, killer: null, source: null, spell: null, health: null }),
    ],
    units,
  );
  const shown = (filter = DEFAULT_FILTER, target: number | null = null) =>
    lines
      .filter((line) => passes(line, filter, { player: 0, target }))
      .map((line) => line.category);

  it("keep categories that are on, deaths always", () => {
    expect(shown()).toEqual(["damage", "healing", "control", "deaths"]);
    expect(shown({ ...DEFAULT_FILTER, categories: new Set(["healing"]) })).toEqual([
      "healing",
      "deaths",
    ]);
  });

  it("keep the reader's lines or the target's", () => {
    expect(shown({ ...DEFAULT_FILTER, scope: "me" })).toEqual(["damage", "control"]);
    expect(shown({ ...DEFAULT_FILTER, scope: "target" }, 3)).toEqual(["control", "deaths"]);
    expect(shown({ ...DEFAULT_FILTER, scope: "target" }, null)).toEqual([]);
  });
});

describe("the ring", () => {
  it("skips ids it holds, keeps id order and drops the oldest past its cap", () => {
    const batch = Array.from({ length: 6 }, (_, i) =>
      ev("hit", {
        actor: 1,
        target: 0,
        amount: i + 1,
        source: "spell",
        spell: "rift_bolt",
        tick: i,
      }),
    );
    let state = appendLog(EMPTY_LOG, batch.slice(0, 4), units, 30, 5);
    state = appendLog(state, batch.slice(2), units, 30, 5);
    expect(state.events.map((e) => e.id)).toEqual(batch.slice(1).map((e) => e.id));
    expect(state.lines.map((l) => l.id)).toEqual(batch.slice(1).map((e) => e.id));
    expect(appendLog(state, batch.slice(4), units, 30, 5)).toBe(state);
  });
});

describe("the death recap", () => {
  function fight(): { state: ReturnType<typeof appendLog>; death: number } {
    const events: LogEvent[] = [
      // Before the 5 s window: not counted.
      ev("hit", {
        tick: 10,
        actor: 1,
        target: 0,
        amount: 9999,
        source: "spell",
        spell: "rift_bolt",
      }),
      ev("hit", {
        tick: 200,
        actor: 1,
        target: 0,
        amount: 3000,
        source: "spell",
        spell: "rift_bolt",
      }),
      ev("hit", { tick: 230, actor: 3, target: 0, amount: 1000, source: "auto", spell: null }),
      ev("control", {
        tick: 240,
        actor: 3,
        target: 0,
        spell: "clout",
        control: "stun",
        ticks: 60,
        dr: { step: 1, of: 3 },
      }),
      ev("heal", { tick: 250, actor: 2, target: 0, amount: 1500, source: "spell", spell: "mend" }),
      ev("absorb", {
        tick: 260,
        actor: 1,
        target: 0,
        amount: 500,
        source: "periodic",
        spell: "blight",
        shield: "test_ward",
        shieldCaster: 2,
      }),
      ev("hit", {
        tick: 260,
        actor: 1,
        target: 0,
        amount: 400,
        source: "periodic",
        spell: "blight",
      }),
      // Someone else's fight: not the fallen's.
      ev("hit", {
        tick: 270,
        actor: 0,
        target: 1,
        amount: 777,
        source: "spell",
        spell: "rift_bolt",
      }),
      ev("hit", {
        tick: 300,
        actor: 1,
        target: 0,
        amount: 2000,
        source: "spell",
        spell: "rift_bolt",
      }),
      ev("died", {
        tick: 300,
        actor: 0,
        killer: 1,
        source: "spell",
        spell: "rift_bolt",
        health: 2000,
      }),
      ev("auraCleared", {
        tick: 300,
        actor: 1,
        target: 0,
        spell: "blight",
        aura: { kind: "damageOverTime", control: null, debuff: true },
        ticks: 45,
      }),
      ev("auraCleared", {
        tick: 300,
        actor: 2,
        target: 0,
        spell: "hobble",
        aura: { kind: "movement", control: null, debuff: false },
        ticks: 90,
      }),
    ];
    const state = appendLog(EMPTY_LOG, events, units);
    return { state, death: events[9].id };
  }

  it("sums the window's damage, absorbs and healing and ranks its sources", () => {
    const { state, death } = fight();
    const recap = deathRecap(state, death, units, 30, 5);
    expect(recap).not.toBeNull();
    if (!recap) return;
    expect(recap.name).toBe("Alder");
    expect(recap.seconds).toBe(5);
    expect(recap.damageTaken).toBe(3000 + 1000 + 400 + 2000);
    expect(recap.absorbed).toBe(500);
    expect(recap.healingTaken).toBe(1500);
    expect(recap.topSources.length).toBeLessThanOrEqual(RECAP_TOP_SOURCES);
    expect(recap.topSources.map((s) => [s.label, s.name, s.amount, s.hits, s.percent])).toEqual([
      [name("rift_bolt"), "Riven", 5000, 2, 78],
      ["Auto attack", "Brin", 1000, 1, 16],
      [name("blight"), "Riven", 400, 1, 6],
    ]);
    expect(recap.killingBlow).toEqual({
      actor: 1,
      by: "Riven",
      label: name("rift_bolt"),
      spell: "rift_bolt",
      amount: 2000,
    });
    expect(recap.controls.map((line) => line.text)).toEqual([
      `${name("clout")} (Brin) stuns you for 2 s (Stun DR 1/3)`,
    ]);
    expect(recap.aurasCleared).toEqual([
      { spell: "blight", caster: "Riven", debuff: true, seconds: 1.5 },
      { spell: "hobble", caster: "Tamsin", debuff: false, seconds: 3 },
    ]);
    // The timeline: only the fallen's lines, the absorb folded in, each
    // with its time before the death.
    expect(recap.timeline.map((entry) => entry.secondsBefore)).toEqual([3.3, 2.3, 2, 1.7, 1.3, 0]);
    expect(recap.timeline.some((entry) => entry.line.text.includes("777"))).toBe(false);
    expect(recap.timeline[4].line.text).toContain("500 absorbed");
  });

  it("credits the killing blow as the rules do: the first hit that took the last health", () => {
    const blow = (amount: number) =>
      ev("hit", { tick: 50, actor: 1, target: 3, amount, source: "spell", spell: "rift_bolt" });
    const swing = ev("hit", {
      tick: 50,
      actor: 0,
      target: 3,
      amount: 500,
      source: "auto",
      spell: null,
    });
    const first = blow(700);
    const second = blow(900);
    const killing = (health: number | null, killer = 1) => {
      const died = ev("died", {
        tick: 50,
        actor: 3,
        killer,
        source: killer === 1 ? "spell" : "auto",
        spell: killer === 1 ? "rift_bolt" : null,
        health,
      });
      const state = appendLog(EMPTY_LOG, [swing, first, second, died], units);
      return deathRecap(state, died.id, units)?.killingBlow?.amount;
    };
    // 1,000 health: the swing leaves 500, Riven's first bolt takes it.
    expect(killing(1_000)).toBe(700);
    // 1,500: the second bolt.
    expect(killing(1_500)).toBe(900);
    // Unknown health: the dealer's last such blow of the tick.
    expect(killing(null)).toBe(900);
    // 400: the swing killed; the auto attack is credited.
    expect(killing(400, 0)).toBe(500);
  });

  it("covers less when the log starts inside the window, and nothing it no longer holds", () => {
    const { state, death } = fight();
    const late = { events: state.events.slice(1), lines: state.lines };
    expect(deathRecap(late, death, units, 30, 5)?.seconds).toBe(3.3);
    expect(deathRecap(state, 999_999, units)).toBeNull();
    // A hit is no death.
    expect(deathRecap(state, state.events[1].id, units)).toBeNull();
  });
});
