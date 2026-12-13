// The page's spell tables come from the combat data (ADR 0093): the
// generated table (web/src/generated/spells.js, checked against the data by
// crates/arena-sim/tests/spell_tables.rs) and everything derived from it.
// These tests read the table, never typed-in spell lists or numbers, so
// retuning or adding a spell does not break them.
import { describe, expect, it } from "vitest";
import {
  FALLBACK_SYMBOL,
  iconImage,
  SPELL_ART,
  SPELLS,
} from "../../web/src/domain/abilities/catalog";
import {
  fillTooltip,
  cooldownRulesText,
  groundTargetText,
  sidesText,
} from "../../web/src/domain/abilities/tooltip-template";
import {
  ABILITY_IDS,
  CROWD_CONTROL_TEST_ABILITIES,
  EFFECT_TEST_ABILITIES,
  KIT_ABILITIES,
} from "../../web/src/domain/action-bars/model";
import {
  isValidActiveCast,
  isValidSpellKey,
  SPELL_KEY_LIST,
  type SpellRow,
  spellLabel,
  spellRow,
} from "../../web/src/domain/casting";
import {
  CLASSES,
  DATA_VERSION,
  DEFAULT_CLASS,
  SPELLS as TABLE,
} from "../../web/src/generated/spells.js";

/** The classes the default class includes: the shared arena kit's (ADR 0095). */
const SHARED = CLASSES.find((row) => row.id === DEFAULT_CLASS)?.includes ?? [];
/** A spell of the shared arena kit, or one every playable class has (no
 * class of its own: Break Free, ADR 0104). */
const inSharedKit = (spell: SpellRow) => spell.class === null || SHARED.includes(spell.class);
/** The abilities every playable class closes its kit with (ADR 0104). */
const COMMON = TABLE.filter((spell) => spell.class === null).map((spell) => spell.index);

/** A synthetic spell, so the filler's tests never read shipped numbers. */
function fixture(overrides: Partial<SpellRow> = {}): SpellRow {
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

describe("the generated spell table", () => {
  it("lists every spell once, in index order, with a data version", () => {
    expect(TABLE.length).toBeGreaterThan(0);
    TABLE.forEach((spell, index) => expect(spell.index).toBe(index));
    expect(new Set(TABLE.map((spell) => spell.id)).size).toBe(TABLE.length);
    expect(DATA_VERSION).toMatch(/^[0-9a-f]{16}$/);
    expect(SHARED.length).toBeGreaterThan(0);
    expect(TABLE.some((spell) => spell.class !== null && SHARED.includes(spell.class))).toBe(true);
    // Break Free is shared by every playable class, last (ADR 0104).
    expect(COMMON).toEqual([TABLE.length - 1]);
    expect(TABLE[TABLE.length - 1].id).toBe("break_free");
  });

  it("lists every class in wire order with its kit (ADR 0095)", () => {
    CLASSES.forEach((row, index) => expect(row.index).toBe(index));
    const byId = new Map(CLASSES.map((row) => [row.id, row]));
    const fallback = byId.get(DEFAULT_CLASS);
    expect(fallback?.playable).toBe(true);
    for (const row of CLASSES) {
      for (const spell of row.kit) expect(TABLE[spell]).toBeDefined();
      // A class without a kit cannot be seated.
      if (row.kit.length === 0) expect(row.playable).toBe(false);
      // A kit opens with its included classes' abilities, then its own,
      // then for a playable class the shared ones (ADR 0104).
      const included = row.includes.flatMap((id) =>
        TABLE.filter((spell) => spell.class === id).map((spell) => spell.index),
      );
      const own = TABLE.filter((spell) => spell.class === row.id).map((spell) => spell.index);
      expect(row.kit).toEqual([...included, ...own, ...(row.playable ? COMMON : [])]);
    }
    // The default class knows every spell, as every fighter did before
    // classes, but a test fixture's own (ADR 0099).
    const fixtures = new Set(CLASSES.filter((row) => row.fixture).map((row) => row.id));
    expect(fallback?.kit).toEqual(
      TABLE.filter((spell) => spell.class === null || !fixtures.has(spell.class)).map(
        (spell) => spell.index,
      ),
    );
  });

  it("is the page's one spell list", () => {
    expect(SPELL_KEY_LIST).toEqual(TABLE.map((spell) => spell.id));
    for (const spell of TABLE) {
      expect(isValidSpellKey(spell.id)).toBe(true);
      expect(spellRow(spell.id)).toBe(spell);
      expect(spellLabel(spell.id)).toBe(spell.name);
      // Only spells with a cast time have a cast bar.
      expect(isValidActiveCast({ spell: spell.id, remainingTicks: 1, totalTicks: 2 })).toBe(
        spell.castMs > 0,
      );
    }
    expect(isValidSpellKey("no_such_spell")).toBe(false);
  });

  it("groups the spellbook from the table: the arena kit, then the rest by crowd control", () => {
    const ids = (rows: readonly SpellRow[]) => rows.map((spell) => spell.id);
    const others = TABLE.filter((spell) => !inSharedKit(spell));
    const cc = (spell: SpellRow) => spell.effects.some((effect) => effect.type === "ApplyCC");
    expect(KIT_ABILITIES).toEqual(ids(TABLE.filter(inSharedKit)));
    expect(KIT_ABILITIES).toContain("break_free");
    expect(EFFECT_TEST_ABILITIES).toEqual(ids(others.filter((spell) => !cc(spell))));
    expect(CROWD_CONTROL_TEST_ABILITIES).toEqual(ids(others.filter(cc)));
    expect([...ABILITY_IDS].sort()).toEqual([...SPELL_KEY_LIST].sort());
  });

  it("names, targets and tooltips come from the data", () => {
    for (const spell of TABLE) {
      const meta = SPELLS[spell.id];
      expect(meta.id).toBe(spell.id);
      expect(meta.name).toBe(spell.name);
      expect(Boolean(meta.friendly)).toBe(spell.target !== "Enemy");
      const art = SPELL_ART[spell.id];
      expect(meta.symbol).toBe(art?.symbol ?? FALLBACK_SYMBOL);
      // A ground spell opens with how it is aimed (ADR 0101).
      const text = art ? fillTooltip(art.tooltip, spell) : "";
      const ground = groundTargetText(spell) ?? sidesText(spell);
      const opened = ground ? `${ground}.${text ? ` ${text}` : ""}` : text;
      // Charges and cooldown rules close it (ADR 0114).
      const rules = cooldownRulesText(spell);
      expect(meta.description).toBe(rules ? (opened ? `${opened} ${rules}` : rules) : opened);
      // Every placeholder was filled.
      expect(meta.description).not.toMatch(/[{}]/);
      // A range the text names is the data's.
      if (art?.tooltip.includes("{range}")) {
        expect(meta.description).toContain(`${spell.rangeMm / 1000} m`);
        if (spell.minRangeMm > 0) expect(meta.description).toContain(`${spell.minRangeMm / 1000}–`);
      }
    }
  });
});

describe("painted icons (ADR 0120)", () => {
  it("come from the data's icon ids; a spell without a prepared one shows its symbol", () => {
    // The icons prepared now, by id (both sizes). A kit may name icons
    // before they are painted (ADR 0120), so not every id is here.
    const files = import.meta.glob("../../assets/icons/spells/*.webp", {
      eager: true,
      query: "?url",
      import: "default",
    }) as Record<string, string>;
    const prepared = new Set(
      Object.keys(files)
        .map((path) => /\/([a-z0-9-]+)-128\.webp$/.exec(path)?.[1])
        .filter((id): id is string => !!id && iconImage(id, files) !== undefined),
    );
    expect(TABLE.some((spell) => spell.icon !== null && prepared.has(spell.icon))).toBe(true);
    for (const spell of TABLE) {
      const meta = SPELLS[spell.id];
      expect(meta.symbol.length).toBeGreaterThan(0);
      if (spell.icon !== null && prepared.has(spell.icon)) {
        // Every prepared pair the data names is picked up.
        expect(meta.icon?.x1, spell.id).toContain(`${spell.icon}-128`);
        expect(meta.icon?.x2, spell.id).toContain(`${spell.icon}-256`);
      } else {
        // No id, or named but not prepared yet: the symbol shows.
        expect(meta.icon, spell.id).toBeUndefined();
      }
    }
  });

  it("needs both sizes of the named icon, never a near name", () => {
    const files = {
      "../assets/icons/spells/rift-bolt-128.webp": "a.webp",
      "../assets/icons/spells/rift-bolt-256.webp": "b.webp",
      "../assets/icons/spells/bolt-128.webp": "c.webp",
    };
    expect(iconImage("rift-bolt", files)).toEqual({ x1: "a.webp", x2: "b.webp" });
    expect(iconImage("bolt", files)).toBeUndefined();
    expect(iconImage(null, files)).toBeUndefined();
    expect(iconImage("nova", files)).toBeUndefined();
  });
});

describe("ground spells (ADR 0101)", () => {
  it("say they are aimed at the ground, with the data's radius", () => {
    const ground = TABLE.filter((spell) => spell.target === "Ground");
    expect(ground.length).toBeGreaterThan(0);
    for (const spell of TABLE) {
      // Only a ground spell has a ground radius.
      expect(spell.groundRadiusMm !== null).toBe(spell.target === "Ground");
    }
    for (const spell of ground) {
      const radius = `${(spell.groundRadiusMm ?? 0) / 1000} m`;
      expect(SPELLS[spell.id].description.startsWith(`Ground target, radius ${radius}.`)).toBe(
        true,
      );
      // Not on the default kit: test fixtures only.
      expect(CLASSES.find((row) => row.id === spell.class)?.fixture).toBe(true);
    }
  });

  it("read the radius from the row, not a shipped spell", () => {
    const point = fixture({ target: "Ground", groundRadiusMm: 4500 });
    expect(groundTargetText(point)).toBe("Ground target, radius 4.5 m");
    expect(fillTooltip("Within {radius} of the point.", point)).toBe("Within 4.5 m of the point.");
    expect(groundTargetText(fixture())).toBeUndefined();
    expect(() => fillTooltip("{radius}", fixture())).toThrow(/no value for \{radius\}/);
  });
});

describe("tooltip templates", () => {
  it("say when damage breaks a control, from its data (ADR 0118)", () => {
    const control = (breaks: Extract<SpellRow["effects"][number], { type: "ApplyCC" }>["breaks"]) =>
      fixture({ effects: [{ type: "ApplyCC", category: "Fear", durationMs: 4000, breaks }] });
    expect(fillTooltip("{breaks}", control({ type: "Never" }))).toBe("damage does not break it");
    expect(fillTooltip("{breaks}", control({ type: "AnyDamage" }))).toBe("any damage breaks it");
    expect(fillTooltip("{breaks}", control({ type: "Threshold", percent: 15, graceMs: 500 }))).toBe(
      "it breaks after 0.5 s once damage reaches 15% of their maximum health",
    );
    expect(fillTooltip("{breaks}", control({ type: "Threshold", percent: 20, graceMs: 0 }))).toBe(
      "it breaks once damage reaches 20% of their maximum health",
    );
    expect(() => fillTooltip("{breaks}", fixture())).toThrow(/no value for \{breaks\}/);
  });

  it("fill each placeholder from the spell's data", () => {
    const spell = fixture({
      effects: [
        { type: "Damage", amount: 12, categories: ["Physical"] },
        { type: "Damage", amount: 3, categories: ["Shadow"] },
        { type: "Heal", amount: 9 },
        { type: "Interrupt", lockoutMs: 1000 },
      ],
    });
    expect(
      fillTooltip(
        "{damage} and {heal} within {range}, {cast} cast, {cost} cost, {cooldown}.",
        spell,
      ),
    ).toBe("15 and 9 within 7.5 m, 2.5 s cast, 7 cost, 1 second.");
    expect(fillTooltip("Locked for {lockout}.", spell)).toBe("Locked for 1 second.");
  });

  it("read over-time effects, durations and percentages", () => {
    const dot = fixture({
      effects: [
        {
          type: "DamageOverTime",
          amount: 4,
          durationMs: 6000,
          tickIntervalMs: 2000,
          categories: ["Poison"],
        },
      ],
    });
    expect(fillTooltip("{total} over {duration}, {per_tick} {each}.", dot)).toBe(
      "12 over 6 seconds, 4 every 2 seconds.",
    );
    const hot = fixture({
      effects: [{ type: "HealOverTime", amount: 5, durationMs: 3000, tickIntervalMs: 1000 }],
    });
    expect(fillTooltip("{total}, {per_tick} {each}", hot)).toBe("15, 5 each second");
    const slow = fixture({ effects: [{ type: "MovementSpeed", percent: -35, durationMs: 4000 }] });
    expect(fillTooltip("by {percent} for {duration}", slow)).toBe("by 35% for 4 seconds");
    const stun = fixture({
      effects: [{ type: "ApplyCC", category: "Stun", durationMs: 1500, breaks: { type: "Never" } }],
    });
    expect(fillTooltip("{duration}", stun)).toBe("1.5 seconds");
  });

  it("time a root after a move, not the move, and range from a minimum (ADR 0106)", () => {
    const haul = fixture({
      minRangeMm: 8000,
      rangeMm: 25000,
      effects: [
        { type: "Pull", to: "CasterFront", distanceMm: 25000, durationMs: 300 },
        {
          type: "ApplyCC",
          category: "Root",
          durationMs: 1000,
          breaks: { type: "Threshold", percent: 15, graceMs: 500 },
        },
      ],
    });
    expect(fillTooltip("Rooted for {duration}, {range}.", haul)).toBe(
      "Rooted for 1 second, 8–25 m.",
    );
    // A move alone still has its time.
    const vault = fixture({ effects: [{ type: "Leap", to: "Point", durationMs: 600 }] });
    expect(fillTooltip("{duration}", vault)).toBe("0.6 seconds");
    expect(fillTooltip("{range}", vault)).toBe("7.5 m");
  });

  it("say a two-sided spell takes an enemy or a friend (ADR 0106)", () => {
    expect(sidesText(fixture({ target: "EnemyOrFriendly" }))).toBe("Enemy or friendly target");
    expect(sidesText(fixture({ target: "EnemyOrFriendlyNotSelf" }))).toBe(
      "Enemy or friendly target, not yourself",
    );
    expect(sidesText(fixture())).toBeUndefined();
    expect(SPELLS.test_shadestep.description).toBe("Enemy or friendly target, not yourself.");
  });

  it("name charges, shared cooldowns, kill refunds and free casts from the data (ADR 0114)", () => {
    expect(cooldownRulesText(fixture())).toBeUndefined();
    expect(cooldownRulesText(fixture({ charges: 2 }))).toBe("2 charges.");
    const lunge = TABLE.find((spell) => spell.id === "test_lunge");
    expect(lunge?.sharedCooldown).toBeDefined();
    const shared = lunge?.sharedCooldown;
    const free = lunge?.freeAtAura;
    if (!lunge || !shared || !lunge.refundOnKill || !free) throw new Error("test_lunge rules");
    const partner = TABLE.find((spell) => spell.id === shared.abilities[0]);
    const challenge = TABLE.find((spell) => spell.id === free);
    expect(cooldownRulesText(lunge)).toBe(
      `Leaves ${partner?.name} on cooldown for at least ${shared.ms / 1000} s. ` +
        `Its cost comes back if its target dies within ${lunge.refundOnKill.withinMs / 1000} s. ` +
        `Ignores its cooldown once at a target under your ${challenge?.name}.`,
    );
    const quickdraw = TABLE.find((spell) => spell.id === "test_quickdraw");
    expect(SPELLS.test_quickdraw.description).toContain(`${quickdraw?.charges} charges.`);
  });

  it("refuse unknown placeholders and values the spell lacks", () => {
    expect(() => fillTooltip("{nonsense}", fixture())).toThrow(/unknown tooltip placeholder/);
    expect(() => fillTooltip("{damage}", fixture())).toThrow(/no value for \{damage\}/);
    expect(() => fillTooltip("{duration}", fixture())).toThrow(/no value/);
    expect(fillTooltip("No placeholders.", fixture())).toBe("No placeholders.");
  });
});
