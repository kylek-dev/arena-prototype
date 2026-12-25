import { expect, it } from "vitest";
import { enteringHub, hubSceneReady } from "../../web/src/domain/hub";
import type { LinkState } from "../../web/src/domain/network";

// The scene is covered while the page enters a hub world, so the practice
// arena or the match just left never shows in between (2026-11-28 note).

const link = (patch: Partial<LinkState>) =>
  ({ phase: "idle", attempt: 0, ended: null, status: null, ...patch }) as LinkState;

it("covers while the door places the page and until the world is drawn", () => {
  expect(enteringHub("joining", null, false)).toBe(true);
  expect(enteringHub("joining", link({ phase: "ended" }), false)).toBe(true);
  expect(enteringHub("in", link({ phase: "connecting", world: true }), false)).toBe(true);
  // Open, even past the world's Welcome, until its first snapshot is drawn.
  expect(enteringHub("in", link({ phase: "open", world: true }), false)).toBe(true);
  expect(enteringHub("in", link({ phase: "open", world: true }), true)).toBe(false);
});

it("never covers otherwise, so it cannot stick", () => {
  // Reconnecting or ended: the banner and the door speak for it.
  expect(enteringHub("in", link({ phase: "reconnecting", world: true }), false)).toBe(false);
  expect(enteringHub("in", link({ phase: "ended", world: true }), false)).toBe(false);
  // Placed but holding no world link (an idle or match link): nothing to wait for.
  expect(enteringHub("in", null, false)).toBe(false);
  expect(enteringHub("in", link({ phase: "idle" }), false)).toBe(false);
  expect(enteringHub("in", link({ phase: "open" }), false)).toBe(false);
  // Out of the hub, or practice.
  expect(enteringHub("out", null, false)).toBe(false);
  expect(enteringHub("out", link({ phase: "connecting", world: true }), false)).toBe(false);
});

it("stays until the town has loaded and warmed", () => {
  const town = (ready: boolean) => ({
    hub: true,
    startup: { hub: { ready, loaded: 1, total: 2 } },
  });
  expect(hubSceneReady(null)).toBe(false);
  expect(hubSceneReady({ hub: false })).toBe(false);
  expect(hubSceneReady(town(false))).toBe(false);
  expect(hubSceneReady(town(true))).toBe(true);
  // The Proving Ground plays by the hub's rules but is not the hub.
  expect(hubSceneReady({ ...town(true), proving: true })).toBe(false);
  // An older client without the warmup is ready once it draws the world.
  expect(hubSceneReady({ hub: true, startup: {} })).toBe(true);
});
