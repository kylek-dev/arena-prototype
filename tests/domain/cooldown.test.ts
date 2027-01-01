import { describe, expect, it, vi } from "vitest";
import {
  cooldownNumber,
  CooldownTimeline,
  DEFAULT_COOLDOWN_NUMBERS,
} from "../../web/src/domain/abilities/cooldown-presentation";
import { defaultConfig, validateConfig } from "../../web/src/domain/preferences/schema";
import { needsImmediateDelivery } from "../../web/src/bridge/snapshot";
import { createCooldownAnimator } from "../../web/src/runtime/cooldown-animation";
import { createStore } from "../../web/src/state/store";
import { canActivate, onlyWaits, spellRecharge } from "../../web/src/domain/abilities/catalog";
import { snapshot } from "../ui/fixtures";

describe("cooldown presentation timeline", () => {
  it("reveals clockwise from the top as the authoritative fraction decreases", () => {
    const timeline = new CooldownTimeline();
    timeline.observe({ tick: 1, remaining: 1, duration: 1 }, 0);
    expect(timeline.visual(0).sweep).toBe(0);
    timeline.observe({ tick: 2, remaining: 0.75, duration: 1 }, 250);
    expect(timeline.visual(250).sweep).toBe(90);
    timeline.observe({ tick: 3, remaining: 0.5, duration: 1 }, 500);
    expect(timeline.visual(500).sweep).toBe(180);
    timeline.observe({ tick: 4, remaining: 0.25, duration: 1 }, 750);
    expect(timeline.visual(750).sweep).toBe(270);
    timeline.observe({ tick: 5, remaining: 0, duration: 1 }, 1000);
    expect(timeline.visual(1000)).toEqual({ active: false, sweep: 360, label: "" });
  });

  it("interpolates every frame and does not restart on repeated tick snapshots", () => {
    const timeline = new CooldownTimeline();
    const sample = { tick: 1, remaining: 1, duration: 1 };
    timeline.observe(sample, 0);
    expect(timeline.visual(16).sweep).toBeCloseTo(5.76);
    timeline.observe(sample, 20);
    expect(timeline.visual(32).sweep).toBeCloseTo(11.52);
    expect(timeline.visual(48).sweep).toBeGreaterThan(timeline.visual(32).sweep);
  });

  it("does not reverse a running sweep when quantized samples trail the estimate", () => {
    const timeline = new CooldownTimeline();
    timeline.observe({ tick: 1, remaining: 1, duration: 1 }, 0);
    const before = timeline.visual(80).sweep;
    timeline.observe({ tick: 2, remaining: 0.95, duration: 1 }, 80);
    expect(timeline.visual(80).sweep).toBeCloseTo(before);
    expect(timeline.visual(96).sweep).toBeGreaterThan(before);
  });

  it("never reports completion from a presentation clock and limits stale extrapolation", () => {
    const timeline = new CooldownTimeline();
    timeline.observe({ tick: 1, remaining: 0.05, duration: 1 }, 0);
    expect(timeline.visual(1000)).toMatchObject({ active: true, label: "0.1" });
    expect(timeline.visual(1000).sweep).toBeLessThan(360);
    timeline.observe({ tick: 2, remaining: 1, duration: 1 }, 1000);
    expect(timeline.visual(1150)).toEqual(timeline.visual(10000));
  });

  it("resets for a new cast, reset session, duration change and resumed snapshots", () => {
    const timeline = new CooldownTimeline();
    timeline.observe({ tick: 30, remaining: 0.2, duration: 1 }, 0);
    timeline.observe({ tick: 31, remaining: 1, duration: 1 }, 10);
    expect(timeline.visual(10).sweep).toBe(0);
    timeline.observe({ tick: 0, remaining: 0.8, duration: 1 }, 20);
    expect(timeline.visual(20).sweep).toBeCloseTo(72);
    timeline.observe({ tick: 1, remaining: 0.8, duration: 2 }, 30);
    expect(timeline.visual(30).sweep).toBe(216);
    timeline.observe({ tick: 2, remaining: 0.8, duration: 2 }, 1000);
    expect(timeline.visual(1000).sweep).toBe(216);
    timeline.observe(null, 1010);
    expect(timeline.visual(1010).active).toBe(false);
  });
});

it("bypasses HUD throttling for cooldown start/end/reset, not ordinary countdown samples", () => {
  const ready = snapshot();
  const cooling = snapshot({ cooldown: 1 });
  expect(needsImmediateDelivery(null, ready)).toBe(true);
  expect(needsImmediateDelivery(ready, cooling)).toBe(true);
  expect(needsImmediateDelivery(cooling, snapshot({ cooldown: 0.9 }))).toBe(false);
  expect(needsImmediateDelivery(cooling, ready)).toBe(true);
  expect(needsImmediateDelivery(cooling, snapshot({ tick: 0, cooldown: 0.5 }))).toBe(true);
  expect(needsImmediateDelivery(ready, snapshot({ won: true }))).toBe(true);
});

it("shares one animation loop across slots and never mutates combat readiness", () => {
  const source = createStore(snapshot({ cooldown: 1 }));
  let now = 0;
  let id = 0;
  const frames = new Map<number, FrameRequestCallback>();
  const animator = createCooldownAnimator(source, {
    now: () => now,
    request(callback) {
      frames.set(++id, callback);
      return id;
    },
    cancel(frame) {
      frames.delete(frame);
    },
  });
  const first = vi.fn();
  const second = vi.fn();
  const stopFirst = animator.subscribe(first);
  const stopSecond = animator.subscribe(second);
  expect(frames.size).toBe(1);
  now = 16;
  const callbacks = [...frames.values()];
  frames.clear();
  for (const callback of callbacks) callback(now);
  expect(first.mock.lastCall).toEqual(second.mock.lastCall);
  expect(first.mock.lastCall?.[0].sweep).toBeCloseTo(5.76);
  expect(source.get().cooldown).toBe(1);
  expect(canActivate(source.get())).toBe(false);
  expect(frames.size).toBe(1);
  source.set(snapshot());
  expect(first.mock.lastCall?.[0].active).toBe(false);
  expect(canActivate(source.get())).toBe(true);
  expect(frames.size).toBe(0);
  source.set(snapshot({ cooldown: 1 }));
  stopFirst();
  expect(frames.size).toBe(1);
  stopSecond();
  expect(frames.size).toBe(0);
});

describe("cooldown numbers", () => {
  const running = { active: true, sweep: 90, label: "1.5" };
  it("shows the number of a running cooldown unless turned off", () => {
    expect(cooldownNumber(running, { enabled: true })).toBe("1.5");
    expect(cooldownNumber(running, { enabled: false })).toBe("");
    expect(cooldownNumber({ active: false, sweep: 360, label: "" }, DEFAULT_COOLDOWN_NUMBERS)).toBe(
      "",
    );
  });

  it("defaults to shown and cleans saved settings, dropping an old threshold", () => {
    expect(defaultConfig().cooldownNumbers).toEqual({ enabled: true });
    const { cooldownNumbers: _, ...old } = defaultConfig();
    expect(validateConfig(old).cooldownNumbers).toEqual({ enabled: true });
    expect(
      validateConfig({ ...old, cooldownNumbers: { enabled: false, minSeconds: 2 } })
        .cooldownNumbers,
    ).toEqual({ enabled: false });
    expect(validateConfig({ ...old, cooldownNumbers: { enabled: "no" } }).cooldownNumbers).toEqual({
      enabled: true,
    });
  });
});

describe("a charge coming back (the user's request of 2026-12-21)", () => {
  const spec = {
    cooldown: 0,
    maxCooldown: 30,
    lockout: 0,
    status: "Ready",
    cost: 0,
    range: 0,
    castTime: 0,
    power: 0,
    charges: 1,
    maxCharges: 2,
  };
  const charged = (extra: object) =>
    ({ ...snapshot(), spells: { pulse: { ...spec, ...extra } } }) as ReturnType<typeof snapshot>;

  it("sweeps for the next charge while another is held, and stays usable", () => {
    const state = charged({ recharge: 12, maxRecharge: 30 });
    expect(spellRecharge(state, "pulse")).toEqual({ remaining: 12, duration: 30 });
    expect(canActivate(state, "pulse")).toBe(true);
  });

  it("shows the cooldown instead once no charge is held, and nothing with all held", () => {
    expect(
      spellRecharge(charged({ cooldown: 5, charges: 0, recharge: 5, maxRecharge: 30 }), "pulse"),
    ).toBeNull();
    expect(spellRecharge(charged({}), "pulse")).toBeNull();
  });
});

describe("a lit spell while the player is busy", () => {
  const at = (gcdRemaining: number, spell: object) => {
    const base = snapshot();
    const pulse = { ...base.spells?.pulse, lockout: 0, status: "Ready", ...spell };
    return {
      ...base,
      tickRate: 30,
      player: { ...base.player, gcdRemaining },
      spells: { ...base.spells, pulse },
    } as typeof base;
  };

  it("only waits under the global cooldown or the player's own cast", () => {
    expect(onlyWaits(at(30, { cooldown: 1, status: "On cooldown" }), "pulse")).toBe(true);
    expect(onlyWaits(at(0, { cooldown: 0, status: "Casting" }), "pulse")).toBe(true);
  });

  it("does not under its own longer cooldown, a lockout, a lack, or when ready", () => {
    expect(onlyWaits(at(30, { cooldown: 6, status: "On cooldown" }), "pulse")).toBe(false);
    expect(onlyWaits(at(30, { cooldown: 1, lockout: 3 }), "pulse")).toBe(false);
    expect(onlyWaits(at(0, { cooldown: 0, status: "Out of range" }), "pulse")).toBe(false);
    expect(onlyWaits(at(0, { cooldown: 0 }), "pulse")).toBe(false);
  });
});
