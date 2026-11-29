import { expect, it } from "vitest";
import {
  countdownDeadline,
  countdownSeconds,
  matchMessage,
  type LinkState,
  type NetworkStatus,
} from "../../web/src/domain/network";

// The pre-round countdown on the page (ADR 0061).

it("anchors the countdown on the client's reports without stepping back up", () => {
  expect(countdownDeadline(null, null, 1000)).toBeNull();
  expect(countdownDeadline(6000, undefined, 1000)).toBeNull();
  // First report: 5 s from now.
  expect(countdownDeadline(null, 5000, 1000)).toBe(6000);
  // A later report a little off keeps the deadline; a jump re-anchors.
  expect(countdownDeadline(6000, 4600, 1250)).toBe(6000);
  expect(countdownDeadline(6000, 3000, 1250)).toBe(4250);
});

it("shows whole seconds counting down to one, then nothing", () => {
  expect(countdownSeconds(null, 0)).toBeNull();
  expect(countdownSeconds(6000, 1000)).toBe(5);
  expect(countdownSeconds(6000, 1001)).toBe(5);
  expect(countdownSeconds(6000, 2000)).toBe(4);
  expect(countdownSeconds(6000, 5999)).toBe(1);
  expect(countdownSeconds(6000, 6000)).toBeNull();
});

it("says every player has joined while the countdown runs", () => {
  const status = (countdownMs: number | null) =>
    ({ phase: "waiting", seat: 0, spectator: false, countdownMs }) as unknown as NetworkStatus;
  const link = (countdownMs: number | null) =>
    ({ phase: "open", attempt: 0, ended: null, status: status(countdownMs) }) as LinkState;
  expect(matchMessage(link(3000), false, { joined: 2, seats: 2, seat: 0 })?.text).toBe(
    "Every player has joined · the match is about to begin · you are seat 1.",
  );
  const watching = {
    ...link(3000),
    status: { ...status(3000), seat: null, spectator: true },
  } as LinkState;
  expect(matchMessage(watching, false, { joined: 2, seats: 2, seat: null })?.text).toBe(
    "Spectating · every player has joined · the match is about to begin.",
  );
  expect(matchMessage(link(null), false, { joined: 1, seats: 2, seat: 0 })?.text).toBe(
    "Waiting for every player to join (1 of 2 joined) · you are seat 1…",
  );
});
