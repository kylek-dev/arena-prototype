import { describe, expect, it } from "vitest";
import { adaptSnapshot, needsImmediateDelivery } from "../../web/src/bridge/snapshot";
import { availability, canActivate } from "../../web/src/domain/abilities/catalog";
import { snapshot, teamSnapshot } from "../ui/fixtures";
import { defaultConfig, validateConfig } from "../../web/src/domain/preferences/schema";
import { CLASSES } from "../../web/src/generated/spells.js";

describe("engine snapshot boundary", () => {
  it("validates roster identity, counts, selection and health", () => {
    const valid = { ...teamSnapshot(3), maxHealth: 100 };
    expect(adaptSnapshot(valid).roster).toHaveLength(6);
    for (const invalid of [
      { ...valid, teamSize: 4 },
      { ...valid, selectedActor: 6 },
      { ...valid, selected: false },
      { ...valid, roster: valid.roster?.slice(1) },
      { ...valid, roster: valid.roster?.map((unit) => ({ ...unit, tag: "Player" })) },
      { ...valid, roster: valid.roster?.map((unit) => ({ ...unit, health: 101 })) },
    ])
      expect(() => adaptSnapshot(invalid)).toThrow();
  });

  it("carries whether the player is in combat, a boolean or absent (rites)", () => {
    const base = { ...teamSnapshot(1), maxHealth: 100 };
    const shown = (inCombat: unknown) =>
      adaptSnapshot({ ...base, player: { ...base.player, inCombat } });
    expect(shown(true).player.inCombat).toBe(true);
    expect(shown(false).player.inCombat).toBe(false);
    // Older engines send nothing.
    expect(shown(undefined).player.inCombat).toBeUndefined();
    for (const bad of [1, 0, "true", null, {}])
      expect(() => shown(bad)).toThrow("Invalid player combat state");
    // Entering or leaving combat reaches the page at once.
    expect(needsImmediateDelivery(shown(false), shown(true))).toBe(true);
    expect(needsImmediateDelivery(shown(true), shown(true))).toBe(false);
  });

  it("carries who else is in combat, and never an unseen enemy's state (ADR 0202)", () => {
    const base = { ...teamSnapshot(2), maxHealth: 100 };
    const shown = (patch: object) =>
      adaptSnapshot({
        ...base,
        roster: base.roster?.map((unit, i) => (i === 3 ? { ...unit, ...patch } : unit)),
      });
    const enemy = (patch: object) => shown(patch).roster?.[3];
    expect(enemy({ inCombat: true })?.inCombat).toBe(true);
    expect(enemy({ inCombat: false })?.inCombat).toBe(false);
    // The engine's "not yours to know", and an engine that said it anyway.
    expect(enemy({ hidden: true, inCombat: null })).not.toHaveProperty("inCombat");
    expect(enemy({ hidden: true, inCombat: true })).not.toHaveProperty("inCombat");
    expect(enemy({})).not.toHaveProperty("inCombat");
    expect(() => enemy({ inCombat: 1 })).toThrow("Invalid unit combat state");
    // Another unit's change reaches the page at once too.
    expect(needsImmediateDelivery(shown({ inCombat: false }), shown({ inCombat: true }))).toBe(
      true,
    );
  });

  it("carries the combat log's feed, checked, and refuses a corrupt one (ADR 0123)", () => {
    const valid = { ...teamSnapshot(1), maxHealth: 100 };
    const hit = {
      id: 3,
      tick: 40,
      kind: "hit",
      actor: 1,
      target: 0,
      amount: 2400,
      source: "spell",
      spell: "rift_bolt",
    };
    expect(adaptSnapshot({ ...valid, combatLog: [hit] }).combatLog).toEqual([hit]);
    expect(adaptSnapshot(valid).combatLog).toBeUndefined();
    for (const combatLog of [[{ ...hit, spell: "nope" }], [hit, hit], {}])
      expect(() => adaptSnapshot({ ...valid, combatLog })).toThrow();
  });

  it("takes a hidden or stealthed unit on any actor but the player's own (ADR 0112)", () => {
    const valid = { ...teamSnapshot(3), maxHealth: 100 };
    const flag = (actor: number, patch: object) => ({
      ...valid,
      roster: valid.roster?.map((unit, index) => (index === actor ? { ...unit, ...patch } : unit)),
    });
    for (let actor = 1; actor < 6; actor += 1) {
      expect(adaptSnapshot(flag(actor, { hidden: true })).roster?.[actor].hidden).toBe(true);
      expect(adaptSnapshot(flag(actor, { stealthed: true })).roster?.[actor].stealthed).toBe(true);
    }
    expect(adaptSnapshot(flag(0, { stealthed: true })).roster?.[0].stealthed).toBe(true);
    for (const invalid of [
      flag(0, { hidden: true }),
      flag(1, { hidden: false }),
      flag(1, { hidden: true, stealthed: true }),
      flag(2, { stealthed: 1 }),
    ])
      expect(() => adaptSnapshot(invalid)).toThrow();
  });

  it("names each cast ending's unit by entity id and rejects malformed endings", () => {
    const team = { ...teamSnapshot(2), maxHealth: 100 };
    const end = { id: 4, actor: 3, spell: "mend", outcome: "interrupted" };
    expect(adaptSnapshot({ ...team, castEnds: [end] }).castEnds).toEqual([
      { id: 4, unit: "practice-actor-3", spell: "mend", outcome: "interrupted" },
    ]);
    // Without a roster, actors 0 and 1 are the player and the opponent.
    const practice = { ...snapshot(), maxHealth: 100 };
    expect(
      adaptSnapshot({
        ...practice,
        castEnds: [
          { id: 1, actor: 0, spell: "rift_bolt", outcome: "completed" },
          { id: 2, actor: 1, spell: "mend", outcome: "cancelled" },
        ],
      }).castEnds?.map((e) => e.unit),
    ).toEqual(["practice-player", "practice-opponent"]);
    expect(adaptSnapshot(practice).castEnds).toBeUndefined();
    // Regression: an instant interrupt (Quell) reports completing; it has no
    // cast bar and must never fail the snapshot.
    expect(
      adaptSnapshot({
        ...team,
        castEnds: [{ id: 5, actor: 0, spell: "quell", outcome: "completed" }, end],
      }).castEnds?.map((e) => e.spell),
    ).toEqual(["mend"]);
    for (const castEnds of [
      {},
      [{ ...end, actor: 9 }],
      [{ ...end, id: 0 }],
      [end, end],
      [{ ...end, spell: "fireball" }],
      [{ ...end, outcome: "fizzled" }],
      Array.from({ length: 33 }, (_, i) => ({ ...end, id: i + 1 })),
    ])
      expect(() => adaptSnapshot({ ...team, castEnds })).toThrow();
  });

  it("adds left team placement to old profiles without moving existing frames", () => {
    const old = defaultConfig();
    const { team: _team, ...frames } = old.frames;
    const migrated = validateConfig({ ...old, frames });
    expect(migrated.frames.team).toEqual(old.frames.team);
    expect(migrated.frames.opponents).toEqual(old.frames.opponents);
    expect(validateConfig(migrated)).toEqual(migrated);
  });
  it("adapts the two-entity practice ABI without inventing combat data", () => {
    const raw = { ...snapshot(), maxHealth: 150 };
    const adapted = adaptSnapshot(raw);
    expect(adapted.target.id).toBe("practice-opponent");
    expect(adapted.player.maxHealth).toBe(150);
    expect(adapted.pulse).toEqual(raw.pulse);
    expect(adapted.cooldown).toBe(raw.cooldown);
  });

  it("validates round clock metadata and roundResult consistency", () => {
    const running = adaptSnapshot({
      ...snapshot(),
      maxHealth: 100,
      maxRoundTicks: 36_000,
      tickRate: 30,
      roundResult: null,
    });
    expect(running.maxRoundTicks).toBe(36_000);
    expect(running.tickRate).toBe(30);
    expect(running.roundResult).toBeNull();
    const timedOut = adaptSnapshot({
      ...snapshot({ won: true }),
      maxHealth: 100,
      maxRoundTicks: 36_000,
      tickRate: 30,
      roundResult: "time_limit_draw",
    });
    expect(timedOut.roundResult).toBe("time_limit_draw");
    expect(needsImmediateDelivery(running, timedOut)).toBe(true);
    expect(needsImmediateDelivery(running, { ...running, maxRoundTicks: 900 })).toBe(true);
    expect(needsImmediateDelivery(running, { ...running, tickRate: 60 })).toBe(true);
    // Whole-second countdown transitions bypass HUD throttling; sub-second ticks stay throttled.
    expect(needsImmediateDelivery({ ...running, tick: 29 }, { ...running, tick: 30 })).toBe(true);
    expect(needsImmediateDelivery({ ...running, tick: 30 }, { ...running, tick: 31 })).toBe(false);
    expect(needsImmediateDelivery({ ...running, tick: 35_999 }, { ...running, tick: 36_000 })).toBe(
      true,
    );
    // Older snapshots omitting round-clock metadata stay throttled across tick boundaries.
    const legacy = adaptSnapshot({ ...snapshot({ tick: 29 }), maxHealth: 100 });
    expect(needsImmediateDelivery(legacy, { ...legacy, tick: 30 })).toBe(false);
    // A measured server rate is fractional (a slow server clock: 26.9).
    expect(adaptSnapshot({ ...snapshot(), maxHealth: 100, tickRate: 26.9 }).tickRate).toBe(26.9);
    for (const invalid of [
      { ...snapshot(), maxHealth: 100, tickRate: Number.NaN },
      { ...snapshot(), maxHealth: 100, tickRate: "30" },
      { ...snapshot(), maxHealth: 100, maxRoundTicks: 0 },
      { ...snapshot(), maxHealth: 100, maxRoundTicks: 1.5 },
      { ...snapshot(), maxHealth: 100, maxRoundTicks: 1e30 },
      { ...snapshot(), maxHealth: 100, tickRate: 0 },
      { ...snapshot(), maxHealth: 100, tickRate: 1e30 },
      { ...snapshot(), maxHealth: 100, roundResult: "forfeit" },
      { ...snapshot({ won: false }), maxHealth: 100, roundResult: "time_limit_draw" },
      { ...snapshot({ won: true }), maxHealth: 100, roundResult: null },
      { ...snapshot(), maxHealth: 100, preparationTicks: -1 },
      { ...snapshot(), maxHealth: 100, preparationTicks: 1.5 },
    ]) {
      expect(() => adaptSnapshot(invalid)).toThrow();
    }
  });

  it("delivers each second of the preparation phase at once (ADR 0119)", () => {
    const preparing = adaptSnapshot({
      ...snapshot({ tick: 29 }),
      maxHealth: 100,
      maxRoundTicks: 900,
      tickRate: 30,
      preparationTicks: 450,
    });
    expect(preparing.preparationTicks).toBe(450);
    expect(needsImmediateDelivery(preparing, { ...preparing, tick: 30 })).toBe(true);
    expect(needsImmediateDelivery({ ...preparing, tick: 30 }, { ...preparing, tick: 31 })).toBe(
      false,
    );
    expect(needsImmediateDelivery(preparing, { ...preparing, preparationTicks: 0 })).toBe(true);
  });

  it("validates authoritative end-of-match scoreboard entries and immediate delivery", () => {
    const base = { ...teamSnapshot(1), maxHealth: 100 };
    const running = adaptSnapshot({ ...base, won: false, roundResult: null, scoreboard: null });
    expect(running.scoreboard).toBeNull();

    const validScores = [
      {
        actor: 0,
        tag: "Player",
        damageDone: 125,
        damageTaken: 50,
        healingDone: 30,
        healingReceived: 30,
        killingBlows: 1,
      },
      {
        actor: 1,
        tag: "Opponent1",
        damageDone: 50,
        damageTaken: 125,
        healingDone: 0,
        healingReceived: 0,
        killingBlows: 0,
      },
    ];
    const finished = adaptSnapshot({
      ...base,
      won: true,
      roundResult: "won",
      scoreboard: validScores,
    });
    expect(finished.scoreboard).toEqual(validScores);
    expect(needsImmediateDelivery(running, finished)).toBe(true);
    const finishedNoBoard = adaptSnapshot({
      ...base,
      won: true,
      roundResult: "won",
      scoreboard: null,
    });
    expect(needsImmediateDelivery(finishedNoBoard, finished)).toBe(true);

    for (const invalid of [
      // Scoreboard present while round is not finished.
      { ...base, won: false, roundResult: null, scoreboard: validScores },
      // Wrong length or mismatch against roster.
      { ...base, won: true, roundResult: "won", scoreboard: [] },
      { ...base, won: true, roundResult: "won", scoreboard: [validScores[0]] },
      {
        ...base,
        won: true,
        roundResult: "won",
        scoreboard: [...validScores, ...validScores],
      },
      // Wrong actor index or unit tag.
      {
        ...base,
        won: true,
        roundResult: "won",
        scoreboard: [validScores[0], { ...validScores[1], actor: 2 }],
      },
      {
        ...base,
        won: true,
        roundResult: "won",
        scoreboard: [validScores[0], { ...validScores[1], tag: "Team1" }],
      },
      // Negative, float, or unsafe integer stats.
      {
        ...base,
        won: true,
        roundResult: "won",
        scoreboard: [{ ...validScores[0], damageDone: -1 }, validScores[1]],
      },
      {
        ...base,
        won: true,
        roundResult: "won",
        scoreboard: [{ ...validScores[0], healingDone: 12.5 }, validScores[1]],
      },
      {
        ...base,
        won: true,
        roundResult: "won",
        scoreboard: [{ ...validScores[0], damageTaken: 1e30 }, validScores[1]],
      },
      {
        ...base,
        won: true,
        roundResult: "won",
        scoreboard: [{ ...validScores[0], killingBlows: Number.NaN }, validScores[1]],
      },
    ]) {
      expect(() => adaptSnapshot(invalid)).toThrow();
    }
  });

  it("validates authoritative resources, GCD, lockout, and active cast metadata", () => {
    const base = {
      ...teamSnapshot(1),
      maxHealth: 100,
      maxResource: 100,
    };
    const idle = adaptSnapshot({
      ...base,
      player: { ...base.player, resource: 100, gcdRemaining: 0, lockoutRemaining: 0, cast: null },
      target: { ...base.target, resource: 65, gcdRemaining: 12, lockoutRemaining: 0, cast: null },
      roster: base.roster?.map((unit, idx) => ({
        ...unit,
        resource: idx === 0 ? 100 : 65,
        gcdRemaining: idx === 0 ? 0 : 12,
        lockoutRemaining: 0,
        cast: null,
      })),
    });
    expect(idle.maxResource).toBe(100);
    expect(idle.player.resource).toBe(100);
    expect(idle.player.maxResource).toBe(100);
    expect(idle.target.resource).toBe(65);
    expect(idle.roster?.[1].gcdRemaining).toBe(12);

    const casting = adaptSnapshot({
      ...base,
      player: {
        ...base.player,
        resource: 65,
        gcdRemaining: 28,
        lockoutRemaining: 0,
        cast: { spell: "rift_bolt", remainingTicks: 44, totalTicks: 45 },
      },
      target: { ...base.target, resource: 100, gcdRemaining: 0, lockoutRemaining: 0, cast: null },
    });
    expect(casting.player.cast).toEqual({
      spell: "rift_bolt",
      remainingTicks: 44,
      totalTicks: 45,
    });
    // The cast buffer's held spell: a known spell key or null.
    const held = (buffered: unknown) =>
      adaptSnapshot({ ...base, player: { ...base.player, buffered } });
    expect(held("pulse").player.buffered).toBe("pulse");
    expect(held(null).player.buffered).toBeNull();
    expect(() => held("fireball")).toThrow("Invalid buffered spell");
    expect(needsImmediateDelivery(idle, casting)).toBe(true);
    const enemyLocked = adaptSnapshot({
      ...base,
      player: { ...base.player, resource: 100, gcdRemaining: 0, lockoutRemaining: 0, cast: null },
      target: { ...base.target, resource: 65, gcdRemaining: 12, lockoutRemaining: 60, cast: null },
      roster: base.roster?.map((unit, idx) => ({
        ...unit,
        resource: idx === 0 ? 100 : 65,
        gcdRemaining: idx === 0 ? 0 : 12,
        lockoutRemaining: idx === 1 ? 60 : 0,
        cast: null,
      })),
    });
    expect(needsImmediateDelivery(idle, enemyLocked)).toBe(true);

    for (const invalid of [
      { ...base, maxResource: 0 },
      { ...base, maxResource: 1e30 },
      { ...base, player: { ...base.player, resource: 101 } },
      { ...base, player: { ...base.player, resource: -1 } },
      { ...base, player: { ...base.player, gcdRemaining: 1.5 } },
      { ...base, player: { ...base.player, lockoutRemaining: -2 } },
      {
        ...base,
        player: { ...base.player, cast: { spell: "rift_bolt", remainingTicks: 0, totalTicks: 45 } },
      },
      {
        ...base,
        player: {
          ...base.player,
          cast: { spell: "rift_bolt", remainingTicks: 46, totalTicks: 45 },
        },
      },
      {
        ...base,
        player: { ...base.player, cast: { spell: "invalid", remainingTicks: 10, totalTicks: 45 } },
      },
    ]) {
      expect(() => adaptSnapshot(invalid)).toThrow();
    }
  });

  it("takes health in the tens of thousands and every resource of the class (ADR 0094)", () => {
    const kinds = [
      { id: "Mana", max: 100 },
      { id: "Toxicity", max: 100 },
    ];
    const base = {
      ...teamSnapshot(1),
      maxHealth: 30_000,
      maxResource: 100,
      resourceKinds: kinds,
    };
    const scaled = adaptSnapshot({
      ...base,
      player: { ...base.player, health: 30_000, resource: 100, resources: [100, 0] },
      target: { ...base.target, health: 22_500, resource: 40, resources: [40, 75] },
      roster: base.roster?.map((unit, idx) => ({
        ...unit,
        health: idx === 0 ? 30_000 : 22_500,
        resources: idx === 0 ? [100, 0] : [40, 75],
      })),
    });
    expect(scaled.resourceKinds).toEqual(kinds);
    expect(scaled.target.health).toBe(22_500);
    expect(scaled.target.maxHealth).toBe(30_000);
    expect(scaled.target.resources).toEqual([
      { id: "Mana", value: 40, max: 100 },
      { id: "Toxicity", value: 75, max: 100 },
    ]);
    expect(scaled.roster?.[1].resources?.[1]).toEqual({ id: "Toxicity", value: 75, max: 100 });
    // The 32-bit edge: a pool of u32::MAX is accepted, one more is not.
    const top = 0xffff_ffff;
    expect(
      adaptSnapshot({
        ...base,
        maxHealth: top,
        player: { ...base.player, health: top },
        roster: base.roster?.map((unit) => ({ ...unit, health: top })),
      }).player.health,
    ).toBe(top);
    for (const invalid of [
      { ...base, maxHealth: top + 1 },
      { ...base, maxHealth: 1.5 },
      { ...base, player: { ...base.player, health: 30_001 } },
      { ...base, player: { ...base.player, health: 0.5 } },
      { ...base, roster: base.roster?.map((unit) => ({ ...unit, health: 30_001 })) },
      { ...base, resourceKinds: [] },
      { ...base, resourceKinds: [...kinds, ...kinds] },
      { ...base, resourceKinds: [{ id: "Mana", max: 0 }] },
      {
        ...base,
        resourceKinds: Array.from({ length: 5 }, (_, i) => ({ id: `R${"a".repeat(i)}`, max: 1 })),
      },
      { ...base, player: { ...base.player, resources: [100] } },
      { ...base, player: { ...base.player, resources: [100, 0, 0] } },
      { ...base, player: { ...base.player, resources: [100, 101] } },
      { ...base, player: { ...base.player, resources: [100, -1] } },
      { ...base, player: { ...base.player, resources: [100, Number.MAX_SAFE_INTEGER + 2] } },
      { ...base, resourceKinds: undefined, player: { ...base.player, resources: [100, 0] } },
      { ...base, roster: base.roster?.map((unit) => ({ ...unit, resources: [1] })) },
    ]) {
      expect(() => adaptSnapshot(invalid)).toThrow();
    }
  });

  it("checks and sizes each unit by its own class (ADR 0095)", () => {
    // Synthetic classes with different pools and resources.
    const row = (index: number, healthPool: number, resources: { id: string; max: number }[]) => ({
      id: `class${index}`,
      index,
      name: `Class ${index}`,
      role: "caster" as const,
      colour: "arcane-5",
      emblem: null,
      summary: "A synthetic class.",
      playable: true,
      fixture: false,
      customOnly: false,
      healthPool,
      resources: resources.map((kind) => ({ ...kind, start: 0 })),
      includes: [],
      includeTags: [],
      kit: [0],
      attack: null,
      hands: [],
      passives: [],
      guide: CLASSES[0].guide,
    });
    const classes = [
      row(0, 30_000, [
        { id: "Mana", max: 100 },
        { id: "Toxicity", max: 100 },
      ]),
      row(1, 40_000, [
        { id: "Energy", max: 120 },
        { id: "Dread", max: 50 },
        { id: "Souls", max: 5 },
      ]),
      { ...row(2, 30_000, [{ id: "Momentum", max: 100 }]), playable: false },
    ];
    const base = {
      ...teamSnapshot(1),
      // The page-level limits are the player's class's.
      maxHealth: 30_000,
      maxResource: 100,
      resourceKinds: classes[0].resources.map(({ id, max }) => ({ id, max })),
      player: {
        ...teamSnapshot(1).player,
        class: 0,
        health: 30_000,
        resource: 90,
        resources: [90, 10],
      },
      target: {
        ...teamSnapshot(1).target,
        class: 1,
        health: 35_000,
        resource: 0,
        resources: [120, 40, 5],
      },
      roster: [
        {
          actor: 0,
          tag: "Player",
          class: 0,
          health: 30_000,
          resources: [90, 10],
        },
        {
          actor: 1,
          tag: "Opponent1",
          class: 1,
          health: 35_000,
          resources: [120, 40, 5],
        },
      ],
    };
    const adapted = adaptSnapshot(base, classes);
    expect(adapted.player.maxHealth).toBe(30_000);
    expect(adapted.target.maxHealth).toBe(40_000);
    expect(adapted.target.resources).toEqual([
      { id: "Energy", value: 120, max: 120 },
      { id: "Dread", value: 40, max: 50 },
      { id: "Souls", value: 5, max: 5 },
    ]);
    expect(adapted.roster?.[0].maxHealth).toBe(30_000);
    expect(adapted.roster?.[1].maxHealth).toBe(40_000);
    // Each unit names its class (ADR 0124: its menu opens that class's guide).
    expect(adapted.player.classId).toBe(classes[0].id);
    expect(adapted.target.classId).toBe(classes[1].id);
    expect(adapted.roster?.map((unit) => unit.classId)).toEqual([classes[0].id, classes[1].id]);
    expect(adapted.roster?.[1].resources?.[2]).toEqual({
      id: "Souls",
      value: 5,
      max: 5,
    });
    const opponent = (patch: object) => ({
      ...base,
      roster: [base.roster[0], { ...base.roster[1], ...patch }],
    });
    for (const invalid of [
      // Over its own class's limits, though within another's.
      opponent({ health: 40_001 }),
      opponent({ resources: [121, 40, 5] }),
      { ...base, target: { ...base.target, resources: [90, 10] } },
      // The player's limits are its class's, not the opponent's.
      { ...base, player: { ...base.player, health: 35_000 } },
      opponent({ class: 0 }),
      // Unknown, unplayable and malformed classes.
      opponent({ class: 3 }),
      opponent({ class: 2 }),
      opponent({ class: "1" }),
      opponent({ class: 1.5 }),
      // The page-level pool must be the player's class's.
      { ...base, maxHealth: 40_000 },
    ]) {
      expect(() => adaptSnapshot(invalid, classes)).toThrow();
    }
    // Units that name no class (older engines) keep the player's limits.
    const classless = {
      ...base,
      roster: base.roster.map(({ actor, tag }) => ({
        actor,
        tag,
        health: 20_000,
        resources: [1, 1],
      })),
    };
    expect(adaptSnapshot(classless, classes).roster?.[1].maxHealth).toBe(30_000);
    // The bar's resource is a class's first, never Mana by name (ADR 0121):
    // a class listing Mana second sizes its bar by its first resource.
    const manaSecond = [
      ...classes,
      row(3, 30_000, [
        { id: "Energy", max: 120 },
        { id: "Mana", max: 50 },
      ]),
    ];
    const energy = adaptSnapshot(
      {
        ...base,
        target: { ...base.target, class: 3, health: 30_000, resource: 120, resources: [120, 50] },
        roster: [
          base.roster[0],
          { ...base.roster[1], class: 3, health: 30_000, resources: [120, 50] },
        ],
      },
      manaSecond,
    );
    expect(energy.target.maxResource).toBe(120);
    expect(energy.target.resource).toBe(120);
  });

  it.each([
    null,
    { ...snapshot(), maxHealth: 0 },
    { ...snapshot(), maxHealth: 100, pulse: undefined },
    { ...snapshot(), maxHealth: 100, cooldown: NaN },
    { ...snapshot(), maxHealth: 100, character: undefined },
    { ...snapshot(), maxHealth: 100, camera: undefined },
    { ...snapshot(), maxHealth: 100, hoveredUnit: "Team4" },
    {
      ...snapshot(),
      maxHealth: 100,
      startup: { phase: "warming", ready: true, pending: 0, timedOut: false },
    },
    {
      ...snapshot(),
      maxHealth: 100,
      startup: { phase: "later", ready: false, pending: 0, timedOut: false },
    },
    {
      ...snapshot(),
      maxHealth: 100,
      startup: {
        phase: "render",
        ready: false,
        pending: 0,
        timedOut: false,
        gpu: { maxFrameBytes: 10, totalBytes: 5, maxFramePipelines: 0 },
      },
    },
    {
      ...snapshot(),
      maxHealth: 100,
      startup: {
        phase: "render",
        ready: false,
        pending: 0,
        timedOut: false,
        gpu: { maxFrameBytes: -1, totalBytes: 5, maxFramePipelines: 0 },
      },
    },
    {
      ...snapshot(),
      maxHealth: 100,
      startup: {
        phase: "render",
        ready: false,
        pending: 0,
        timedOut: false,
        gpu: { maxFrameBytes: 1, totalBytes: 5, maxFramePipelines: 0, variants: 1.5 },
      },
    },
    {
      ...snapshot(),
      maxHealth: 100,
      startup: {
        phase: "render",
        ready: false,
        pending: 0,
        timedOut: false,
        gpu: {
          maxFrameBytes: 1,
          totalBytes: 5,
          maxFramePipelines: 0,
          variants: 1,
          maxFrameVariants: 2,
        },
      },
    },
  ])("rejects incomplete engine data: %j", (raw) => {
    expect(() => adaptSnapshot(raw)).toThrow();
  });

  it("carries what loading sent to the GPU for ?debug", () => {
    const gpu = { maxFrameBytes: 8_388_608, totalBytes: 300_000_000, maxFramePipelines: 12 };
    const startup = { phase: "render", ready: false, pending: 3, timedOut: false, gpu };
    expect(adaptSnapshot({ ...snapshot(), maxHealth: 100, startup }).startup?.gpu).toEqual(gpu);
  });

  it("carries the pipeline pacing's counts for ?debug", () => {
    const gpu = {
      maxFrameBytes: 8_388_608,
      totalBytes: 300_000_000,
      maxFramePipelines: 6,
      arenaPipelines: 41,
      hubPipelines: 12,
      variants: 17,
      maxFrameVariants: 1,
    };
    const startup = { phase: "warming", ready: false, pending: 2, timedOut: false, gpu };
    expect(adaptSnapshot({ ...snapshot(), maxHealth: 100, startup }).startup?.gpu).toEqual(gpu);
  });

  it("has explicit availability for every unsupported activation state", () => {
    expect(availability(null)).toBe("Loading");
    expect(availability(snapshot({ selected: false }))).toBe("Select a target");
    expect(availability(snapshot({ won: true }))).toBe("Round complete");
    expect(availability(snapshot({ cooldown: 0.6 }))).toContain("Cooldown · ");
    expect(canActivate(snapshot({ attackStatus: "Out of range" }))).toBe(false);
    expect(canActivate(snapshot({ attackStatus: "Line of sight blocked" }))).toBe(false);
    expect(canActivate(snapshot())).toBe(true);
  });
});
