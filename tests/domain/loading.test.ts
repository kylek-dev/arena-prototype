import { expect, it } from "vitest";
import { arenaProgress, arrivalProgress, hubProgress, percent } from "../../web/src/domain/loading";

// Both loading screens fill one bar from real progress (2026-12-12).

const startup = (patch: object) => ({
  phase: "assets",
  ready: false,
  loaded: 0,
  total: 10,
  warm: 0,
  ...patch,
});

it("fills the arena's bar from the download, then the assets, then the sweep", () => {
  expect(arenaProgress(null, null)).toEqual({ value: 0, label: "Downloading the game" });
  expect(arenaProgress({ loaded: 50, total: 100 }, null).value).toBeCloseTo(0.2);
  expect(arenaProgress({ loaded: 100, total: 100 }, null)).toEqual({
    value: 0.4,
    label: "Starting the game",
  });
  const assets = arenaProgress(null, { startup: startup({ loaded: 5 }) });
  expect(assets.label).toBe("Loading characters and textures");
  expect(assets.value).toBeCloseTo(0.6);
  const sweep = arenaProgress(null, {
    startup: startup({ phase: "warming", loaded: 10, warm: 0.5 }),
  });
  expect(sweep.label).toBe("Preparing the graphics");
  expect(sweep.value).toBeCloseTo(0.9);
  expect(arenaProgress(null, { startup: startup({ phase: "ready", ready: true }) }).value).toBe(1);
  // A size that could not be read leaves the bar at the start, not broken.
  expect(arenaProgress({ loaded: 10, total: 0 }, null).value).toBe(0);
});

it("fills the hub's bar from the town's models, then its sweep", () => {
  const town = (patch: object) => ({
    hub: true,
    startup: startup({
      ready: true,
      hub: { ready: false, loaded: 0, total: 40, warm: 0, ...patch },
    }),
  });
  expect(hubProgress(null)).toEqual({ value: 0, label: "Entering the hub" });
  expect(hubProgress({ hub: false })).toEqual({ value: 0, label: "Entering the hub" });
  const models = hubProgress(town({ loaded: 20 }));
  expect(models.label).toBe("Loading the town");
  expect(models.value).toBeCloseTo(0.425);
  const sweep = hubProgress(town({ loaded: 40, warm: 0.5 }));
  expect(sweep.label).toBe("Preparing the town");
  expect(sweep.value).toBeCloseTo(0.925);
  expect(hubProgress(town({ loaded: 40, ready: true })).value).toBe(1);
  expect([0, 0.004, 0.425, 1, 2].map(percent)).toEqual([0, 0, 43, 100, 100]);
});

it("runs one bar through the game's start and the town on the way to the hub", () => {
  const ready = { phase: "ready", ready: true };
  const town = (loaded: number, done = false) => ({
    hub: true,
    startup: { ...ready, hub: { ready: done, loaded, total: 10 } },
  });
  const steps = [
    arrivalProgress(null, null),
    arrivalProgress({ loaded: 5, total: 10 }, null),
    arrivalProgress(null, { startup: { phase: "assets", ready: false, loaded: 5, total: 10 } }),
    // The game has started and the hub has not answered yet.
    arrivalProgress(null, { startup: ready }),
    arrivalProgress(null, town(5)),
    arrivalProgress(null, town(10, true)),
  ].map((step) => step.value);
  expect(steps[0]).toBe(0);
  expect(steps.at(-1)).toBe(1);
  expect([...steps].sort((a, b) => a - b)).toEqual(steps);
});
