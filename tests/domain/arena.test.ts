import { describe, expect, it } from "vitest";
import { arenaCovered, arenaWanted } from "../../web/src/domain/arena";
import { mapProgress, settled } from "../../web/src/domain/loading";
import type { NetworkStatus } from "../../web/src/domain/network";

const status = (seat: number | null, spectator = false) =>
  ({ phase: "waiting", seat, spectator }) as NetworkStatus;
const page = { hub: "out", link: null, prematch: false, customizing: false } as const;
const match = { phase: "open", world: false, status: status(0) } as const;

describe("when an arena map is needed", () => {
  it("is for practice, a match and the character maker, not the hub or the launcher", () => {
    expect(arenaWanted(page)).toBe(true);
    expect(arenaWanted({ ...page, prematch: true })).toBe(false);
    expect(arenaWanted({ ...page, prematch: true, customizing: true })).toBe(true);
    expect(arenaWanted({ ...page, hub: "joining" })).toBe(false);
    expect(arenaWanted({ ...page, hub: "in" })).toBe(false);
    expect(arenaWanted({ ...page, link: { ...match, world: true } })).toBe(false);
    // A found match wins over the hub it is leaving.
    expect(arenaWanted({ ...page, hub: "in", link: match })).toBe(true);
    expect(arenaWanted({ ...page, link: { ...match, phase: "ended" }, prematch: true })).toBe(
      false,
    );
  });

  it("is covered until the match is joined and its map is loaded", () => {
    const [ready, loading] = [{ ready: true }, { ready: false }];
    expect(arenaCovered(false, null, loading)).toBe(false);
    expect(arenaCovered(true, null, loading)).toBe(true);
    expect(arenaCovered(true, null, ready)).toBe(false);
    // Another match on a map that already stands: still joining.
    expect(arenaCovered(true, { ...match, phase: "connecting", status: null }, ready)).toBe(true);
    expect(arenaCovered(true, { ...match, status: status(null) }, ready)).toBe(true);
    expect(arenaCovered(true, { ...match, status: status(null, true) }, ready)).toBe(false);
    expect(arenaCovered(true, match, ready)).toBe(false);
    expect(arenaCovered(true, match, loading)).toBe(true);
    // A lost connection is the reconnect banner's to show.
    expect(arenaCovered(true, { ...match, phase: "connecting" }, ready)).toBe(false);
    // An older engine has no such report.
    expect(arenaCovered(true, null, undefined)).toBe(false);
  });
});

describe("an arena map's loading bar", () => {
  const scene = (map: object) => ({
    character: { status: "ready" },
    startup: { phase: "ready" as const, ready: true, map: map as never },
  });
  it("fills with the files, then the sweep", () => {
    const at = (map: object) => mapProgress(scene({ wanted: true, ready: false, ...map }));
    expect(at({ loaded: 0, total: 0 })).toEqual({ value: 0, label: "Joining" });
    expect(at({ loaded: 5, total: 10 }).value).toBeCloseTo(0.35);
    expect(at({ loaded: 10, total: 10, warm: 0.5 }).value).toBeCloseTo(0.85);
    expect(at({ loaded: 10, total: 10, ready: true }).value).toBe(1);
  });
  it("keeps the game quiet until it is gone", () => {
    const with_ = (map: object) => settled(scene(map).startup);
    expect(with_({ wanted: true, ready: false, loaded: 0, total: 1 })).toBe(false);
    expect(with_({ wanted: true, ready: true, loaded: 1, total: 1 })).toBe(true);
    expect(with_({ wanted: false, ready: false, loaded: 0, total: 0 })).toBe(true);
    expect(settled(undefined)).toBe(false);
  });
});
