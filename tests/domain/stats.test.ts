import { describe, expect, it } from "vitest";
import {
  DEFAULT_BUILD,
  STATS_KEY,
  buildFor,
  effectText,
  loadBuilds,
  movePoints,
  parseBuild,
  pointsLeft,
  sameBuild,
  saveBuilds,
} from "../../web/src/domain/stats";
import {
  challengeText,
  CHALLENGE_REFUSALS,
  noticeText,
  requests,
} from "../../web/src/domain/matchmaking";
import { PLAYER_DEFAULT_CLASS, STAT_RULES } from "../../web/src/generated/spells.js";

// Stat points (ADR 0164): one budget spread over three stats, per class.

/** Fixed rules, so tuning the data does not change these tests. */
const RULES: typeof STAT_RULES = {
  points: 30,
  castSpeedPermille: 5,
  critPermille: 10,
  defensePermille: 5,
  ruinPermille: 5,
  critDamagePercent: 150,
  defaultBuild: { castSpeed: 10, crit: 10, defense: 10, ruin: 0 },
};
const build = (castSpeed: number, crit: number, defense: number, ruin = 0) => ({
  castSpeed,
  crit,
  defense,
  ruin,
});
const stored = (text: string | null) => ({
  getItem: (key: string) => (key === STATS_KEY ? text : null),
});

describe("stat builds", () => {
  it("accepts whole points within the budget and nothing else", () => {
    expect(parseBuild(build(0, 0, 0), RULES)).toEqual(build(0, 0, 0));
    expect(parseBuild(build(30, 0, 0), RULES)).toEqual(build(30, 0, 0));
    expect(parseBuild({ ...build(1, 2, 3), extra: 9 }, RULES)).toEqual(build(1, 2, 3));
    for (const bad of [
      null,
      "10",
      [],
      {},
      build(10, 10, 11),
      build(10, 10, 10, 1),
      { castSpeed: 1, crit: 0, defense: 0 },
      build(-1, 0, 0),
      build(1.5, 0, 0),
      build(Number.NaN, 0, 0),
      { castSpeed: "1", crit: 0, defense: 0, ruin: 0 },
      { castSpeed: 1, crit: 0 },
    ])
      expect(parseBuild(bad, RULES), JSON.stringify(bad)).toBeNull();
    // The shipped default build is one the rules allow.
    expect(parseBuild(DEFAULT_BUILD)).toEqual(DEFAULT_BUILD);
  });

  it("moves a stat anywhere, from the points left and then the other stats", () => {
    const start = build(10, 10, 7);
    expect(pointsLeft(start, RULES)).toBe(3);
    expect(movePoints(start, "crit", 13, RULES)).toEqual(build(10, 13, 7));
    // Past the points left, the stat that has more gives first.
    expect(movePoints(start, "crit", 16, RULES)).toEqual(build(7, 16, 7));
    expect(movePoints(start, "crit", 17, RULES)).toEqual(build(6, 17, 7));
    expect(movePoints(start, "crit", 99, RULES)).toEqual(build(0, 30, 0));
    // Of three others, too, the one with the most gives.
    expect(movePoints(build(4, 4, 12, 10), "castSpeed", 7, RULES)).toEqual(build(7, 4, 10, 9));
    expect(movePoints(build(10, 10, 10), "ruin", 3, RULES)).toEqual(build(9, 9, 9, 3));
    // Lowering leaves points to spend, never below none.
    expect(movePoints(start, "defense", 2, RULES)).toEqual(build(10, 10, 2));
    expect(movePoints(start, "castSpeed", -4, RULES)).toEqual(build(0, 10, 7));
    expect(movePoints(start, "crit", 10, RULES)).toBe(start);
    expect(sameBuild(start, build(10, 10, 7))).toBe(true);
    expect(sameBuild(start, build(10, 10, 10))).toBe(false);
  });

  it("says what points do in plain words", () => {
    expect(effectText("castSpeed", 10, RULES)).toBe("+5% cast speed");
    expect(effectText("castSpeed", 1, RULES)).toBe("+0.5% cast speed");
    expect(effectText("crit", 10, RULES)).toBe("10% chance to hit or heal for 150%");
    expect(effectText("defense", 10, RULES)).toBe("5% less damage taken");
    expect(effectText("defense", 0, RULES)).toBe("0% less damage taken");
    expect(effectText("ruin", 10, RULES)).toBe("5% more damage dealt");
  });
});

describe("saved stat builds", () => {
  it("keeps one build per class across a reload", () => {
    let text: string | null = null;
    const builds = { [PLAYER_DEFAULT_CLASS]: build(3, 2, 1) };
    expect(saveBuilds({ setItem: (_key, value) => (text = value) }, builds)).toBe(true);
    const loaded = loadBuilds(stored(text));
    expect(loaded).toEqual(builds);
    expect(buildFor(loaded, PLAYER_DEFAULT_CLASS)).toEqual(build(3, 2, 1));
    expect(buildFor(loaded, "another")).toEqual(DEFAULT_BUILD);
    // An inherited name is no saved build.
    expect(buildFor(loaded, "constructor")).toEqual(DEFAULT_BUILD);
  });

  it("reads a build saved before Ruin as none in it (ADR 0165)", () => {
    const saved = JSON.stringify({ nightblade: { castSpeed: 3, crit: 2, defense: 1 } });
    expect(loadBuilds(stored(saved))).toEqual({ nightblade: build(3, 2, 1) });
  });

  it("falls back to the default build for anything corrupt or over the budget", () => {
    for (const text of [null, "", "{", "null", "3", "[]", '"x"'])
      expect(loadBuilds(stored(text)), String(text)).toEqual({});
    const over = build(STAT_RULES.points, 1, 0);
    const saved = JSON.stringify({
      [PLAYER_DEFAULT_CLASS]: over,
      nightblade: build(1, 1, 1),
      no_such_class: build(1, 1, 1),
    });
    const loaded = loadBuilds(stored(saved));
    // Each class on its own: one bad build does not lose the others.
    expect(loaded).toEqual({ nightblade: build(1, 1, 1) });
    expect(buildFor(loaded, PLAYER_DEFAULT_CLASS)).toEqual(DEFAULT_BUILD);
  });

  it("survives storage that is missing or refuses", () => {
    const refuses = () => {
      throw new Error("denied");
    };
    expect(loadBuilds(null)).toEqual({});
    expect(loadBuilds({ getItem: refuses })).toEqual({});
    expect(saveBuilds(null, {})).toBe(false);
    expect(saveBuilds({ setItem: refuses }, {})).toBe(false);
  });
});

describe("stat points at the door", () => {
  const stats = build(5, 20, 1, 3);
  const wire = { cast_speed: 5, crit: 20, defense: 1, ruin: 3 };

  it("go beside the class of every entry request, and only when given", () => {
    for (const text of [
      requests.queue("2v2", "test", stats),
      requests.createLobby("1v1", "test", stats),
      requests.joinLobby("K7P2QX", "test", stats),
      requests.challenge("Rook#42", "test", stats),
      requests.answerChallenge("Rook#42", true, "test", stats),
    ])
      expect(JSON.parse(text)).toMatchObject({ class: "test", stats: wire });
    expect(JSON.parse(requests.setStats(stats))).toEqual({ type: "set_stats", stats: wire });
    expect(JSON.parse(requests.queue("2v2", "test"))).not.toHaveProperty("stats");
  });

  it("a refused build is told in plain words, for a challenge too", () => {
    expect(noticeText("invalid_stats")).toMatch(/does not accept these stat points/);
    expect(CHALLENGE_REFUSALS.has("invalid_stats")).toBe(true);
    expect(challengeText({ with: "Rook#42", code: "invalid_stats", mine: true })).toBe(
      noticeText("invalid_stats"),
    );
  });
});
