import { expect, it } from "vitest";
import {
  durationText,
  endedText,
  kindText,
  parseHistory,
  ratingText,
  record,
  sides,
  standingText,
} from "../../web/src/domain/match-history";

const player = (handle: string | null, team: number, me: boolean, standing: string) => ({
  handle,
  team,
  me,
  standing,
  left: false,
  damage_done: 120,
  damage_taken: 80,
  healing_done: 0,
  healing_received: 10,
  killing_blows: 1,
});

const ANSWER = {
  matches: [
    {
      id: "00000000000000ab",
      kind: "queue",
      mode: "2v2",
      outcome: "team_b",
      standing: "won",
      team: 1,
      seconds: 125,
      ended: 1_000_000,
      players: [
        player("Ash#0001", 0, false, "lost"),
        player("Bea#0002", 1, true, "won"),
        player(null, 0, false, "lost"),
        player("Cyd#0003", 1, false, "won"),
      ],
    },
    {
      id: "00000000000000aa",
      kind: "challenge",
      mode: "1v1",
      outcome: "time_limit",
      standing: "draw",
      team: 0,
      seconds: 1200,
      ended: 900_000,
      players: [player("Bea#0002", 0, true, "draw"), player("Dot#0004", 1, false, "draw")],
    },
  ],
};

it("parses the match history strictly", () => {
  const matches = parseHistory(ANSWER);
  expect(matches).toHaveLength(2);
  expect(matches?.[0]).toMatchObject({ mode: "2v2", standing: "won", team: 1, seconds: 125 });
  expect(matches?.[0].players[1]).toMatchObject({
    handle: "Bea#0002",
    me: true,
    damageDone: 120,
    killingBlows: 1,
  });
  expect(parseHistory({ matches: [] })).toEqual([]);
  const first = ANSWER.matches[0];
  for (const bad of [
    null,
    {},
    { matches: "none" },
    { matches: [{ ...first, id: "xyz" }] },
    { matches: [{ ...first, mode: "4v4" }] },
    { matches: [{ ...first, standing: "fled" }] },
    { matches: [{ ...first, seconds: -1 }] },
    { matches: [{ ...first, players: [{ ...first.players[0], handle: "no handle" }] }] },
    { matches: [{ ...first, players: [{ ...first.players[0], damage_done: 1.5 }] }] },
    { matches: Array.from({ length: 51 }, () => first) },
  ])
    expect(parseHistory(bad)).toBeNull();
});

it("words results, kinds, lengths and times", () => {
  expect([standingText("won"), standingText("lost"), standingText("draw")]).toEqual([
    "Victory",
    "Defeat",
    "Draw",
  ]);
  expect(kindText("challenge")).toBe("Challenge");
  expect(durationText(125)).toBe("2:05");
  expect(durationText(1200)).toBe("20:00");
  const now = 2_000_000;
  expect(endedText(now - 5, now)).toBe("Just now");
  expect(endedText(now - 60, now)).toBe("1 minute ago");
  expect(endedText(now - 7200, now)).toBe("2 hours ago");
  expect(endedText(now - 3 * 86_400, now)).toBe("3 days ago");
  // Noon UTC, so the date is the same in every time zone.
  expect(endedText(10 * 86_400 + 43_200, now, "en-US")).toBe("Jan 11, 1970");
});

it("puts my team first and tallies the record", () => {
  const matches = parseHistory(ANSWER) ?? [];
  const { mine, theirs } = sides(matches[0]);
  expect(mine.map((p) => p.handle)).toEqual(["Bea#0002", "Cyd#0003"]);
  expect(theirs.map((p) => p.handle)).toEqual(["Ash#0001", null]);
  expect(record(matches)).toEqual({ won: 1, lost: 0, draw: 1 });
});

it("reads ranked matches and words their rating changes", () => {
  const first = ANSWER.matches[0];
  const ranked = {
    ...first,
    ranked: true,
    rating: { before: 1340, after: 1358, played: 9, placed: true },
  };
  const [match] = parseHistory({ matches: [ranked] }) ?? [];
  expect(match.ranked).toBe(true);
  expect(match.rating).toEqual({ before: 1340, after: 1358, played: 9, placed: true });
  // Older answers have neither.
  expect(parseHistory(ANSWER)?.[0]).toMatchObject({ ranked: false, rating: null });
  for (const bad of [
    { ...ranked, ranked: "yes" },
    { ...ranked, rating: { before: 1, after: 2, played: 3 } },
    { ...ranked, rating: "up" },
  ])
    expect(parseHistory({ matches: [bad] })).toBeNull();
  expect(ratingText({ before: 1340, after: 1358, played: 9, placed: true })).toBe("+18");
  expect(ratingText({ before: 1358, after: 1338, played: 10, placed: true })).toBe("−20");
  expect(ratingText({ before: 0, after: 0, played: 2, placed: false })).toBe("Placement 2 of 5");
  expect(ratingText({ before: 0, after: 1210, played: 5, placed: true })).toBe("Placed: 1210");
});
