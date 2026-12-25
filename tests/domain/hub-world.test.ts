// Hub worlds through the engine boundary and the page's match logic
// (ADR 0057 slice 5).
import { describe, expect, it } from "vitest";
import { adaptSnapshot } from "../../web/src/bridge/snapshot";
import { withHandles, withTags } from "../../web/src/domain/handles";
import { inMatch, matchMessage } from "../../web/src/domain/network";
import { resolveUnit } from "../../web/src/domain/units/tags";
import { snapshot } from "../ui/fixtures";
import { UNITS } from "../../web/src/generated/spells.js";

const unit = (actor: number, tag: string, extra: object = {}) => ({
  actor,
  tag,
  health: 100,
  ...extra,
});

/** A world as the engine publishes it: actors 0 (this player), 1–4 the
 * training enemies, 6 and 9 other players; 5, 7 and 8 vacant (left out). */
function world(overrides: object = {}) {
  return {
    ...snapshot(),
    hub: true,
    maxHealth: 100,
    teamSize: 3,
    selectedActor: 9,
    selected: true,
    selectedPlayer: false,
    roster: [
      unit(0, "Player", { connected: true }),
      unit(1, "Opponent1", { connected: false }),
      unit(2, "Opponent2", { connected: false }),
      unit(3, "Opponent3", { connected: false }),
      unit(4, "Opponent4", { connected: false }),
      unit(6, "Team1", { connected: true }),
      unit(9, "Team2", { connected: false }),
    ],
    hoveredUnit: "Opponent4",
    ...overrides,
  };
}

describe("hub worlds at the engine boundary", () => {
  it("accepts a world's roster, with names for players and training enemies", () => {
    const s = adaptSnapshot(world());
    expect(s.hub).toBe(true);
    expect(s.roster?.map((u) => [u.actor, u.tag, u.name])).toEqual([
      [0, "Player", "Player"],
      [1, "Opponent1", "Training Dummy"],
      [2, "Opponent2", "Training Dummy"],
      [3, "Opponent3", "Training Dummy"],
      [4, "Opponent4", "Training Dummy"],
      [6, "Team1", "Player 1"],
      [9, "Team2", "Player 2"],
    ]);
    // One name for every post, but each its own id (the user's request of
    // 2026-12-16: no numbers).
    const posts = s.roster?.filter((u) => u.name === "Training Dummy") ?? [];
    expect(new Set(posts.map((u) => u.id)).size).toBe(4);
    // Only players are ever shown as disconnected.
    expect(s.roster?.find((u) => u.actor === 9)?.disconnected).toBe(true);
    expect(s.roster?.find((u) => u.actor === 1)?.disconnected).toBeUndefined();
    // The fourth training enemy can be hovered (a match has only three).
    expect(s.hoveredUnit).toBe("Opponent4");
    expect(
      resolveUnit("Opponent4", {
        player: s.player,
        target: null,
        focus: null,
        opponents: s.roster!.filter((u) => u.tag.startsWith("Opponent")),
        team: [],
      })?.id,
    ).toBe("world-actor-4");
  });

  it("refuses rosters a world could not have", () => {
    const bad = (overrides: object) => () => adaptSnapshot(world(overrides));
    expect(bad({ roster: [unit(1, "Opponent1")] })).toThrow();
    expect(bad({ roster: [unit(0, "Player"), unit(1, "Team1"), unit(1, "Team2")] })).toThrow();
    expect(bad({ roster: [unit(0, "Player"), unit(2, "Team1"), unit(1, "Team2")] })).toThrow();
    expect(bad({ roster: [unit(0, "Player"), unit(1, "Team1"), unit(2, "Team1")] })).toThrow();
    expect(bad({ roster: [unit(0, "Player"), unit(64, "Team1")] })).toThrow();
    expect(bad({ roster: [unit(0, "Player"), unit(1, "Team64")] })).toThrow();
    expect(bad({ hoveredUnit: "Team64" })).toThrow();
    // The largest world's tags are fine.
    expect(() =>
      adaptSnapshot(
        world({
          roster: [unit(0, "Player"), unit(63, "Team63")],
          selectedActor: null,
          selected: false,
          hoveredUnit: "Team63",
        }),
      ),
    ).not.toThrow();
    expect(bad({ selectedActor: 5 })).toThrow(); // a vacant slot
    expect(bad({ spectating: true })).toThrow();
    // A match still refuses a fourth opponent.
    expect(() =>
      adaptSnapshot({ ...world(), hub: false, roster: undefined, hoveredUnit: "Opponent4" }),
    ).toThrow();
  });

  it("names units from per-actor relays though vacant slots are left out", () => {
    const s = adaptSnapshot(world());
    const handles: (string | null)[] = Array(10).fill(null);
    handles[0] = "Rook#0042";
    handles[9] = "Ash#1000";
    const tags = Array.from({ length: 10 }, (_, actor) => ({ admin: actor === 9 }));
    const named = withTags(withHandles(s, handles), tags);
    expect(named.player.name).toBe("Rook#0042");
    const ash = named.roster?.find((u) => u.actor === 9);
    expect(ash?.name).toBe("Ash#1000");
    expect(ash?.admin).toBe(true);
    expect(named.roster?.find((u) => u.actor === 6)?.name).toBe("Player 1");
  });
});

const hound = UNITS.find((row) => row.id === "test_hound")!;

/** A pet of `owner` in slot `actor`, as the engine writes a world's. */
const pet = (actor: number, owner: number, extra: object = {}) => ({
  actor,
  tag: `Summon${actor}`,
  kind: "test_hound",
  name: hound.name,
  owner,
  x: 0,
  z: 0,
  health: hound.maxHealth,
  maxHealth: hound.maxHealth,
  order: "Heel",
  companion: true,
  regrowMs: 0,
  untargetable: false,
  auras: [],
  ...extra,
});

describe("pets and healing dummies in a hub world (ADR 0110 and 0075 amended)", () => {
  it("accepts pets in slots of their own, all friendly, and lets one be selected", () => {
    const s = adaptSnapshot(
      world({ summons: [pet(5, 0), pet(7, 6)], selectedActor: 7, hoveredUnit: "Summon5" }),
    );
    expect(s.summons?.map((u) => [u.actor, u.owner, u.friendly])).toEqual([
      [5, 0, true],
      [7, 6, true],
    ]);
    expect(s.hoveredUnit).toBe("Summon5");
  });

  it("refuses a pet on a roster slot, owned by a slot not on it, or past 64", () => {
    const bad = (summons: object[]) => () => adaptSnapshot(world({ summons }));
    expect(bad([pet(6, 0)])).toThrow(); // a player's slot
    expect(bad([pet(5, 8)])).toThrow(); // a vacant owner
    expect(bad([pet(64, 0)])).toThrow();
    expect(bad([pet(5, 0, { tag: "Summon7" })])).toThrow();
    expect(() => adaptSnapshot(world({ summons: [pet(63, 0)] }))).not.toThrow();
  });

  it("names healing dummies apart from the players, as friends", () => {
    const s = adaptSnapshot(
      world({
        roster: [
          unit(0, "Player", { connected: true }),
          unit(1, "Opponent1"),
          unit(5, "Team1", { healingDummy: true, health: 1 }),
          unit(6, "Team2", { healingDummy: true, health: 1 }),
          unit(9, "Team3", { connected: true }),
        ],
        selectedActor: 5,
        hoveredUnit: "Team1",
      }),
    );
    expect(s.roster?.map((u) => [u.actor, u.tag, u.name])).toEqual([
      [0, "Player", "Player"],
      [1, "Opponent1", "Training Dummy"],
      [5, "Team1", "Healing Dummy"],
      [6, "Team2", "Healing Dummy"],
      [9, "Team3", "Player 3"],
    ]);
    // The posts keep their mark, so their low health raises no alert.
    expect(s.roster?.map((u) => u.healingDummy ?? false)).toEqual([
      false,
      false,
      true,
      true,
      false,
    ]);
    // A post is never disconnected, even should an engine say so (the
    // user's report of 2026-12-16): no "Disconnected" plate, frame or line.
    const posts = adaptSnapshot(
      world({
        roster: [
          unit(0, "Player", { connected: true }),
          unit(1, "Opponent1", { connected: false }),
          unit(5, "Team1", { healingDummy: true, health: 1, connected: false }),
          unit(9, "Team2", { connected: false }),
        ],
      }),
    );
    expect(posts.roster?.map((u) => [u.name, u.disconnected ?? false])).toEqual([
      ["Player", false],
      ["Training Dummy", false],
      ["Healing Dummy", false],
      ["Player 2", true],
    ]);
    // Only a friend's tag may be a healing dummy.
    expect(() =>
      adaptSnapshot(
        world({ roster: [unit(0, "Player"), unit(1, "Opponent1", { healingDummy: true })] }),
      ),
    ).toThrow();
  });

  it("names the tank dummy apart from the training dummies, as an enemy", () => {
    const s = adaptSnapshot(
      world({
        roster: [
          unit(0, "Player", { connected: true }),
          unit(1, "Opponent1"),
          unit(9, "Opponent5", { tankDummy: true }),
        ],
      }),
    );
    expect(s.roster?.map((u) => [u.actor, u.tag, u.name])).toEqual([
      [0, "Player", "Player"],
      [1, "Opponent1", "Training Dummy"],
      [9, "Opponent5", "Tank Dummy"],
    ]);
    // Only an enemy's tag may be a tank dummy, and the mark is `true` alone.
    expect(() =>
      adaptSnapshot(world({ roster: [unit(0, "Player"), unit(1, "Team1", { tankDummy: true })] })),
    ).toThrow();
    expect(() =>
      adaptSnapshot(
        world({ roster: [unit(0, "Player"), unit(1, "Opponent1", { tankDummy: false })] }),
      ),
    ).toThrow();
  });
});

describe("a hub world is not a match", () => {
  it("leaves queueing and the rest of the page available", () => {
    const open = { phase: "open" as const, attempt: 0, ended: null, status: null };
    expect(inMatch(open)).toBe(true);
    expect(inMatch({ ...open, world: true })).toBe(false);
    expect(inMatch({ ...open, phase: "idle" })).toBe(false);
    expect(inMatch({ ...open, phase: "ended" })).toBe(false);
  });

  it("speaks of the hub, and offers a remembered match once out of it", () => {
    const base = { attempt: 0, ended: null, status: null, world: true };
    expect(matchMessage({ ...base, phase: "connecting" }, false)?.text).toBe("Entering the hub…");
    expect(matchMessage({ ...base, phase: "reconnecting", attempt: 2 }, false)?.text).toMatch(
      /connection lost/i,
    );
    // Idle after leaving the hub: the remembered match is offered as usual.
    expect(matchMessage({ ...base, phase: "idle" }, true)?.action?.kind).toBe("rejoin");
  });
});
