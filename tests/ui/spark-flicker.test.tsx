import { cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { SparkLight } from "../../web/src/features/unit-frames/health-effects";
import { sparkBrightness } from "../../web/src/runtime/spark-flicker";

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it("dims a spark to seven tenths and back every 1.8 seconds", () => {
  expect(sparkBrightness(0)).toBe(1);
  expect(sparkBrightness(450)).toBeCloseTo(0.85);
  expect(sparkBrightness(900)).toBeCloseTo(0.7);
  expect(sparkBrightness(1800)).toBe(1);
});

it("flickers each spark from its own start, with one timer that stops with the last", () => {
  const first = render(<SparkLight />);
  vi.advanceTimersByTime(900);
  const second = render(<SparkLight />);
  const light = (view: typeof first) =>
    Number(view.container.querySelector<HTMLElement>(".bar-spark")!.style.opacity);
  vi.advanceTimersByTime(900);
  expect(light(first)).toBeCloseTo(1);
  expect(light(second)).toBeCloseTo(0.7);
  expect(vi.getTimerCount()).toBe(1);
  first.unmount();
  expect(vi.getTimerCount()).toBe(1);
  second.unmount();
  expect(vi.getTimerCount()).toBe(0);
});

it("holds sparks steady for players who ask for less motion", () => {
  vi.stubGlobal("matchMedia", () => ({ matches: true }));
  const { container } = render(<SparkLight />);
  vi.advanceTimersByTime(900);
  expect(container.querySelector<HTMLElement>(".bar-spark")!.style.opacity).toBe("");
});
