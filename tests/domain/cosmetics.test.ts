// Display names, titles and shared weapon glows (ADR 0151, ADR 0150
// amended): the relay's strict parsing, names with titles in place, and
// which names stand over whose heads.
import { describe, expect, it } from "vitest";
import catalogue from "../../crates/arena-world/src/economy/catalogue.json";
import { adaptSnapshot } from "../../web/src/bridge/snapshot";
import {
  isDisplayName,
  parseCosmetics,
  titledName,
  titleOf,
  withCosmetics,
  type SeatCosmetics,
} from "../../web/src/domain/cosmetics";
import { withHandles } from "../../web/src/domain/handles";
import { defaultConfig, NAME_SIZE, validateConfig } from "../../web/src/domain/preferences/schema";
import {
  HEAD_NAME_METRES,
  HEAD_NAME_MIN_PX,
  headNameKind,
  headNamePx,
  headNames,
  headNameText,
  PLATE_METRES,
  PLATE_WORLD_SCALE,
  plateWorldScale,
} from "../../web/src/domain/units/nameplates";
import { shortName } from "../../web/src/domain/units/selection";
import { unitRoster } from "../../web/src/runtime/commands";
import { snapshot, teamSnapshot } from "../ui/fixtures";

const seat = (name: string | null, title: string | null = null): SeatCosmetics => ({
  name,
  title,
  glows: {},
});

it("takes a display name by a handle name's rules", () => {
  for (const good of ["Rook", "Guest", "abcdefghijklmnop", "R2d2"])
    expect(isDisplayName(good)).toBe(true);
  for (const bad of ["Ro", "Rook the Bold", "Rook#0042", "7Rook", "abcdefghijklmnopq", "", 7, null])
    expect(isDisplayName(bad), String(bad)).toBe(false);
});

it("parses the relay strictly: ids only, one entry per actor", () => {
  const rook = {
    name: "Rooky",
    title: "title-the-steady",
    glows: { "nightblade.main": "glow-any-new-one", "gladiator.off": "glow-ember-temper" },
  };
  expect(parseCosmetics([rook, null])).toEqual([rook, null]);
  // A hub world relays one per engine actor.
  expect(parseCosmetics([rook])).toEqual([rook]);
  expect(parseCosmetics(Array(64).fill(null))).toHaveLength(64);
  for (const bad of [
    null,
    [],
    Array(65).fill(null),
    [{ ...rook, name: "Rook the Bold" }, null],
    [{ ...rook, name: "Rook#0042" }, null],
    [{ ...rook, title: "Title With Spaces" }, null],
    [{ ...rook, title: 7 }, null],
    [{ ...rook, glows: { nightblade: "glow-x" } }, null],
    [{ ...rook, glows: { "nightblade.main": "<b>" } }, null],
    [{ ...rook, glows: [] }, null],
    [{ name: "Rook" }, null],
    ["Rook", null],
  ])
    expect(parseCosmetics(bad), JSON.stringify(bad)).toBeNull();
});

it("puts every shipped title in its place beside the name", () => {
  const titles = catalogue.items.filter((item) => item.kind === "title");
  expect(titles.length).toBeGreaterThan(0);
  for (const item of titles) {
    const title = titleOf(item.id);
    expect(title, item.id).toEqual({ name: item.name, position: item.position });
  }
  expect(titledName("Rook", titleOf("title-the-steady"))).toBe("Rook the Steady");
  expect(titledName("Rook", titleOf("title-arena-veteran"))).toBe("Arena Veteran Rook");
  // None, or one this page's catalogue does not know yet: the name alone.
  expect(titledName("Rook", titleOf(null))).toBe("Rook");
  expect(titledName("Rook", titleOf("title-from-a-newer-door"))).toBe("Rook");
  expect(titleOf("dye-moss")).toBeNull();
});

describe("naming fighters by display names", () => {
  const network = () => {
    const base = teamSnapshot(2);
    return adaptSnapshot({
      ...base,
      maxHealth: 100,
      roster: base.roster?.map((unit) => ({
        actor: unit.actor,
        tag: unit.tag,
        health: unit.health,
        connected: true,
      })),
    });
  };

  it("shows the display name and title; the handle stays for the account", () => {
    const named = withCosmetics(
      withHandles(network(), ["Rook#0042", "Ash#1000", null, "Guest#0007"]),
      [seat("Rooky", "title-arena-veteran"), seat("Ash", "title-the-bold"), null, seat("Guest")],
    );
    expect(named.roster?.map((unit) => [unit.name, unit.handle, unit.title?.name])).toEqual([
      ["Rooky", "Rook#0042", "Arena Veteran"],
      ["Ash", "Ash#1000", "the Bold"],
      ["Teammate 1", undefined, undefined],
      ["Guest", "Guest#0007", undefined],
    ]);
    // Frames, the log and the scoreboard read `name`: the display name,
    // never with its title.
    expect(named.player.name).toBe("Rooky");
    expect(named.player.title?.position).toBe("prefix");
    expect(named.target.name).toBe("Ash");
    expect(shortName(named.player)).toBe("Rooky");
    // Over heads and in tooltips, the title in its place.
    expect(headNameText(named.player)).toBe("Arena Veteran Rooky");
    expect(headNameText(named.target)).toBe("Ash the Bold");
    expect(headNameText(named.roster![2])).toBe("Teammate 1");
  });

  it("leaves practice, a missing relay or a mismatched one alone", () => {
    const handled = withHandles(network(), ["Rook#0042", "Ash#1000", null, null]);
    expect(withCosmetics(handled, null)).toBe(handled);
    // Two entries for a 2v2's four units: not this roster's relay.
    expect(withCosmetics(handled, [seat("Rooky"), null])).toBe(handled);
    const practice = adaptSnapshot({ ...snapshot(), maxHealth: 100 });
    expect(withCosmetics(practice, [seat("Rooky"), null])).toBe(practice);
    // A handle without a display name still shows its name part alone.
    expect(shortName(handled.target)).toBe("Ash");
  });
});

describe("names over heads", () => {
  const state = snapshot();
  const roster = {
    ...unitRoster(state, null),
    team: [
      { ...state.player, id: "ally", name: "Wren", title: titleOf("title-the-steady")! },
      state.player,
    ],
  };
  const projections = [
    { tag: "Opponent1" as const, x: 0.2, y: 0.3 },
    { tag: "Team1" as const, x: 0.4, y: 0.3 },
  ];
  const own = { x: 0.5, y: 0.6 };
  const plates = { enemy: false, friendly: false };

  it("names others by default but never the player's own", () => {
    const shown = headNames(projections, own, roster, {
      names: { own: false, others: true },
      plates,
    });
    expect(shown.map((name) => [name.key, name.text, name.friendly])).toEqual([
      ["Opponent1", headNameText(state.target), false],
      ["Team1", "Wren the Steady", true],
    ]);
    expect(shown.some((name) => name.key === "own")).toBe(false);
  });

  it("shows the player's own name only when chosen, and never while watching", () => {
    const names = { own: true, others: false };
    expect(headNames(projections, own, roster, { names, plates })).toEqual([
      {
        key: "own",
        x: 0.5,
        y: 0.6,
        text: headNameText(state.player),
        friendly: true,
        player: true,
      },
    ]);
    expect(headNames(projections, null, roster, { names, plates })).toEqual([]);
    expect(headNames(projections, own, roster, { names, plates }, true)).toEqual([]);
  });

  it("leaves a plated unit's name to its plate, and others off when chosen", () => {
    const names = { own: false, others: true };
    expect(
      headNames(projections, own, roster, { names, plates: { enemy: true, friendly: false } }).map(
        (name) => name.key,
      ),
    ).toEqual(["Team1"]);
    expect(
      headNames(projections, own, roster, { names: { own: false, others: false }, plates }),
    ).toEqual([]);
  });

  it("names nobody the engine does not project: hidden units give nothing away", () => {
    // A stealthed enemy beyond detection has no projection (ADR 0112): no
    // name, and so no place on screen.
    const hidden = { ...roster, opponents: [{ ...state.target, hidden: true }] };
    const shown = headNames(
      projections.filter((p) => p.tag !== "Opponent1"),
      own,
      hidden,
      { names: { own: false, others: true }, plates },
    );
    expect(shown.map((name) => name.key)).toEqual(["Team1"]);
  });
});

it("keeps 'Show my own name' off by default, and saves both name settings", () => {
  expect(defaultConfig().unitNames).toEqual({ own: false, others: true, size: NAME_SIZE.initial });
  const chosen = validateConfig({
    ...defaultConfig(),
    unitNames: { own: true, others: false, size: 1.2 },
  });
  expect(chosen.unitNames).toEqual({ own: true, others: false, size: 1.2 });
  // Older saved profiles get the defaults; nonsense is ignored.
  const older = defaultConfig() as Partial<ReturnType<typeof defaultConfig>>;
  delete older.unitNames;
  expect(validateConfig(older).unitNames).toEqual({
    own: false,
    others: true,
    size: NAME_SIZE.initial,
  });
  expect(validateConfig({ ...defaultConfig(), unitNames: { own: "yes" } }).unitNames).toEqual({
    own: false,
    others: true,
    size: NAME_SIZE.initial,
  });
});

it("colours a name over a head by who it is", () => {
  // The user's rule (2026-12-22): friendly players light blue, friendly
  // characters no player plays green, every enemy red.
  expect(headNameKind(true, { handle: "Rook#0042" })).toBe("player");
  expect(headNameKind(true, { handle: undefined })).toBe("npc");
  expect(headNameKind(false, { handle: "Rook#0042" })).toBe("enemy");
  expect(headNameKind(false, { handle: undefined })).toBe("enemy");
});

it("sizes a name over a head from the world, so it keeps its size beside the body", () => {
  // A metre a tenth of a 1,000 px screen: 0.18 m is 18 px.
  expect(headNamePx(0.1, 1000)).toBeCloseTo(HEAD_NAME_METRES * 100);
  // Twice as far away, half as large.
  expect(headNamePx(0.05, 1000)).toBeCloseTo(HEAD_NAME_METRES * 50);
  // Far off it stops shrinking at the smallest readable size.
  expect(headNamePx(0.01, 1000)).toBe(HEAD_NAME_MIN_PX);
  // An older engine sends no measure: the fixed size.
  expect(headNamePx(undefined, 1000)).toBeUndefined();
  expect(headNamePx(0, 1000)).toBeUndefined();
});

it("draws names at the chosen size, and plates at their size in the world", () => {
  expect(headNamePx(0.1, 1000, 0.5)).toBeCloseTo(HEAD_NAME_METRES * 50);
  expect(defaultConfig().unitNames.size).toBe(NAME_SIZE.initial);
  expect(validateConfig({ unitNames: { size: 9 } }).unitNames.size).toBe(NAME_SIZE.max);
  // A 92 px plate on a screen where a metre is 100 px: 1.1 m is 110 px.
  expect(plateWorldScale(0.1, 1000, 92)).toBeCloseTo((PLATE_METRES * 100) / 92);
  // Far off and close up it stays within its bounds.
  expect(plateWorldScale(0.001, 1000, 92)).toBe(PLATE_WORLD_SCALE.min);
  expect(plateWorldScale(10, 1000, 92)).toBe(PLATE_WORLD_SCALE.max);
  // An older engine sends no measure: the interface scale applies.
  expect(plateWorldScale(undefined, 1000, 92)).toBeUndefined();
});
