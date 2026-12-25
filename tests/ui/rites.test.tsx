import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { Snapshot, SpellSnapshot } from "../../web/src/bridge/snapshot";
import type { AbilityId } from "../../web/src/domain/action-bars/model";
import { initial } from "../../web/src/domain/preferences/schema";
import { castError } from "../../web/src/runtime/cast-feedback";
import { activateSlot, dispatch, input } from "../../web/src/runtime/commands";
import { pressRite, resetRiteProgress, riteDisplay } from "../../web/src/runtime/rites";
import { config, persistence, preferences } from "../../web/src/state/config";
import { createRite, placeRite } from "../../web/src/state/rites";
import { engine, error, focus, interaction } from "../../web/src/state/session";
import { teamSnapshot } from "./fixtures";

/** Input frame fields: the cast, the cast buffer, the cast's target actor. */
const CAST = 19;
const BUFFER = 22;
const CAST_TARGET = 26;

const spec = (over: Partial<SpellSnapshot> = {}): SpellSnapshot => ({
  cooldown: 0,
  maxCooldown: 0,
  lockout: 0,
  status: "Ready",
  cost: 0,
  range: 30,
  castTime: 0,
  power: 0,
  ...over,
});

/** A 3v3 practice match (actors 0, 2, 4 the player's side; 1, 3, 5 the
 * enemies), enemy actor 1 targeted, the test kit's spells as `spells`
 * says, in combat or not. */
function match(
  options: {
    inCombat?: boolean;
    spells?: Partial<Record<AbilityId, Partial<SpellSnapshot>>>;
    selected?: number | null;
    dead?: number[];
  } = {},
): Snapshot {
  const base = teamSnapshot(3, options.selected === undefined ? 1 : options.selected);
  const kit: AbilityId[] = ["pulse", "rift_bolt", "quell", "mend", "quicken"];
  return {
    ...base,
    player: { ...base.player, resource: 100, inCombat: options.inCombat ?? false },
    roster: base.roster!.map((unit) =>
      options.dead?.includes(unit.actor) ? { ...unit, health: 0 } : unit,
    ),
    spells: Object.fromEntries(kit.map((id) => [id, spec(options.spells?.[id])])),
  } as Snapshot;
}

const frame = () => {
  const f = input.readInput();
  return { cast: f[CAST], buffer: f[BUFFER], target: f[CAST_TARGET] };
};

/** Saves a rite and puts it in the first slot; gives the slot's id. */
function riteSlot(text: string) {
  const id = createRite("Test", text)!;
  const slot = config().bars[0].slots[0].id;
  placeRite(slot, id);
  return { id, slot };
}

const actorId = (actor: number) => engine.get()!.roster!.find((u) => u.actor === actor)!.id;

beforeEach(() => {
  preferences.set(initial());
  error.set("");
  focus.set(null);
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  castError.set(null);
  resetRiteProgress();
  input.cancel();
  input.setCastBuffer(400);
});
afterEach(() => clearTimeout(persistence.timer));

describe("pressing a rite", () => {
  it("chooses its line by combat state", () => {
    const { slot } = riteSlot("cast Rift Bolt when in combat\ncast Mend when out of combat");
    engine.set(match({ inCombat: true }));
    activateSlot(slot);
    const inCombat = frame().cast;
    engine.set(match({ inCombat: false }));
    activateSlot(slot);
    const outOfCombat = frame().cast;
    expect(inCombat).not.toBe(0);
    expect(outOfCombat).not.toBe(0);
    expect(inCombat).not.toBe(outOfCombat);
    input.requestCast("mend");
    expect(input.readInput()[CAST]).toBe(outOfCombat);
  });

  it("fails when the chosen line's spell recharges, never trying a later line", () => {
    const { slot } = riteSlot("cast Rift Bolt\ncast Mend");
    engine.set(match({ spells: { rift_bolt: { cooldown: 4, status: "On cooldown" } } }));
    activateSlot(slot);
    expect(frame().cast).toBe(0);
    expect(castError.get()?.message).toMatch(/^Cooldown · /);
  });

  it("never sets a cast buffer, even when the spell is nearly ready", () => {
    const { slot } = riteSlot("cast Rift Bolt");
    engine.set(match({ spells: { rift_bolt: { cooldown: 0.1, status: "On cooldown" } } }));
    activateSlot(slot);
    expect(frame()).toEqual({ cast: 0, buffer: 400, target: -1 });
    engine.set(match());
    activateSlot(slot);
    const sent = frame();
    expect(sent.cast).not.toBe(0);
    expect(sent.buffer).toBe(0);
  });

  it.each([
    ["arena2", 3],
    ["party1", 2],
    ["party2", 4],
    ["me", 0],
  ] as const)("casts at %s (actor %i)", (unit, actor) => {
    const { slot } = riteSlot(`cast Rift Bolt at ${unit}`);
    engine.set(match());
    activateSlot(slot);
    const sent = frame();
    expect(sent.cast).not.toBe(0);
    expect(sent.target).toBe(actor);
  });

  it("casts at the focus", () => {
    const { slot } = riteSlot("cast Rift Bolt at focus when focus exists\ncast Pulse");
    engine.set(match());
    focus.set(actorId(5));
    activateSlot(slot);
    expect(frame().target).toBe(5);
  });

  it("judges a named unit apart from the target's status", () => {
    const { slot } = riteSlot("cast Rift Bolt at arena2");
    // Out of range of the target (actor 1): arena 2 may still be in range.
    engine.set(match({ spells: { rift_bolt: { status: "Out of range" } } }));
    activateSlot(slot);
    expect(frame().target).toBe(3);
    // But not without the resource.
    engine.set(match({ spells: { rift_bolt: { status: "Out of range", cost: 500 } } }));
    activateSlot(slot);
    expect(frame().cast).toBe(0);
    expect(castError.get()?.message).toBe("Not enough resource");
  });

  it("fails when the unit it names is not there", () => {
    const { slot } = riteSlot("cast Rift Bolt at focus\ncast Pulse");
    engine.set(match());
    activateSlot(slot);
    expect(frame().cast).toBe(0);
    expect(castError.get()?.message).toBe("Your focus is not there");
    // A dead arena unit is not there either.
    const dead = riteSlot("cast Rift Bolt at arena3");
    engine.set(match({ dead: [5] }));
    activateSlot(dead.slot);
    expect(frame().cast).toBe(0);
    expect(castError.get()?.message).toBe("Arena 3 is not there");
  });

  it("without a unit aims as a plain slot: a harmful spell picks an enemy", () => {
    const { slot } = riteSlot("cast Rift Bolt");
    engine.set(match({ selected: null }));
    activateSlot(slot);
    const f = input.readInput();
    expect(f[CAST]).not.toBe(0);
    // Tab's pick (an enemy: actors 1, 3, 5), through the selection.
    expect([1, 3, 5]).toContain(f[17]);
    expect(f[CAST_TARGET]).toBe(-1);
  });

  it("refuses a rite with errors, or with no line that applies", () => {
    const broken = riteSlot("cats Pulse");
    engine.set(match());
    activateSlot(broken.slot);
    expect(frame().cast).toBe(0);
    expect(castError.get()?.message).toBe("Fix this rite's problems first");
    const none = riteSlot("cast Pulse when in combat");
    activateSlot(none.slot);
    expect(frame().cast).toBe(0);
    expect(castError.get()?.message).toBe("No line applies now");
  });

  it("moves a sequence on only when a press was sent, and resets", () => {
    const { id } = riteSlot("sequence Rift Bolt, Mend, Quell");
    const code = (spell: AbilityId) => {
      input.requestCast(spell);
      return input.readInput()[CAST];
    };
    const [bolt, mend, quell] = [code("rift_bolt"), code("mend"), code("quell")];
    engine.set(match());
    pressRite(id, 0);
    expect(frame().cast).toBe(bolt);
    expect(riteDisplay(id, engine.get(), 1).spell).toBe("mend");
    // Mend refused: the sequence stays on it.
    engine.set(match({ spells: { mend: { cooldown: 3, status: "On cooldown" } } }));
    pressRite(id, 1);
    expect(frame().cast).toBe(0);
    engine.set(match());
    pressRite(id, 2);
    expect(frame().cast).toBe(mend);
    pressRite(id, 3);
    expect(frame().cast).toBe(quell);
    pressRite(id, 4);
    expect(frame().cast).toBe(bolt);
    pressRite(id, 5);
    expect(frame().cast).toBe(mend);
    // A practice reset starts every sequence over.
    dispatch("reset");
    input.cancel();
    pressRite(id, 6);
    expect(frame().cast).toBe(bolt);
  });
});

describe("what a rite slot shows", () => {
  it("names the spell the next press casts, or the first one named", () => {
    const { id } = riteSlot("cast Mend when in combat\ncast Quell");
    expect(riteDisplay(id, null)).toEqual({ name: "Test", spell: "mend", errors: 0 });
    expect(riteDisplay(id, match({ inCombat: false })).spell).toBe("quell");
    expect(riteDisplay(id, match({ inCombat: true })).spell).toBe("mend");
    const broken = riteSlot("cats Pulse\ncast");
    expect(riteDisplay(broken.id, match())).toMatchObject({ spell: null, errors: 2 });
  });
});
