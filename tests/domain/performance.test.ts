import { expect, it } from "vitest";
import { fpsGrade, framesPerSecond, latencyGrade } from "../../web/src/domain/performance";
import { defaultConfig, initial, validateConfig } from "../../web/src/domain/preferences/schema";

it("grades frame rates and latency green, gold or red", () => {
  expect([60, 55, 54, 30, 29, null].map(fpsGrade)).toEqual([
    "good",
    "good",
    "fair",
    "fair",
    "poor",
    "none",
  ]);
  expect([20, 80, 81, 150, 151, null, Number.NaN].map(latencyGrade)).toEqual([
    "good",
    "good",
    "fair",
    "fair",
    "poor",
    "none",
    "none",
  ]);
});

it("reads frames a second from the engine's counter", () => {
  expect(framesPerSecond(null, { frames: 100, at: 1000 })).toBeNull();
  expect(framesPerSecond({ frames: 100, at: 1000 }, { frames: 130, at: 1500 })).toBe(60);
  // A new engine restarts its counter: no reading rather than a negative one.
  expect(framesPerSecond({ frames: 900, at: 1000 }, { frames: 10, at: 1500 })).toBeNull();
});

it("is off by default, and saved settings from before it gain it hidden", () => {
  expect(defaultConfig().frames.performance.visible).toBe(false);
  const old = structuredClone(initial().profiles[0].config) as unknown as {
    frames: Record<string, unknown>;
  };
  delete old.frames.performance;
  expect(validateConfig(old).frames.performance.visible).toBe(false);
});
