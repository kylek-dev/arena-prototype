import { expect, it } from "vitest";
import {
  parseRanked,
  parseStanding,
  ratingChangeText,
  bracketStanding,
  standingText,
  tierText,
  type RankStanding,
} from "../../web/src/domain/ranked";

const PLACED = {
  mode: "2v2",
  points: 1350,
  tier: "vanguard",
  division: 3,
  played: 12,
  placements_left: 0,
  wins: 7,
  losses: 5,
  draws: 0,
};
const PLACING = {
  ...PLACED,
  points: null,
  tier: null,
  division: null,
  played: 2,
  placements_left: 3,
};

it("parses standings strictly", () => {
  expect(parseStanding(PLACED)).toEqual({
    mode: "2v2",
    points: 1350,
    tier: "vanguard",
    division: 3,
    played: 12,
    placementsLeft: 0,
    wins: 7,
    losses: 5,
    draws: 0,
  });
  expect(parseStanding(PLACING)?.points).toBeNull();
  for (const bad of [
    null,
    { ...PLACED, mode: "4v4" },
    { ...PLACED, tier: "legend" },
    { ...PLACED, tier: null },
    { ...PLACING, tier: "apex" },
    { ...PLACED, division: 4 },
    { ...PLACED, points: -5 },
    { ...PLACED, placements_left: 6 },
    { ...PLACED, wins: 1.5 },
  ])
    expect(parseStanding(bad)).toBeNull();
  const answer = { season: { name: "Preseason", preseason: true }, brackets: [PLACED, PLACING] };
  expect(parseRanked(answer)?.season).toEqual({ name: "Preseason", preseason: true });
  expect(parseRanked(answer)?.brackets).toHaveLength(2);
  expect(parseRanked({ ...answer, brackets: [{}] })).toBeNull();
  expect(parseRanked({ brackets: [] })).toBeNull();
});

it("words tiers, placements and standings", () => {
  const placed = parseStanding(PLACED) as RankStanding;
  const placing = parseStanding(PLACING) as RankStanding;
  expect(tierText(placed)).toBe("Vanguard III");
  expect(tierText({ tier: "prime", division: null })).toBe("Prime");
  expect(tierText(placing)).toBeNull();
  expect(standingText(placed)).toBe("Vanguard III · 1350");
  expect(standingText(placing)).toBe("Placements · 2 of 5 played");
  expect(standingText({ ...placing, played: 0, placementsLeft: 5 })).toBe(
    "Unrated · 5 placement matches",
  );
});

it("lays out a bracket's standing for the queue rows", () => {
  const placed = parseStanding(PLACED) as RankStanding;
  const placing = parseStanding(PLACING) as RankStanding;
  expect(bracketStanding(placed)).toEqual({ kind: "placed", tier: "Vanguard III", points: 1350 });
  expect(bracketStanding(placing)).toEqual({ kind: "placing", done: 2, total: 5 });
  expect(bracketStanding({ ...placing, played: 0, placementsLeft: 5 })).toEqual({
    kind: "placing",
    done: 0,
    total: 5,
  });
});

it("words what a ranked match did", () => {
  const placed = parseStanding(PLACED) as RankStanding;
  const placing = parseStanding(PLACING) as RankStanding;
  expect(ratingChangeText(placing, { ...placing, played: 3, placementsLeft: 2 })).toBe(
    "Placement match 3 of 5 played.",
  );
  expect(ratingChangeText(placing, placed)).toBe("Placed in Vanguard III with 1350 points.");
  expect(ratingChangeText(placed, { ...placed, points: 1370 })).toBe(
    "+20 points · Vanguard III (1370).",
  );
  expect(ratingChangeText(placed, { ...placed, points: 1410, division: 2 })).toBe(
    "+60 points · Up to Vanguard II (1410).",
  );
  expect(ratingChangeText(placed, { ...placed, points: 1290, tier: "sentinel", division: 1 })).toBe(
    "−60 points · Down to Sentinel I (1290).",
  );
});
