import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { CastEnd } from "../../web/src/bridge/snapshot";
import type { Entity } from "../../web/src/domain/units/selection";
import { PlayerCastBar } from "../../web/src/features/cast-bar/PlayerCastBar";
import { TRAIL_MS } from "../../web/src/features/unit-frames/health-effects";
import { UnitFrame } from "../../web/src/features/unit-frames/UnitFrame";
import { DEFAULT_ALERTS } from "../../web/src/domain/units/alerts";
const LOW_HEALTH = DEFAULT_ALERTS.lowHealth.threshold / 100;
import { clearCastEndings, ENDING_MS, observeCastEnds } from "../../web/src/runtime/cast-endings";
import { engine, interaction } from "../../web/src/state/session";
import { snapshot } from "./fixtures";

const unit = (more: Partial<Entity> = {}): Entity => ({
  id: "practice-opponent",
  name: "Enemy Bot",
  health: 80,
  maxHealth: 100,
  resource: 60,
  maxResource: 100,
  ...more,
});
const rift = (remainingTicks: number) =>
  ({ spell: "rift_bolt", remainingTicks, totalTicks: 45 }) as const;
const ended = (id: number, outcome: CastEnd["outcome"], who = "practice-opponent") =>
  act(() =>
    observeCastEnds(snapshot({ castEnds: [{ id, unit: who, spell: "rift_bolt", outcome }] })),
  );

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("requestAnimationFrame", () => 1);
  vi.stubGlobal("cancelAnimationFrame", () => {});
  clearCastEndings();
  engine.set(snapshot({ tickRate: 30 }));
  interaction.set({ panel: null, capture: null, quick: false, layout: false, hovered: null });
});
afterEach(() => {
  cleanup();
  clearCastEndings();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

it("shows how a cast ended on the frame's cast bar, then clears it", () => {
  const { rerender } = render(<UnitFrame role="target" unit={unit({ cast: rift(18) })} />);
  expect(screen.getByRole("progressbar", { name: "target casting Rift Bolt" })).toBeTruthy();
  rerender(<UnitFrame role="target" unit={unit({ cast: null })} />);
  ended(1, "cancelled");
  const bar = screen.getByRole("status", { name: "target cast Rift Bolt cancelled" });
  expect(bar.classList).toContain("cancelled");
  expect(bar.textContent).toBe("Cancelled");
  // It drains back from where the cast stood: 27 of 45 ticks.
  expect(bar.querySelector<HTMLElement>(".cast-fill")?.style.width).toBe("60%");
  act(() => vi.advanceTimersByTime(ENDING_MS.cancelled));
  expect(screen.queryByRole("status")).toBeNull();

  ended(2, "interrupted");
  const interrupted = screen.getByRole("status", { name: "target cast Rift Bolt interrupted" });
  expect(interrupted.textContent).toBe("Interrupted");
  expect(interrupted.querySelector<HTMLElement>(".cast-fill")?.style.width).toBe("100%");

  ended(3, "completed");
  const completed = screen.getByRole("status", { name: "target cast Rift Bolt completed" });
  expect(completed.textContent).toBe("Rift Bolt");
  expect(completed.querySelector(".cast-burst")).toBeTruthy();
});

it("drains a channel's bar and ends it from where it stood, in its own colour (ADR 0115)", () => {
  const channel = (remainingTicks: number) =>
    ({ spell: "test_millwheel", remainingTicks, totalTicks: 90 }) as const;
  const endChannel = (id: number, outcome: CastEnd["outcome"]) =>
    act(() =>
      observeCastEnds(
        snapshot({
          castEnds: [{ id, unit: "practice-opponent", spell: "test_millwheel", outcome }],
        }),
      ),
    );
  const { rerender } = render(<UnitFrame role="target" unit={unit({ cast: channel(72) })} />);
  const live = screen.getByRole("progressbar", { name: "target casting Test Millwheel" });
  expect(live.classList).toContain("channel");
  // 18 of 90 ticks gone: the fill has drained to 80%, notched between pulses.
  expect(live.getAttribute("aria-valuenow")).toBe("80");
  expect(live.querySelectorAll(".cast-pulse").length).toBeGreaterThan(0);
  for (const [id, outcome] of [
    [1, "interrupted"],
    [2, "completed"],
  ] as const) {
    rerender(<UnitFrame role="target" unit={unit({ cast: channel(72) })} />);
    rerender(<UnitFrame role="target" unit={unit({ cast: null })} />);
    endChannel(id, outcome);
    const bar = screen.getByRole("status", {
      name: `target cast Test Millwheel ${outcome}`,
    });
    expect(bar.classList).toContain("channel");
    // From the drained fill, never back to full.
    expect(bar.querySelector<HTMLElement>(".cast-fill")?.style.width).toBe("80%");
    act(() => vi.advanceTimersByTime(ENDING_MS[outcome]));
  }
});

it("prefers a new cast over the last one's ending, and ignores other units' endings", () => {
  const { rerender } = render(<UnitFrame role="target" unit={unit({ cast: null })} />);
  ended(1, "completed", "practice-actor-3");
  expect(screen.queryByRole("status")).toBeNull();
  ended(2, "completed");
  expect(screen.getByRole("status")).toBeTruthy();
  rerender(<UnitFrame role="target" unit={unit({ cast: rift(40) })} />);
  expect(screen.queryByRole("status")).toBeNull();
  expect(screen.getByRole("progressbar", { name: "target casting Rift Bolt" })).toBeTruthy();
});

it("plays the player's ending on the separate cast bar when it is not attached", () => {
  engine.set(snapshot({ player: { ...snapshot().player, cast: rift(10) } }));
  render(<PlayerCastBar />);
  expect(screen.getByRole("progressbar", { name: "player casting Rift Bolt" })).toBeTruthy();
  act(() => engine.set(snapshot()));
  expect(document.querySelector(".player-cast-bar")).toBeNull();
  ended(1, "interrupted", "practice-player");
  const bar = screen.getByRole("status", { name: "player cast Rift Bolt interrupted" });
  expect(bar.closest(".player-cast-bar")).toBeTruthy();
  act(() => vi.advanceTimersByTime(ENDING_MS.interrupted));
  expect(document.querySelector(".player-cast-bar")).toBeNull();
});

it("leaves a draining trail for health just lost and a wave for health gained", () => {
  const { container, rerender } = render(<UnitFrame role="target" unit={unit()} />);
  const frame = container.querySelector(".unit-frame")!;
  expect(container.querySelector(".health-trail")).toBeNull();
  rerender(<UnitFrame role="target" unit={unit({ health: 50 })} />);
  const trail = container.querySelector<HTMLElement>(".health-trail")!;
  expect([trail.style.left, trail.style.width]).toEqual(["50%", "30%"]);
  // A second hit while it drains leaves its own trail beside the first;
  // each goes on its own clock (2026-12-22).
  act(() => vi.advanceTimersByTime(TRAIL_MS / 2));
  rerender(<UnitFrame role="target" unit={unit({ health: 40 })} />);
  const both = [...container.querySelectorAll<HTMLElement>(".health-trail")];
  expect(both.map((t) => [t.style.left, t.style.width])).toEqual([
    ["50%", "30%"],
    ["40%", "10%"],
  ]);
  act(() => vi.advanceTimersByTime(TRAIL_MS / 2));
  const second = [...container.querySelectorAll<HTMLElement>(".health-trail")];
  expect(second.map((t) => [t.style.left, t.style.width])).toEqual([["40%", "10%"]]);
  // Gone by the timer even where no animation ends (reduced motion).
  act(() => vi.advanceTimersByTime(TRAIL_MS / 2));
  expect(container.querySelector(".health-trail")).toBeNull();
  rerender(<UnitFrame role="target" unit={unit({ health: 30 })} />);
  expect(container.querySelector(".health-trail")).toBeTruthy();

  rerender(<UnitFrame role="target" unit={unit({ health: 70 })} />);
  expect(container.querySelector(".health-trail")).toBeNull();
  expect(frame.classList).toContain("healing");
  expect(container.querySelector(".health-heal-wave")).toBeTruthy();
  act(() => vi.advanceTimersByTime(700));
  expect(frame.classList).not.toContain("healing");

  // A different unit in the frame (a new target) starts clean.
  rerender(<UnitFrame role="target" unit={unit({ id: "practice-actor-3", health: 20 })} />);
  expect(container.querySelector(".health-trail")).toBeNull();
  expect(frame.classList).not.toContain("healing");
});

it("pulses at low health for living, connected units only", () => {
  const low = (more: Partial<Entity>) => {
    const { container, unmount } = render(<UnitFrame role="opponent" unit={unit(more)} />);
    const result = container.querySelector(".unit-frame")!.classList.contains("low-health");
    unmount();
    return result;
  };
  expect(low({ health: LOW_HEALTH * 100 })).toBe(true);
  expect(low({ health: LOW_HEALTH * 100 + 1 })).toBe(false);
  expect(low({ health: 0 })).toBe(false);
  expect(low({ health: 10, disconnected: true })).toBe(false);
});

it("puts the spark on partly filled bars only", () => {
  const sparks = (more: Partial<Entity>) => {
    const { container, unmount } = render(<UnitFrame role="target" unit={unit(more)} />);
    const result = [".health-fill", ".resource-fill"].map(
      (fill) => !!container.querySelector(`${fill} .bar-spark`),
    );
    unmount();
    return result;
  };
  expect(sparks({})).toEqual([true, true]);
  expect(sparks({ health: 100, resource: 0 })).toEqual([false, false]);
});

it("mirrors the frame art for the units you face and shows a status's badge in its socket", () => {
  const mirrored = (role: Parameters<typeof UnitFrame>[0]["role"]) => {
    const { container, unmount } = render(<UnitFrame role={role} unit={unit()} />);
    const result = container.querySelector(".unit-frame")!.classList.contains("mirrored");
    unmount();
    return result;
  };
  expect(
    ["player", "teammate", "target", "focus", "opponent"].map((r) => mirrored(r as never)),
  ).toEqual([false, false, true, true, true]);
  const { container } = render(<UnitFrame role="target" unit={unit({ lockoutRemaining: 20 })} />);
  // The socket holds no words (the user's request of 2026-12-16): an icon
  // and its seconds; the words go across the health bar, on one line.
  const socket = container.querySelector(".unit-socket")!;
  expect(socket.querySelector(".status-glyph.locked")).not.toBeNull();
  expect(socket.textContent).toBe("0.7");
  const words = container.querySelector(".health-track .bar-value.status")!;
  expect(words.textContent).toBe("Locked out 0.7");
  expect(words.getAttribute("data-status")).toBe("locked");
  // The badge is decorative and a meter's children are not read: the
  // meter's own text says the status, then the health.
  expect(container.querySelector(".health-track")?.getAttribute("aria-valuetext")).toMatch(
    /^Locked out 0\.7, health 80/,
  );
});

it("draws the frame without its portrait when hidden, the status's badge in the name plaque", () => {
  const { container } = render(
    <UnitFrame role="target" unit={unit({ lockoutRemaining: 20 })} portrait={false} />,
  );
  const frame = container.querySelector(".unit-frame")!;
  expect(frame.classList).toContain("bare");
  expect(frame.querySelector(".unit-socket")).toBeNull();
  expect(frame.querySelector(".unit-heading .unit-status")?.textContent).toBe("0.7");
  expect(frame.querySelector(".health-track .bar-value")?.textContent).toBe("Locked out 0.7");
});

it("names the school of the longest lockout when the engine says it (ADR 0107)", () => {
  const { container } = render(
    <UnitFrame role="target" unit={unit({ lockoutRemaining: 20, lockoutSchool: "Arcane" })} />,
  );
  expect(container.querySelector(".health-track .bar-value")?.textContent).toBe(
    "Arcane locked 0.7",
  );
});

it("shows a disconnected unit with empty bars and the word across its health bar", () => {
  const { container } = render(
    <UnitFrame role="teammate" unit={unit({ disconnected: true, lockoutRemaining: 20 })} />,
  );
  const frame = container.querySelector(".unit-frame")!;
  expect(frame.classList).toContain("disconnected");
  // No badge in the socket, no words in it either.
  expect(frame.querySelector(".unit-socket")?.textContent).toBe("");
  const words = frame.querySelector(".health-track .bar-value.status")!;
  expect(words.textContent).toBe("Disconnected");
  expect(words.getAttribute("data-status")).toBe("disconnected");
  // Its bars are empty, so the meter reads out the status alone.
  expect(frame.querySelector(".health-track")?.getAttribute("aria-valuetext")).toBe("Disconnected");
});

it("names an unseen unit across its health bar, an icon in the socket", () => {
  const { container } = render(<UnitFrame role="target" unit={unit({ hidden: true })} />);
  expect(container.querySelector(".unit-socket .status-glyph.unseen")).not.toBeNull();
  expect(container.querySelector(".health-track .bar-value")?.textContent).toBe("Unseen");
});

it("draws what shields absorb past the health they guard (ADR 0103)", () => {
  const ward = (amount: number) => ({
    spell: "test_ward" as const,
    kind: "shield" as const,
    control: null,
    debuff: false,
    remainingTicks: 200,
    durationTicks: 240,
    amount,
    caster: "Player",
  });
  const { container, rerender } = render(<UnitFrame role="target" unit={unit()} />);
  expect(container.querySelector(".health-absorb")).toBeNull();
  rerender(<UnitFrame role="target" unit={unit({ health: 50, auras: [ward(10), ward(5)] })} />);
  const band = container.querySelector<HTMLElement>(".health-absorb")!;
  expect([band.style.left, band.style.width]).toEqual(["50%", "15%"]);
  // Overfull: against the bar's end.
  rerender(<UnitFrame role="target" unit={unit({ health: 100, auras: [ward(20)] })} />);
  const full = container.querySelector<HTMLElement>(".health-absorb")!;
  expect([full.style.left, full.style.width]).toEqual(["80%", "20%"]);
  // Not on a disconnected unit's frame.
  rerender(
    <UnitFrame role="target" unit={unit({ health: 50, auras: [ward(10)], disconnected: true })} />,
  );
  expect(container.querySelector(".health-absorb")).toBeNull();
});

it("grows steadily regained health without a wave per step", () => {
  const { container, rerender } = render(<UnitFrame role="player" unit={unit({ health: 40 })} />);
  const wave = () => container.querySelector(".health-heal-wave");
  rerender(<UnitFrame role="player" unit={unit({ health: 41 })} />);
  const first = wave();
  expect(first).toBeTruthy();
  for (let health = 42; health < 52; health++) {
    act(() => vi.advanceTimersByTime(100));
    rerender(<UnitFrame role="player" unit={unit({ health })} />);
    // Only the first step's wave, which ends on its own.
    expect([first, null]).toContain(wave());
  }
  expect(wave()).toBeNull();
  // A heal in the middle still has its wave.
  act(() => vi.advanceTimersByTime(100));
  rerender(<UnitFrame role="player" unit={unit({ health: 65 })} />);
  expect(wave()).toBeTruthy();
});
