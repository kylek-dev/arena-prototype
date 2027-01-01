// Spell tooltips from the data (ADR 0121): the template filler, the
// description from effects and the facts block. Every number comes from a
// synthetic spell here, never a shipped one, so retuning never breaks them.
import { describe, expect, it } from "vitest";
import {
  areaText,
  contextFor,
  costText,
  describeSpell,
  fillTooltip,
  formatDistance,
  formatTime,
  groundTargetText,
  PLACEHOLDER_NAMES,
  spellDescription,
  spellFacts,
} from "../../web/src/domain/abilities/tooltip-template";
import type { SpellRow } from "../../web/src/domain/casting";
import { resourceLabel } from "../../web/src/domain/classes";
import { formatAmount } from "../../web/src/domain/numbers";
import {
  ANCHORS,
  CLASSES,
  DEFAULT_HEALTH,
  SPELLS as TABLE,
  type SpellArea,
  UNITS,
} from "../../web/src/generated/spells.js";

type Effect = SpellRow["effects"][number];

/** A synthetic spell, so the filler's tests never read shipped numbers. */
function spell(overrides: Partial<SpellRow> = {}): SpellRow {
  return {
    id: "pulse",
    index: 0,
    name: "Fixture",
    icon: null,
    class: "test",
    target: "Enemy",
    resource: "Mana",
    cost: 7,
    castMs: 2500,
    cooldownMs: 1000,
    gcd: "Normal",
    gcdMs: null,
    rangeMm: 7500,
    minRangeMm: 0,
    castWhileMoving: false,
    school: "Alchemy",
    weapon: false,
    usableWhile: [],
    effects: [],
    conditions: [],
    groundRadiusMm: null,
    dispel: null,
    ...overrides,
  };
}

const at = (pool: number) => ({ pool });
const stun: Effect = {
  type: "ApplyCC",
  category: "Stun",
  durationMs: 1500,
  breaks: { type: "Never" },
  dr: "Stun",
};
const fear: Effect = {
  type: "ApplyCC",
  category: "Fear",
  durationMs: 4000,
  breaks: { type: "Threshold", percent: 15, graceMs: 500 },
  dr: "Incapacitate",
};
const area = (shape: SpellArea["shape"], patch: Partial<SpellArea> = {}): SpellArea => ({
  shape,
  affects: "Enemies",
  maxTargets: 3,
  ...patch,
});

describe("units", () => {
  it("format times in seconds or whole minutes, with plural units", () => {
    expect(formatTime(1000)).toBe("1 second");
    expect(formatTime(1500)).toBe("1.5 seconds");
    expect(formatTime(500)).toBe("0.5 seconds");
    expect(formatTime(250)).toBe("0.25 seconds");
    // At most two decimals.
    expect(formatTime(1234)).toBe("1.23 seconds");
    expect(formatTime(60_000)).toBe("1 minute");
    expect(formatTime(120_000)).toBe("2 minutes");
    // Not a whole minute: seconds.
    expect(formatTime(90_000)).toBe("90 seconds");
    expect(formatTime(1500, "short")).toBe("1.5 s");
    expect(formatTime(120_000, "short")).toBe("2 min");
    expect(formatTime(90_000, "short")).toBe("90 s");
  });

  it("format distances in metres with one decimal", () => {
    expect(formatDistance(7500)).toBe("7.5 m");
    expect(formatDistance(6000)).toBe("6 m");
    expect(formatDistance(1234)).toBe("1.2 m");
  });

  it("read a class's pool from the class table", () => {
    const row = CLASSES.find((entry) => entry.playable);
    expect(contextFor(row?.id).pool).toBe(row?.healthPool);
    // A shared ability (no class) or an unknown one: the default pool.
    expect(contextFor(null).pool).toBe(DEFAULT_HEALTH);
    expect(contextFor("no_such_class").pool).toBe(DEFAULT_HEALTH);
  });
});

describe("the template filler", () => {
  it("knows the placeholders the loader allows", () => {
    expect([...PLACEHOLDER_NAMES].sort()).toEqual(
      [
        "range",
        "cast",
        "cooldown",
        "cost",
        "school",
        "charges",
        "pulses",
        "radius",
        "cap",
        "area",
        "damage",
        "category",
        "heal",
        "absorb",
        "total",
        "per_tick",
        "each",
        "duration",
        "percent",
        "control",
        "dr",
        "breaks",
        "lockout",
        "distance",
        "dispel",
        "above",
        "below",
        "move",
        "aura_gain",
        "gain",
        "rate",
        "purge",
        "then",
        "else",
        "per_spent",
        "steps",
        "combat_cooldown",
        "toggle_cooldown",
        "zone",
        "zone_percent",
        "regen",
        "offset",
        "redirect",
        "detection",
        "grace",
        "combat_duration",
        "lifetime",
        "mirror",
        "leash",
        "share",
        "stack_cap",
        "reach",
        "proc_duration",
        "splash",
        "refund",
        "consume",
        "delay",
        "cap_raise",
        "count",
        "summon_cost",
        "least",
        "swing",
        "within",
        "guard",
        "anchor_life",
        "anchor_cap",
        "anchor_within",
        "cast_gain",
        "zone_damage",
        "zone_each",
        "zone_slow",
        "threshold",
        "bonus",
        "cost_change",
        "cooldown_to",
        "spread",
        "copy",
        "per_aura",
        "jump",
        "cost_cut",
        "proc_percent",
        "health_cost",
        "zone_heal",
        "leech",
        "echo",
        "leash_time",
        "depleted_gain",
        "pay_rate",
        "cleanse_max",
        "transfer",
        "zone_linger",
        "zone_control",
        "zone_pull",
        "zone_dispel",
        "depleted_percent",
        "depleted_time",
        "cleanse_heal",
        "cleanse_gain",
        "relay",
        "tick_gain",
        "proc_cooldown",
      ].sort(),
    );
  });

  it("fills the ability's own numbers", () => {
    const row = spell({ charges: 2, cooldownMs: 120_000 });
    expect(fillTooltip("{range}, {cast} cast, {cost}, {cooldown}, {school}, {charges}.", row)).toBe(
      "7.5 m, 2.5 seconds cast, 7 Mana, 2 minutes, Alchemy, 2 charges.",
    );
    expect(fillTooltip("{range}", spell({ minRangeMm: 8000, rangeMm: 25_000 }))).toBe("8–25 m");
    // A cost names its resource from the data, spaced as players read it.
    expect(fillTooltip("{cost}", spell({ resource: "LifeEssence", cost: 1500 }))).toBe(
      "1,500 Life Essence",
    );
    const channel = spell({
      channel: { pulses: 5, movePercent: 100, follow: true, onComplete: [] },
    });
    expect(fillTooltip("{pulses}", channel)).toBe("5 pulses");
    expect(
      fillTooltip(
        "{pulses}",
        spell({
          channel: {
            pulses: 1,
            movePercent: 100,
            follow: true,
            onComplete: [],
          },
        }),
      ),
    ).toBe("1 pulse");
    // A channel's walking speed, only on one cast while moving.
    const walked = spell({
      castWhileMoving: true,
      channel: { pulses: 4, movePercent: 70, follow: true, onComplete: [] },
    });
    expect(fillTooltip("{move}", walked)).toBe("70%");
    expect(() => fillTooltip("{move}", channel)).toThrow(/no value for \{move\}/);
    expect(() => fillTooltip("{move}", spell({ castWhileMoving: true }))).toThrow(/no value/);
  });

  it("sums bare amounts and reads one effect by number", () => {
    const row = spell({
      effects: [
        { type: "Damage", amount: 12_000, categories: ["Physical"] },
        { type: "Damage", amount: 3500, categories: ["Shadow", "Physical"] },
        { type: "Heal", amount: 9 },
      ],
    });
    expect(fillTooltip("{damage} {category}", row)).toBe("15,500 Physical and Shadow");
    expect(fillTooltip("{damage.1} {category.1}, {damage.2} {category.2}", row)).toBe(
      "12,000 Physical, 3,500 Shadow and Physical",
    );
    expect(fillTooltip("{heal} or {heal.3}", row)).toBe("9 or 9");
  });

  it("reads over-time effects, durations and percentages", () => {
    const dot: Effect = {
      type: "DamageOverTime",
      amount: 1500,
      durationMs: 6000,
      tickIntervalMs: 2000,
      categories: ["Poison"],
    };
    expect(
      fillTooltip("{total} over {duration}, {per_tick} {each}.", spell({ effects: [dot] })),
    ).toBe("4,500 over 6 seconds, 1,500 every 2 seconds.");
    const hot = spell({
      effects: [
        {
          type: "HealOverTime",
          amount: 5,
          durationMs: 3000,
          tickIntervalMs: 1000,
        },
      ],
    });
    expect(fillTooltip("{total}, {per_tick} {each}", hot)).toBe("15, 5 each second");
    // A delayed curse's own damage, by its bare name and by its number.
    const knell = spell({
      effects: [
        { type: "Mark", amount: 1500, percent: 20, durationMs: 8000, categories: ["Shadow"] },
      ],
    });
    expect(fillTooltip("{total}, {total.1}, {percent}", knell)).toBe("1,500, 1,500, 20%");
    const plain = spell({ effects: [{ type: "Mark", durationMs: 8000 }] });
    expect(() => fillTooltip("{total}", plain)).toThrow(/no value/);
    const slow = spell({
      effects: [{ type: "MovementSpeed", percent: -35, durationMs: 4000 }],
    });
    expect(fillTooltip("by {percent} for {duration}", slow)).toBe("by 35% for 4 seconds");
  });

  it("times a root after a move, not the move (ADR 0106), and reads distances", () => {
    const haul = spell({
      effects: [
        {
          type: "Pull",
          to: "CasterFront",
          distanceMm: 25_000,
          durationMs: 300,
        },
        { ...fear, category: "Root", durationMs: 1000, dr: "Root" },
      ],
    });
    expect(fillTooltip("Rooted for {duration}; pulled {distance}.", haul)).toBe(
      "Rooted for 1 second; pulled 25 m.",
    );
    expect(fillTooltip("{duration.1}", haul)).toBe("0.3 seconds");
    expect(fillTooltip("{dr.1} then {dr.2}", haul)).toBe("Displacement then Root");
    // A move alone still has its time.
    expect(
      fillTooltip(
        "{duration}",
        spell({ effects: [{ type: "Leap", to: "Point", durationMs: 600 }] }),
      ),
    ).toBe("0.6 seconds");
  });

  it("names a control's kind, diminishing returns and break rule (ADR 0098, 0118)", () => {
    const row = spell({ effects: [stun, fear] });
    expect(fillTooltip("{control}: {dr}; {breaks}.", row)).toBe(
      "stun: Stun; damage does not break it.",
    );
    // A control's DR kind is the rules', not its category's.
    expect(fillTooltip("{control.2}: {dr.2}; {breaks.2}.", row)).toBe(
      "fear: Incapacitate; after the first 0.5 s, damage worth 15% of maximum health breaks it.",
    );
    const any = spell({
      effects: [{ ...stun, breaks: { type: "AnyDamage" } }],
    });
    expect(fillTooltip("{breaks}", any)).toBe("any damage breaks it");
    // Damage over time's own share (the user's decision 2026-12-21).
    const slow = spell({
      effects: [{ ...stun, breaks: { type: "AnyDamage", periodicPercent: 5 } }],
    });
    expect(fillTooltip("{breaks}", slow)).toBe(
      "any direct hit breaks it, and so does damage over time worth 5% of maximum health",
    );
    const rooted = spell({
      effects: [
        { ...stun, breaks: { type: "Threshold", percent: 15, graceMs: 0, periodicPercent: 8 } },
      ],
    });
    expect(fillTooltip("{breaks}", rooted)).toBe(
      "damage worth 15% of maximum health breaks it (8% from damage over time alone)",
    );
    const sharp = spell({
      effects: [{ ...stun, breaks: { type: "Threshold", percent: 20, graceMs: 0 } }],
    });
    expect(fillTooltip("{breaks}", sharp)).toBe("damage worth 20% of maximum health breaks it");
    expect(
      fillTooltip("{lockout}", spell({ effects: [{ type: "Interrupt", lockoutMs: 2000 }] })),
    ).toBe("2 seconds");
  });

  it("always names a dispel type: an effect's own, else the ability's (ADR 0105)", () => {
    const row = spell({
      dispel: "Magic",
      effects: [stun, { ...fear, dispel: "Curse" }],
    });
    expect(fillTooltip("{dispel} {dispel.1} {dispel.2}", row)).toBe("Magic Magic Curse");
    expect(fillTooltip("{dispel}", spell({ dispel: "None", effects: [stun] }))).toBe(
      "undispellable",
    );
  });

  it("shows a shield sized by the caster's health at the reader's pool, the target's as a share", () => {
    const shield = (scale?: Extract<Effect, { type: "Shield" }>["scale"], amount = 0) =>
      spell({
        effects: [
          {
            type: "Shield",
            amount,
            durationMs: 6000,
            ...(scale ? { scale } : {}),
          },
        ],
      });
    expect(fillTooltip("{absorb}", shield(undefined, 9000))).toBe("9,000");
    const caster = shield({ type: "CasterMaxHealth", percent: 30 });
    expect(fillTooltip("{absorb}", caster, at(30_000))).toBe("9,000");
    expect(fillTooltip("{absorb}", caster, at(40_000))).toBe("12,000");
    // Rounded down, as the rules do.
    expect(
      fillTooltip("{absorb}", shield({ type: "CasterMaxHealth", percent: 33 }), at(30_001)),
    ).toBe("9,900");
    expect(fillTooltip("{absorb}", shield({ type: "TargetMaxHealth", percent: 10 }, 1000))).toBe(
      "1,000 plus 10% of the target's maximum health",
    );
  });

  it("describes an area's shape and cap (ADR 0100)", () => {
    const blast = spell({
      area: area({ type: "AtPoint", radiusMm: 5000 }),
      groundRadiusMm: 5000,
    });
    expect(fillTooltip("{area}; {cap} at most within {radius}.", blast)).toBe(
      "up to 3 enemies within 5 m of the point; 3 at most within 5 m.",
    );
    expect(
      areaText(
        area({ type: "AroundCaster", radiusMm: 8000 }, { affects: "Allies", maxTargets: 5 }),
      ),
    ).toBe("up to 5 allies within 8 m of you");
    // Relayed through a companion, it is round the companion (ADR 0111).
    expect(
      areaText(area({ type: "AroundCaster", radiusMm: 8000 }, { maxTargets: 3 }), {
        unit: "rootbound_hound",
        mode: "Always",
      }),
    ).toBe("up to 3 enemies within 8 m of your Rootbound Hound");
    expect(areaText(area({ type: "AroundTarget", radiusMm: 4000 }, { maxTargets: 1 }))).toBe(
      "1 enemy within 4 m of the target",
    );
    expect(areaText(area({ type: "Cone", radiusMm: 8000, angleDegrees: 90, aim: "Facing" }))).toBe(
      "up to 3 enemies in a 90° cone 8 m long in front of you",
    );
    expect(areaText(area({ type: "Line", lengthMm: 10_000, widthMm: 2000, aim: "Target" }))).toBe(
      "up to 3 enemies in a line 10 m long and 2 m wide toward the target",
    );
    expect(areaText(area({ type: "Chain", jumpRadiusMm: 6000 }))).toBe(
      "up to 3 enemies, jumping up to 6 m from one to the next",
    );
    // A chain has no radius.
    expect(() =>
      fillTooltip("{radius}", spell({ area: area({ type: "Chain", jumpRadiusMm: 6000 }) })),
    ).toThrow(/no value for \{radius\}/);
  });

  it("reads resource gains, gain rates and purges (Gladiator step f)", () => {
    const row = spell({
      effects: [
        { type: "GainResource", resource: "LifeEssence", amount: 1500 },
        {
          type: "Proc",
          on: "OnParry",
          durationMs: 2000,
          effects: [{ type: "GainResource", resource: "Mana", amount: 3 }],
        },
        {
          type: "ResourceRates",
          resource: "Mana",
          durationMs: 2000,
          gainPercent: -50,
          regenPercent: 0,
          pauseDecay: false,
        },
        {
          type: "ResourceRates",
          resource: "Mana",
          durationMs: 2000,
          gainPercent: 0,
          regenPercent: 50,
          pauseDecay: false,
        },
        {
          type: "Purge",
          types: ["Magic"],
          priority: ["Buffs"],
          max: 2,
          order: "Newest",
        },
        { type: "Purge", types: ["Magic"], priority: ["Shields"] },
      ],
    });
    // A gain names its resource from the data; a proc's gain is read too.
    expect(fillTooltip("{gain}; {gain.2}", row)).toBe("1,500 Life Essence; 3 Mana");
    expect(fillTooltip("{rate}", row)).toBe("50%");
    // A regeneration change is not a gain rate.
    expect(() => fillTooltip("{rate.4}", row)).toThrow(/no value for \{rate\.4\}/);
    // What a purge takes (its priority tiers) and its order, from the data.
    expect(fillTooltip("{purge}; {purge.6}", row)).toBe(
      "2 Magic buffs newest first; every Magic shield at random",
    );
    expect(
      fillTooltip(
        "{purge}",
        spell({
          effects: [{ type: "Purge", types: ["Magic"], priority: ["Buffs"], max: 1 }],
        }),
      ),
    ).toBe("1 Magic buff at random");
    expect(
      fillTooltip(
        "{purge}",
        spell({
          effects: [
            {
              type: "Purge",
              types: ["Magic"],
              priority: ["Shields", "HealsOverTime", "Buffs"],
              max: 1,
            },
          ],
        }),
      ),
    ).toBe("1 Magic shield, heal over time or buff, in that order, at random");
  });

  it("reads a conditional's amounts and categories and a cast gate's thresholds", () => {
    const row = spell({
      conditions: [
        {
          type: "Any",
          conditions: [
            { type: "TargetHealthAbove", percent: 85 },
            { type: "TargetHealthBelow", percent: 15 },
          ],
        },
      ],
      effects: [
        {
          type: "Conditional",
          condition: { type: "TargetStunned" },
          then: [
            { type: "Damage", amount: 4000, categories: ["Shadow"] },
            { type: "Damage", amount: 500, categories: ["Physical"] },
          ],
          else: [{ type: "Heal", amount: 1200 }],
        },
        {
          type: "Conditional",
          condition: { type: "Empowered" },
          then: [{ type: "Damage", amount: 700, categories: ["Arcane"] }],
          else: [],
        },
      ],
    });
    expect(
      fillTooltip("above {above} or below {below}: {then} {category.1}, else {else}", row),
    ).toBe("above 85% or below 15%: 4,500 Shadow and Physical, else 1,200");
    expect(fillTooltip("{then.2} {category.2}; all {category}", row)).toBe(
      "700 Arcane; all Shadow, Physical and Arcane",
    );
    expect(() => fillTooltip("{else.2}", row)).toThrow(/no value for \{else\.2\}/);
    expect(() => fillTooltip("{above}", spell())).toThrow(/no value for \{above\}/);
    expect(() => fillTooltip("{below}", spell())).toThrow(/no value for \{below\}/);
  });

  it("reads a branch's resource gain and a finisher's growth and steps (Nightblade step a)", () => {
    const gains = spell({
      effects: [
        {
          type: "Conditional",
          condition: { type: "CasterHasAura", ability: "mend" },
          then: [{ type: "GainResource", resource: "Dread", amount: 40 }],
          else: [{ type: "GainResource", resource: "Dread", amount: 20 }],
        },
      ],
    });
    expect(fillTooltip("{else}, or {then} under it", gains)).toBe(
      `20 ${resourceLabel("Dread")}, or 40 ${resourceLabel("Dread")} under it`,
    );
    const finisher = spell({
      spendAll: { resource: "Dread", min: 40 },
      effects: [
        { type: "Damage", amount: 0, perSpent: 60, categories: ["Physical"] },
        {
          type: "DamageOverTime",
          amount: 0,
          perSpent: 12,
          durationMs: 12_000,
          tickIntervalMs: 2_000,
          categories: ["Shadow"],
        },
        {
          type: "ApplyCC",
          category: "Stun",
          durationMs: 3_000,
          perSpentSteps: [
            { atLeast: 70, addMs: 1_000 },
            { atLeast: 100, addMs: 2_000 },
          ],
          breaks: { type: "Never" },
          dr: "Stun",
        },
      ],
    });
    const dread = resourceLabel("Dread");
    expect(fillTooltip("{per_spent}; {per_spent.2}", finisher)).toBe(
      `60 per ${dread} spent; 72 per ${dread} spent`,
    );
    expect(fillTooltip("{duration.3}, rising to {steps}", finisher)).toBe(
      `3 seconds, rising to 4 seconds at 70 ${dread} and 5 seconds at 100 ${dread}`,
    );
    // Not a finisher: no growth or steps to read.
    const plain = spell({
      effects: [{ type: "Damage", amount: 0, perSpent: 60, categories: ["Physical"] }],
    });
    expect(() => fillTooltip("{per_spent}", plain)).toThrow(/no value for \{per_spent\}/);
    expect(() => fillTooltip("{steps}", plain)).toThrow(/no value for \{steps\}/);
  });

  it("reads stealth, links, teleports, regeneration and zones (Nightblade step f)", () => {
    const row = spell({
      combatCooldownMs: 120_000,
      effects: [
        {
          type: "ResourceRates",
          resource: "Mana",
          durationMs: 2000,
          gainPercent: 0,
          regenPercent: -50,
          pauseDecay: false,
        },
        { type: "Teleport", to: "BehindTarget", offsetMm: 1500 },
        {
          type: "Link",
          durationMs: 6000,
          redirect: { percent: 30, stage: "AfterReductions", to: "Caster" },
        },
        {
          type: "Stealth",
          combatDurationMs: 6000,
          detectionMm: 2500,
          graceMs: 1000,
          speedPercent: -15,
        },
        {
          type: "ResourceRates",
          resource: "Mana",
          durationMs: 2000,
          gainPercent: 50,
          regenPercent: 0,
          pauseDecay: false,
        },
        { type: "Teleport", to: "Point" },
        { type: "Link", durationMs: 6000, share: true },
        {
          type: "Stealth",
          combatDurationMs: 6000,
          detectionMm: 2500,
          graceMs: 0,
          speedPercent: 0,
        },
      ],
    });
    expect(
      fillTooltip(
        "{regen}, {offset}, {redirect}, {detection}, {grace}, {combat_duration}, {percent}, {combat_cooldown}",
        row,
      ),
    ).toBe("50%, 1.5 m, 30%, 2.5 m, 1 second, 6 seconds, 15%, 2 minutes");
    for (const token of ["regen.5", "offset.6", "redirect.7", "grace.8", "percent.8"])
      expect(() => fillTooltip(`{${token}}`, row), token).toThrow(/no value/);
    expect(() => fillTooltip("{combat_cooldown}", spell())).toThrow(/no value/);
    // A zone's time and the percent of its first rule effect with one.
    const zone = spell({
      area: area(
        { type: "AtPoint", radiusMm: 6000 },
        {
          affects: "Allies",
          zoneMs: 6000,
          zoneEffects: [
            { type: "Heal", amount: 5 },
            { type: "DamageTaken", percent: -25, durationMs: 1000 },
          ],
        },
      ),
    });
    expect(fillTooltip("{zone}: {area} take {zone_percent} less damage", zone)).toBe(
      "6 seconds: up to 3 allies within 6 m of the point take 25% less damage",
    );
    expect(() => fillTooltip("{zone}", row)).toThrow(/no value/);
    expect(() =>
      fillTooltip(
        "{zone_percent}",
        spell({
          area: area({ type: "AtPoint", radiusMm: 6000 }, { zoneMs: 6000 }),
        }),
      ),
    ).toThrow(/no value/);
  });

  it("reads a proc's shield share, cap, reach and time, and a splash (Sunwarden step f)", () => {
    const row = spell({
      effects: [
        {
          type: "Proc",
          on: "OnDamageDealt",
          category: "Radiant",
          to: "LowestHealthAlly",
          rangeMm: 12_000,
          effects: [
            {
              type: "Shield",
              amount: 0,
              durationMs: 8000,
              scale: { type: "Trigger", percent: 20 },
              stack: "Add",
              maxPercent: 20,
            },
          ],
        },
        {
          type: "ModifyAbilities",
          durationMs: 15_000,
          abilities: [],
          splash: { radiusMm: 3000, maxTargets: 2, percent: 50 },
        },
        {
          type: "Proc",
          on: "OnHitTaken",
          effects: [{ type: "GainResource", resource: "Mana", amount: 5 }],
        },
        {
          type: "Shield",
          amount: 1000,
          durationMs: 4000,
          stack: "Add",
          maxPercent: 30,
        },
      ],
    });
    expect(
      fillTooltip("{share}, {reach}, {proc_duration}, {stack_cap.1}, {stack_cap.4}", row),
    ).toBe(
      "20%, 12 m, 8 seconds, 20% of the bearer's maximum health, 30% of the bearer's maximum health",
    );
    expect(fillTooltip("each blow deals {splash}", row)).toBe(
      "each blow deals 50% of its damage to up to 2 more enemies within 3 m of its target",
    );
    for (const token of [
      "share.3",
      "share.4",
      "reach.3",
      "proc_duration.3",
      "stack_cap.2",
      "splash.1",
    ])
      expect(() => fillTooltip(`{${token}}`, row), token).toThrow(/no value/);
  });

  it("reads a finisher's refund (the user's decision 2026-12-14)", () => {
    const row = spell({
      spendAll: {
        resource: "Dread",
        min: 40,
        refund: { resource: "Energy", amount: 1, per: 4 },
      },
    });
    expect(fillTooltip("Gives back {refund}.", row)).toBe("Gives back 1 Energy per 4 Dread spent.");
    expect(() =>
      fillTooltip("{refund}", spell({ spendAll: { resource: "Dread", min: 40 } })),
    ).toThrow(/no value/);
    expect(() => fillTooltip("{refund}", spell({}))).toThrow(/no value/);
  });

  it("reads summons' numbers, a telegraph's delay and a branch's control time (Necromancer step f)", () => {
    // The melee fixture's Ghoul: a guard share and a cap Test Command raises.
    const ghoul = UNITS.find((unit) => unit.id === "test_ghoul");
    expect(ghoul?.guard?.percent).toBeGreaterThan(0);
    const raise = ghoul?.capRaisedBy?.[0];
    expect(raise?.ability).toBe("test_command");
    const row = spell({
      class: "test_melee",
      summons: { unit: "test_ghoul", atLeast: 0, consume: 3 },
      area: {
        shape: { type: "AroundSummon", unit: "test_ghoul", radiusMm: 5000 },
        affects: "Enemies",
        maxTargets: 3,
        delayMs: 500,
      },
      effects: [
        {
          type: "Summon",
          unit: "test_ghoul",
          count: 2,
          at: "Target",
          cost: { resource: "Souls", amount: 1 },
          minTotal: 2,
        },
        {
          type: "CommandSummons",
          unit: "test_ghoul",
          order: "Guard",
          durationMs: 8000,
          swingPercent: 50,
          max: 2,
          withinMm: 4000,
          mark: true,
        },
        {
          type: "Conditional",
          condition: { type: "SummonWithin", unit: "test_ghoul", withinMm: 5000 },
          then: [
            {
              type: "ApplyCC",
              category: "Stun",
              durationMs: 3000,
              breaks: { type: "Never" },
              dr: "Stun",
            },
          ],
          else: [
            {
              type: "ApplyCC",
              category: "Stun",
              durationMs: 2500,
              breaks: { type: "Never" },
              dr: "Stun",
            },
          ],
        },
      ],
    });
    expect(
      fillTooltip(
        "{consume}, {delay}, {count.1}, {count.2}, {summon_cost}, {least}, {swing}, {within.2}, {within.3}, {guard}, {then}, {else}",
        row,
      ),
    ).toBe(
      `3, 0.5 seconds, 2, 2, 1 Soul, 2, 50%, 4 m, 5 m, ${ghoul?.guard?.percent}%, 3 seconds, 2.5 seconds`,
    );
    expect(fillTooltip("{cap_raise}", spell({ id: "test_command", class: "test_melee" }))).toBe(
      String(raise?.add),
    );
    // Two Souls read plural; every-summon consumption reads "all".
    const paid = spell({
      summons: { unit: "test_ghoul", atLeast: 0, consume: "all" },
      effects: [
        {
          type: "Summon",
          unit: "test_ghoul",
          count: 1,
          at: "Caster",
          cost: { resource: "Souls", amount: 2 },
        },
      ],
    });
    expect(fillTooltip("{consume}: {summon_cost}", paid)).toBe("all: 2 Souls");
    for (const token of [
      "consume",
      "delay",
      "cap_raise",
      "count",
      "summon_cost",
      "least",
      "swing",
      "within",
      "guard",
    ])
      expect(() => fillTooltip(`{${token}}`, spell({})), token).toThrow(/no value/);
  });

  it("reads anchors, cast gains, zone rules, thresholds and ability changes (Riftcaller step f)", () => {
    // The Tear of the registry and Brimming's threshold, from the tables.
    const tear = ANCHORS.find((anchor) => anchor.id === "tear");
    expect(tear?.class).toBe("riftcaller");
    const raise = tear?.capRaisedBy[0];
    expect(raise?.ability).toBe("seamrend");
    const opener = spell({
      id: "score_the_air",
      class: "riftcaller",
      effects: [{ type: "OpenAnchor", anchor: "tear", at: "Point" }],
    });
    expect(fillTooltip("{anchor_life}, {anchor_cap}, {cast_gain}", opener)).toBe(
      `${(tear?.lifetimeMs ?? 0) / 1000} seconds, ${tear?.cap}, 10 Flux`,
    );
    // An ability using the kind reads its reach; one raising the cap reads
    // the raised cap.
    const user = spell({
      id: "misplace",
      class: "riftcaller",
      anchor: {
        kind: "tear",
        pick: "Newest",
        withinMm: 20_000,
        from: "Target",
        consume: true,
        required: true,
      },
    });
    expect(fillTooltip("{anchor_within}, {anchor_cap}", user)).toBe(`20 m, ${tear?.cap}`);
    expect(fillTooltip("{anchor_cap}", spell({ id: "seamrend", class: "riftcaller" }))).toBe(
      String((tear?.cap ?? 0) + (raise?.add ?? 0)),
    );
    // Another class's ability finds no Tear of its own.
    expect(() => fillTooltip("{anchor_cap}", spell({ id: "seamrend", class: "test" }))).toThrow(
      /no value/,
    );
    // A zone's rule numbers.
    const zone = spell({
      area: {
        shape: { type: "AtPoint", radiusMm: 5000 },
        affects: "Both",
        maxTargets: 3,
        zoneMs: 6000,
        zoneIntervalMs: 2000,
        zoneEffects: [
          { type: "DamageTaken", percent: -20, durationMs: 1000 },
          { type: "MovementSpeed", percent: -40, durationMs: 1000 },
          { type: "Damage", amount: 1200, categories: ["Arcane"] },
        ],
      },
    });
    expect(fillTooltip("{zone_damage}, {zone_each}, {zone_slow}, {zone_percent}", zone)).toBe(
      "1,200, every 2 seconds, 40%, 20%",
    );
    // A zone that speeds units up has no slow to name.
    const haste = spell({
      area: {
        ...zone.area,
        zoneEffects: [{ type: "MovementSpeed", percent: 30, durationMs: 1000 }],
      } as SpellArea,
    });
    expect(() => fillTooltip("{zone_slow}", haste)).toThrow(/no value/);
    // A passive ability's threshold.
    expect(fillTooltip("{threshold}", spell({ id: "brimming", class: "riftcaller" }))).toBe(
      "80 Flux",
    );
    // An ability change's numbers, without their signs.
    const change = spell({
      effects: [
        { type: "ModifyAbilities", durationMs: 1000, amountPercent: 15 },
        {
          type: "ModifyAbilities",
          durationMs: 12_000,
          resource: "Flux",
          costPercent: -50,
        },
        {
          type: "ModifyAbilities",
          durationMs: 12_000,
          abilities: ["pulse"],
          cooldownMs: 4000,
        },
      ],
    });
    expect(fillTooltip("{bonus}, {cost_change}, {cooldown_to}", change)).toBe(
      "15%, 50%, 4 seconds",
    );
    expect(fillTooltip("{cost_change.2}, {cooldown_to.3}", change)).toBe("50%, 4 seconds");
    for (const token of [
      "anchor_life",
      "anchor_cap",
      "anchor_within",
      "cast_gain",
      "zone_damage",
      "zone_each",
      "zone_slow",
      "threshold",
      "bonus",
      "cost_change",
      "cooldown_to",
    ])
      expect(() => fillTooltip(`{${token}}`, spell({})), token).toThrow(/no value/);
  });

  it("reads a strain's spreading, a zone's damage, a per-aura growth and a proc's percent (PlagueDoctor step f)", () => {
    const strain = spell({
      spread: { everyMs: 3000, radiusMm: 5000, maxHosts: 3, copyMaxMs: 5000 },
      effects: [
        {
          type: "Damage",
          amount: 4200,
          categories: ["Poison"],
          scale: { perAura: 900, auras: ["toxic_dart"], max: 6000 },
        },
        {
          type: "ModifyAbilities",
          durationMs: 12000,
          abilities: ["toxic_dart"],
          spread: { everyMs: 1000, radiusMm: 8000 },
        },
        {
          type: "ModifyAbilities",
          durationMs: 12000,
          resource: "Toxicity",
          costPercent: -50,
        },
        {
          type: "Proc",
          durationMs: 8000,
          on: "OnHitTaken",
          to: "Other",
          effects: [{ type: "DamageDone", percent: -20, durationMs: 4000 }],
        },
      ] as Effect[],
      area: {
        shape: { type: "AtPoint", radiusMm: 6000 },
        affects: "Enemies",
        maxTargets: 3,
        zoneMs: 8000,
        zoneEffects: [{ type: "Damage", amount: 450, categories: ["Poison"] }],
      } as SpellArea,
    });
    expect(
      fillTooltip(
        "{spread}; {copy}; {zone_damage}; {per_aura}; {jump}; {cost_cut}; {proc_percent}",
        strain,
      ),
    ).toBe(
      "every 3 seconds within 5 m, on at most 3 enemies at once; 5 seconds; 450; 900; every second within 8 m; 50%; 20%",
    );
    // A reach-only change reads its reach alone; one pulse a second reads
    // as "every second".
    const wider = spell({
      spread: { everyMs: 1000, radiusMm: 2500, maxHosts: 1 },
      effects: [
        {
          type: "ModifyAbilities",
          durationMs: 1000,
          abilities: ["toxic_dart"],
          spread: { radiusMm: 8000 },
        },
      ] as Effect[],
    });
    expect(fillTooltip("{spread}; {jump}", wider)).toBe(
      "every second within 2.5 m, on at most 1 enemy at once; within 8 m",
    );
    for (const token of [
      "spread",
      "copy",
      "zone_damage",
      "per_aura",
      "jump",
      "cost_cut",
      "proc_percent",
    ])
      expect(() => fillTooltip(`{${token}}`, spell({})), token).toThrow(/no value/);
    // A spread without a copy cap has no {copy}.
    expect(() => fillTooltip("{copy}", wider)).toThrow(/no value/);
    // A zero reads as no change, as in the loader (`tooltip.rs`): a
    // spread of 0 ms and 0 m and a cost change of 0% fill nothing.
    const zeros = spell({
      effects: [
        {
          type: "ModifyAbilities",
          durationMs: 1000,
          abilities: ["toxic_dart"],
          costPercent: 0,
          spread: { everyMs: 0, radiusMm: 0 },
        },
      ] as Effect[],
    });
    for (const token of ["jump", "cost_cut"])
      expect(() => fillTooltip(`{${token}}`, zeros), token).toThrow(/no value/);
  });

  it("reads health costs, zone heals, leeches, links, shield refunds, paid costs and transfers (Bloodbinder step f)", () => {
    const blood = spell({
      resource: "None",
      cost: 0,
      healthCost: 1800,
      effects: [
        { type: "Damage", amount: 1800, categories: ["Blood"], leechPercent: 50 },
        {
          type: "Link",
          share: true,
          echoPercent: 40,
          reachMm: 40_000,
          leash: { rangeMm: 40_000, breakMs: 3000 },
        },
        {
          type: "Shield",
          amount: 6000,
          durationMs: 8000,
          onDepleted: {
            to: "Caster",
            effects: [{ type: "GainResource", resource: "Blood", amount: 10 }],
          },
        },
        {
          type: "ModifyAbilities",
          durationMs: 6000,
          payHealthIn: { resource: "Blood", perPercent: 1 },
        },
        {
          type: "Cleanse",
          types: ["Magic"],
          includeControl: false,
          max: 2,
          transferPercent: 50,
        },
      ] as Effect[],
      area: {
        shape: { type: "AtPoint", radiusMm: 5000 },
        affects: "Allies",
        maxTargets: 3,
        zoneMs: 6000,
        zoneIntervalMs: 1000,
        zoneEffects: [{ type: "Heal", amount: 750 }],
      } as SpellArea,
    });
    expect(
      fillTooltip(
        "{health_cost}; {zone_heal}; {leech}; {echo}; {reach}; {leash}; {leash_time}; {depleted_gain}; {pay_rate}; {cleanse_max}; {transfer}",
        blood,
      ),
    ).toBe(
      "1,800 health; 750; 50%; 40%; 40 m; 40 m; 3 seconds; 10 Blood; 1 Blood per 1% of health; 2; 50%",
    );
    // A cost in a resource is not a health cost; no effect, no value.
    for (const token of [
      "health_cost",
      "zone_heal",
      "leech",
      "echo",
      "leash_time",
      "depleted_gain",
      "pay_rate",
      "cleanse_max",
      "transfer",
    ])
      expect(() => fillTooltip(`{${token}}`, spell({})), token).toThrow(/no value/);
    // A link without a leash or reach has neither; a shield without a
    // refund and a cleanse that moves nothing fill nothing.
    const bare = spell({
      effects: [
        { type: "Link", redirect: { percent: 20, stage: "BeforeReductions", to: "Caster" } },
        { type: "Shield", amount: 100, durationMs: 1000 },
        { type: "Cleanse", types: ["Magic"] },
      ] as Effect[],
    });
    for (const token of [
      "leash",
      "leash_time",
      "reach",
      "echo",
      "depleted_gain",
      "transfer",
      "cleanse_max",
    ])
      expect(() => fillTooltip(`{${token}}`, bare), token).toThrow(/no value/);
  });

  it("reads zone pulls, lingering slows and dispels, shield breaks and cleanse rewards (Tidesinger step f)", () => {
    const tide = spell({
      dispel: "Magic",
      effects: [
        {
          type: "Shield",
          amount: 5400,
          durationMs: 8000,
          onDepleted: {
            to: "Bearer",
            effects: [{ type: "MovementSpeed", percent: 30, durationMs: 3000 }],
          },
        },
        {
          type: "Cleanse",
          types: ["Magic", "Poison"],
          includeControl: false,
          max: 3,
          onEach: [
            { to: "Bearer", effects: [{ type: "Heal", amount: 900 }] },
            { to: "Caster", effects: [{ type: "GainResource", resource: "Cadence", amount: 5 }] },
          ],
        },
      ] as Effect[],
      area: {
        shape: { type: "AtPoint", radiusMm: 7000 },
        affects: "Enemies",
        maxTargets: 3,
        zoneMs: 6000,
        zoneEffects: [
          { type: "MovementSpeed", percent: -50, durationMs: 1000 },
          { type: "ApplyCC", control: "Root", durationMs: 2000 },
          { type: "Pull", to: "Centre", distanceMm: 3000, durationMs: 300 },
        ],
      } as SpellArea,
    });
    expect(
      fillTooltip(
        "{zone_linger}; {zone_control}; {zone_pull}; {zone_dispel}; {depleted_percent}; {depleted_time}; {cleanse_heal}; {cleanse_gain.2}",
        tide,
      ),
    ).toBe("1 second; 2 seconds; 3 m; Magic; 30%; 3 seconds; 900; 5 Cadence");
    // Nothing of the kind, no value.
    for (const token of [
      "zone_linger",
      "zone_control",
      "zone_pull",
      "zone_dispel",
      "depleted_percent",
      "depleted_time",
      "cleanse_heal",
      "cleanse_gain",
    ])
      expect(() => fillTooltip(`{${token}}`, spell({})), token).toThrow(/no value/);
    // A zone that only speeds units up lingers no slow; one without a
    // dispel type names none; a shield whose break gives a resource and a
    // cleanse that gives nothing per effect fill neither.
    const bare = spell({
      effects: [
        {
          type: "Shield",
          amount: 100,
          durationMs: 1000,
          onDepleted: {
            to: "Caster",
            effects: [{ type: "GainResource", resource: "Blood", amount: 10 }],
          },
        },
        { type: "Cleanse", types: ["Magic"], max: 1 },
      ] as Effect[],
      area: {
        shape: { type: "AtPoint", radiusMm: 5000 },
        affects: "Allies",
        maxTargets: 3,
        zoneMs: 6000,
        zoneEffects: [{ type: "MovementSpeed", percent: 30, durationMs: 1000 }],
      } as SpellArea,
    });
    for (const token of [
      "zone_linger",
      "zone_control",
      "zone_pull",
      "zone_dispel",
      "depleted_percent",
      "depleted_time",
      "cleanse_heal",
      "cleanse_gain",
    ])
      expect(() => fillTooltip(`{${token}}`, bare), token).toThrow(/no value/);
  });

  it("reads relays, pulse gains, proc cooldowns and a companion's guard (Wildkeeper step f)", () => {
    // A fallback relay's reach from the companion; an `Always` one has
    // none of its own.
    const relayed = spell({
      relay: { unit: "rootbound_hound", mode: "Fallback", rangeMm: 15_000 },
    });
    expect(fillTooltip("{relay}", relayed)).toBe("15 m");
    expect(() =>
      fillTooltip("{relay}", spell({ relay: { unit: "rootbound_hound", mode: "Always" } })),
    ).toThrow(/no value/);
    // The pulse gain the class's rules name for the ability (Seedbloom's,
    // from the tables), none for another ability of the class.
    const essence = CLASSES.find((row) => row.id === "wildkeeper")?.resources[0];
    const gain = essence?.tickGains?.[0];
    expect(gain?.ability).toBe("seedbloom");
    expect(fillTooltip("{tick_gain}", spell({ id: "seedbloom", class: "wildkeeper" }))).toBe(
      `${gain?.amount} Life Essence`,
    );
    expect(() =>
      fillTooltip("{tick_gain}", spell({ id: "briarcut", class: "wildkeeper" })),
    ).toThrow(/no value/);
    // A proc's internal cooldown; a guard share on a companion's order by
    // target, as on a guard order.
    const hound = UNITS.find((unit) => unit.id === "rootbound_hound");
    expect(hound?.guard?.percent).toBeGreaterThan(0);
    const procs = spell({
      effects: [
        {
          type: "Proc",
          on: "OnPetHit",
          to: "Other",
          cooldownMs: 6000,
          effects: [{ type: "MovementSpeed", percent: -50, durationMs: 3000 }],
        },
        { type: "CommandSummons", unit: "rootbound_hound", order: "ByTarget" },
      ] as Effect[],
    });
    expect(fillTooltip("{proc_cooldown}; {guard}; {guard.2}", procs)).toBe(
      `6 seconds; ${hound?.guard?.percent}%; ${hound?.guard?.percent}%`,
    );
    for (const token of ["relay", "tick_gain", "proc_cooldown", "guard"])
      expect(() => fillTooltip(`{${token}}`, spell({})), token).toThrow(/no value/);
  });

  it("reads a summoned unit's lifetime, mirror share and leash from the registry", () => {
    // Every unit of the table fills what it has (synthetic summons, the
    // registry's own numbers).
    expect(UNITS.length).toBeGreaterThan(0);
    for (const unit of UNITS) {
      const row = spell({
        effects: [{ type: "Summon", unit: unit.id, count: 1, at: "Target" }],
      });
      if (unit.lifetimeMs > 0)
        expect(fillTooltip("{lifetime}", row)).toBe(formatTime(unit.lifetimeMs));
      else expect(() => fillTooltip("{lifetime}", row), unit.id).toThrow(/no value/);
      expect(fillTooltip("{leash.1}", row)).toBe(formatDistance(unit.leashMm));
      if (unit.mirrorPercent !== undefined)
        expect(fillTooltip("{mirror}", row)).toBe(`${unit.mirrorPercent}%`);
      else expect(() => fillTooltip("{mirror}", row), unit.id).toThrow(/no value/);
    }
    expect(UNITS.some((unit) => unit.mirrorPercent !== undefined)).toBe(true);
    // An unknown unit has none, and no summon none either.
    const stray = spell({
      effects: [{ type: "Summon", unit: "nobody", count: 1, at: "Target" }],
    });
    for (const token of ["lifetime", "mirror", "leash"])
      expect(() => fillTooltip(`{${token}}`, stray), token).toThrow(/no value/);
  });

  it("reads a class gain an ability's aura turns on, from the class table", () => {
    // Synthetic ids, so no shipped class's rule matches (a fixture class
    // with such a rule is read below from the table itself).
    expect(() => fillTooltip("{aura_gain}", spell({ class: "test" }))).toThrow(
      /no value for \{aura_gain\}/,
    );
    expect(() => fillTooltip("{aura_gain}", spell({ class: null }))).toThrow(/no value/);
    // Every rule the table carries fills its ability's placeholder.
    let read = 0;
    for (const row of CLASSES) {
      for (const resource of row.resources) {
        for (const gain of resource.auraGains ?? []) {
          const owner = TABLE.find((entry) => entry.id === gain.ability);
          if (!owner || owner.class !== row.id) continue;
          expect(fillTooltip("{aura_gain}", owner), gain.ability).toBe(
            `${formatAmount(gain.amount)} ${resourceLabel(resource.id)}`,
          );
          read += 1;
        }
      }
    }
    expect(read).toBeGreaterThan(0);
  });

  it("refuses unknown placeholders, missing values and effects the spell lacks", () => {
    expect(() => fillTooltip("{nonsense}", spell())).toThrow(/unknown tooltip placeholder/);
    expect(() => fillTooltip("{damage}", spell())).toThrow(/no value for \{damage\}/);
    expect(() => fillTooltip("{duration}", spell())).toThrow(/no value/);
    expect(() => fillTooltip("{area}", spell())).toThrow(/no value for \{area\}/);
    expect(() => fillTooltip("{cast}", spell({ castMs: 0 }))).toThrow(/no value for \{cast\}/);
    expect(() => fillTooltip("{cost}", spell({ resource: "None", cost: 0 }))).toThrow(/no value/);
    const row = spell({ effects: [{ type: "Heal", amount: 9 }] });
    expect(() => fillTooltip("{heal.2}", row)).toThrow(/names no effect/);
    expect(() => fillTooltip("{heal.0}", row)).toThrow(/names no effect/);
    expect(() => fillTooltip("{damage.1}", row)).toThrow(/no value for \{damage\.1\}/);
    expect(() => fillTooltip("{range.1}", row)).toThrow(/the ability's/);
    // Braces pair only around a placeholder, as the loader checks.
    expect(() => fillTooltip("Heals}", row)).toThrow(/brace without its pair/);
    expect(() => fillTooltip("Heals {heal", row)).toThrow(/brace without its pair/);
    // A percentage only from the kinds the loader allows.
    expect(() =>
      fillTooltip(
        "{percent}",
        spell({
          effects: [{ type: "Cleanse", types: ["Magic"], transferPercent: 50 }],
        }),
      ),
    ).toThrow(/no value for \{percent\}/);
    // A total never adds damage and healing over time; a number names one.
    const both = spell({
      effects: [
        {
          type: "DamageOverTime",
          amount: 10,
          durationMs: 2000,
          tickIntervalMs: 1000,
          categories: ["Poison"],
        },
        {
          type: "HealOverTime",
          amount: 5,
          durationMs: 2000,
          tickIntervalMs: 1000,
        },
      ],
    });
    expect(() => fillTooltip("{total}", both)).toThrow(/mixes damage and healing/);
    expect(fillTooltip("{total.1} and {total.2}", both)).toBe("20 and 10");
    expect(fillTooltip("No placeholders.", row)).toBe("No placeholders.");
  });
});

describe("descriptions and facts", () => {
  it("describe a spell without a template from its effects", () => {
    const row = spell({
      effects: [
        { type: "Damage", amount: 7500, categories: ["Shadow"] },
        stun,
        { type: "MovementSpeed", percent: -50, durationMs: 4000 },
      ],
      area: area({ type: "AroundCaster", radiusMm: 8000 }),
    });
    expect(describeSpell(row)).toBe(
      "Deals 7,500 Shadow damage. Stuns for 1.5 seconds; damage does not break it. " +
        "Movement speed lowered by 50% for 4 seconds. Reaches up to 3 enemies within 8 m of you.",
    );
    // A template wins over the description.
    expect(spellDescription(spell({ ...row, tooltip: "Slam for {damage}." }))).toBe(
      "Slam for 7,500.",
    );
    // A template says who and where itself; without one a ground spell opens
    // with its aim. Charges are the Cooldown fact's.
    const ground = spell({
      target: "Ground",
      groundRadiusMm: 4500,
      charges: 2,
      effects: [{ type: "Damage", amount: 100, categories: ["Shadow"] }],
    });
    expect(spellDescription({ ...ground, tooltip: "Boom." })).toBe("Boom.");
    expect(spellDescription(ground)).toBe("Ground target, radius 4.5 m. Deals 100 Shadow damage.");
    expect(spellFacts(ground)[2]).toEqual({ label: "Cooldown", value: "1 s · 2 charges" });
  });

  it("describe finishers, scalings, branches, telegraphs and zones from the data", () => {
    const finisher = spell({
      spendAll: { resource: "Momentum", min: 3 },
      effects: [{ type: "Damage", amount: 0, categories: ["Physical"], perSpent: 600 }],
    });
    expect(describeSpell(finisher)).toBe("Deals 600 per Momentum spent Physical damage.");
    const branch = spell({
      effects: [
        {
          type: "Conditional",
          condition: { type: "TargetStunned" },
          then: [{ type: "Heal", amount: 1200 }],
          else: [],
        },
      ],
    });
    expect(describeSpell(branch)).toBe("When its condition holds: Heals for 1,200.");
    const telegraph = spell({
      effects: [{ type: "Damage", amount: 1500, categories: ["Shadow"] }],
      area: area({ type: "AtPoint", radiusMm: 5000 }, { delayMs: 1000, zoneMs: 6000 }),
    });
    expect(describeSpell(telegraph)).toBe(
      "Deals 1,500 Shadow damage. Reaches up to 3 enemies within 5 m of the point after 1 second. " +
        "Leaves a zone for 6 seconds.",
    );
    // Abilities a template must explain say nothing rather than guess.
    expect(describeSpell(spell({ effects: [{ type: "RefreshAura", ability: "pulse" }] }))).toBe("");
  });

  it("give every spell the same facts in the same order", () => {
    const row = spell({
      dispel: "Poison",
      effects: [
        stun,
        {
          type: "Knockback",
          from: "Caster",
          distanceMm: 8000,
          durationMs: 300,
        },
      ],
      area: area({ type: "AroundCaster", radiusMm: 8000 }),
    });
    expect(spellFacts(row)).toEqual([
      { label: "Cost", value: "7 Mana" },
      { label: "Cast", value: "2.5 s" },
      { label: "Cooldown", value: "1 s" },
      { label: "Range", value: "7.5 m" },
      { label: "School", value: "Alchemy" },
      { label: "Area", value: "Up to 3 enemies within 8 m of you" },
      { label: "Dispel", value: "Poison" },
      { label: "Diminishing returns", value: "Stun, Displacement" },
    ]);
    const free = spell({
      target: "Self",
      resource: "None",
      cost: 0,
      castMs: 0,
      cooldownMs: 120_000,
      rangeMm: 0,
      school: null,
      charges: 2,
    });
    expect(spellFacts(free)).toEqual([
      { label: "Cost", value: "None" },
      { label: "Cast", value: "Instant" },
      { label: "Cooldown", value: "2 min · 2 charges" },
      { label: "Range", value: "Self" },
      { label: "School", value: "None" },
    ]);
    const channel = spell({
      channel: { pulses: 4, movePercent: 70, follow: true, onComplete: [] },
      castMs: 3000,
    });
    expect(spellFacts(channel)[1]).toEqual({
      label: "Cast",
      value: "Channel 3 s, 4 pulses",
    });
    // Off the global cooldown is part of the Cast fact, from the data; a
    // passive is never cast.
    const cast = (over: Partial<SpellRow>) => spellFacts(spell({ gcd: "Off", ...over }))[1].value;
    expect(cast({ castMs: 0 })).toBe("Instant, off the global cooldown");
    expect(cast({ castMs: 1500 })).toBe("1.5 s, off the global cooldown");
    expect(cast({ castMs: 0, passive: true })).toBe("Passive");
    // An aura nothing dispels says so.
    expect(spellFacts(spell({ dispel: "None", effects: [stun] }))).toContainEqual({
      label: "Dispel",
      value: "Cannot be dispelled",
    });
    // Auras of different types each say what they cover (Interstice: a
    // Magic immunity with an undispellable slow).
    const mixed = spell({
      dispel: "Magic",
      effects: [
        { type: "Immunity", durationMs: 4000, to: ["Damage"] },
        {
          type: "MovementSpeed",
          percent: -50,
          durationMs: 4000,
          dispel: "None",
        },
      ] as Effect[],
    });
    expect(spellFacts(mixed)).toContainEqual({
      label: "Dispel",
      value: "Magic (immunity), Cannot be dispelled (slow)",
    });
    // A ground spell that only opens an anchor shows no radius or area.
    const opener = spell({
      target: "Ground",
      groundRadiusMm: 1000,
      area: area({ type: "AtPoint", radiusMm: 1000 }),
      effects: [{ type: "OpenAnchor", anchor: "tear", at: "Point" }] as Effect[],
    });
    expect(groundTargetText(opener)).toBe("Ground target");
    expect(spellFacts(opener).map((fact) => fact.label)).not.toContain("Area");
    expect(groundTargetText({ ...opener, effects: [stun] })).toBe("Ground target, radius 1 m");
    for (const shipped of TABLE) {
      expect(
        spellFacts(shipped)
          .slice(0, 5)
          .map((fact) => fact.label),
      ).toEqual(["Cost", "Cast", "Cooldown", "Range", "School"]);
    }
  });

  it("read auras and diminishing returns inside conditional branches", () => {
    const branch = spell({
      dispel: "Magic",
      effects: [
        {
          type: "Conditional",
          condition: { type: "TargetStunned" },
          then: [stun],
          else: [
            {
              type: "Knockback",
              from: "Caster",
              distanceMm: 4000,
              durationMs: 300,
            },
          ],
        },
      ],
    });
    const facts = spellFacts(branch);
    expect(facts).toContainEqual({ label: "Dispel", value: "Magic" });
    expect(facts).toContainEqual({
      label: "Diminishing returns",
      value: "Stun, Displacement",
    });
    // A shipped ability whose stun sits in a branch names it too.
    for (const shipped of TABLE) {
      const branched = shipped.effects.some(
        (e) => e.type === "Conditional" && [...e.then, ...e.else].some((x) => x.type === "ApplyCC"),
      );
      if (branched)
        expect(
          spellFacts(shipped).map((fact) => fact.label),
          shipped.id,
        ).toContain("Diminishing returns");
    }
  });

  it("name every cost's resource from the data, never assuming Mana", () => {
    const energy = spell({
      resource: "Energy",
      cost: 30,
      tooltip: "Costs {cost}.",
    });
    expect(costText(energy)).toBe("30 Energy");
    expect(spellDescription(energy)).toBe("Costs 30 Energy.");
    expect(spellFacts(energy)[0]).toEqual({
      label: "Cost",
      value: "30 Energy",
    });
    expect(costText(spell({ healthCost: 3000, resource: "None", cost: 0 }))).toBe("3,000 health");
    expect(costText(spell({ resource: "Souls", cost: 1 }))).toBe("1 Soul");
    expect(costText(spell({ spendAll: { resource: "Momentum", min: 3 } }))).toBe(
      "7 Mana + all Momentum (at least 3)",
    );
    // No shipped spell's cost names Mana unless the data says it costs Mana.
    for (const shipped of TABLE) {
      const cost = spellFacts(shipped)[0].value;
      if (shipped.resource !== "Mana" && shipped.spendAll?.resource !== "Mana")
        expect(cost, shipped.id).not.toMatch(/\bmana\b/i);
    }
  });

  it("fill every shipped template at every playable class's pool", () => {
    const templated = TABLE.filter((row) => row.tooltip);
    expect(templated.length).toBeGreaterThan(0);
    for (const row of TABLE) {
      for (const playable of CLASSES.filter((entry) => entry.playable)) {
        const text = spellDescription(row, contextFor(playable.id));
        expect(text, row.id).not.toMatch(/[{}]/);
      }
    }
  });
});

describe("the no-Mana regression (ADR 0121)", () => {
  it("leaves no resource named in the page's code", () => {
    // The page reads resource names from the data; a typed-in "Mana" was
    // the assumption slice 2.2 removed.
    const sources = import.meta.glob(
      ["../../web/src/**/*.{ts,tsx}", "!../../web/src/generated/**"],
      {
        eager: true,
        query: "?raw",
        import: "default",
      },
    ) as Record<string, string>;
    expect(Object.keys(sources).length).toBeGreaterThan(10);
    for (const [path, text] of Object.entries(sources)) {
      // Code, not its comments.
      const code = text.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\/\/.*$/gm, "");
      expect(code, path).not.toMatch(/["'`]Mana["'`]/);
    }
  });
});
