import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { CombatText } from "../../web/src/features/combat-text/CombatText";
import { CombatErrors } from "../../web/src/features/combat-errors/CombatErrors";
import { adaptSnapshot } from "../../web/src/bridge/snapshot";
import { error, nameplateScene } from "../../web/src/state/session";
import { castError } from "../../web/src/runtime/cast-feedback";
import { nameplateNotice, setNameplates } from "../../web/src/runtime/nameplate-feedback";
import { config, persistence } from "../../web/src/state/config";
import { snapshot } from "./fixtures";
import { SPELLS } from "../../web/src/generated/spells.js";
import { combatTextSpell, validCombatText } from "../../web/src/domain/units/combat-text";

afterEach(() => {
  cleanup();
  clearTimeout(persistence.timer);
  nameplateNotice.set(null);
  castError.set(null);
  vi.useRealTimers();
});

it("renders only own outgoing numbers and follows render-rate positions and expiry", () => {
  const entry = {
    id: 1,
    source: "Player",
    target: "Opponent1",
    delta: -25,
    x: 0.4,
    y: 0.3,
    progress: 0,
  };
  error.set("");
  nameplateScene.set(
    snapshot({
      combatText: [
        entry,
        { ...entry, id: 2, delta: 20 },
        { ...entry, id: 3, source: "Opponent1" },
        { ...entry, id: 4, target: "Player" },
      ],
    }),
  );
  const { container } = render(<CombatText />);
  expect(container.querySelectorAll("span")).toHaveLength(2);
  expect(screen.getByText("25").className).toBe("damage");
  expect(screen.getByText("+20").className).toBe("healing");
  act(() => nameplateScene.set(snapshot({ combatText: [{ ...entry, x: 0.6, progress: 0.9 }] })));
  expect(screen.getByText("25").style.left).toBe("60%");
  expect(Number(screen.getByText("25").style.opacity)).toBeLessThan(0.31);
  act(() => nameplateScene.set(snapshot({ combatText: [] })));
  expect(container.querySelectorAll("span")).toHaveLength(0);
  act(() => nameplateScene.set(snapshot()));
  expect(container.querySelectorAll("span")).toHaveLength(0);
});

it("marks critical strikes and heals as CRIT, and only those (ADR 0164)", () => {
  const entry = {
    id: 1,
    source: "Player",
    target: "Opponent1",
    delta: -3600,
    critical: true,
    x: 0.4,
    y: 0.3,
    progress: 0,
  };
  error.set("");
  nameplateScene.set(
    snapshot({
      combatText: [
        entry,
        { ...entry, id: 2, delta: 1500, x: 0.8 },
        { ...entry, id: 3, delta: -2400, critical: false, y: 0.7 },
      ],
    }),
  );
  render(<CombatText />);
  expect(screen.getByText("CRIT 3,600").dataset.critical).toBe("");
  expect(screen.getByText("CRIT +1,500").className).toBe("healing");
  expect(screen.getByText("2,400").dataset.critical).toBeUndefined();
  // A blow that did nothing is never critical.
  expect(validCombatText({ ...entry, delta: 0, absorbed: 5 })).toBe(false);
});

it("writes numbers at scale short and readable (ADR 0094)", () => {
  const entry = {
    id: 1,
    source: "Player",
    target: "Opponent1",
    delta: -7_500,
    x: 0.4,
    y: 0.3,
    progress: 0,
  };
  error.set("");
  nameplateScene.set(
    snapshot({
      combatText: [
        entry,
        { ...entry, id: 2, delta: -12_500 },
        { ...entry, id: 3, delta: 9_000 },
        { ...entry, id: 4, delta: 30_000 },
      ],
    }),
  );
  render(<CombatText />);
  expect(screen.getByText("7,500").className).toBe("damage");
  expect(screen.getByText("12.5k").className).toBe("damage");
  expect(screen.getByText("+9,000").className).toBe("healing");
  expect(screen.getByText("+30k").className).toBe("healing");
});

it("rejects invalid or duplicated combat text projections", () => {
  const entry = {
    id: 1,
    source: "Player",
    target: "Opponent1",
    delta: -25,
    x: 0.4,
    y: 0.3,
    progress: 0,
  };
  for (const combatText of [
    [{ ...entry, x: NaN }],
    [{ ...entry, delta: 0 }],
    [entry, entry],
    [{ ...entry, progress: 2 }],
  ]) {
    expect(() => adaptSnapshot({ ...snapshot(), maxHealth: 100, combatText })).toThrow(
      /combat text/,
    );
  }
});

it("announces friendly/enemy toggles in yellow alongside errors, expires and restarts", () => {
  vi.useFakeTimers();
  nameplateNotice.set(null);
  castError.set({ message: "Out of range" });
  const { container } = render(<CombatErrors />);
  act(() => setNameplates("enemy", !config().nameplates.enemy));
  expect(container.querySelector(".nameplate-notice")?.textContent).toMatch(
    /Enemy nameplates (enabled|disabled)/,
  );
  expect(screen.getByText("Out of range")).toBeTruthy();
  act(() => vi.advanceTimersByTime(2000));
  act(() => setNameplates("friendly", !config().nameplates.friendly));
  act(() => vi.advanceTimersByTime(1000));
  expect(container.querySelector(".nameplate-notice")?.textContent).toMatch(/Friendly nameplates/);
  act(() => vi.advanceTimersByTime(1500));
  expect(container.querySelector(".nameplate-notice")).toBeNull();
});

it("offsets numbers that land together so they do not overlap", () => {
  const entry = {
    id: 1,
    source: "Player",
    target: "Opponent1",
    delta: -25,
    x: 0.4,
    y: 0.3,
    progress: 0,
  };
  error.set("");
  nameplateScene.set(snapshot({ combatText: [entry, { ...entry, id: 2, delta: -12 }] }));
  render(<CombatText />);
  const first = screen.getByText("25") as HTMLElement;
  const second = screen.getByText("12") as HTMLElement;
  expect(first.style.getPropertyValue("--lane-y")).toBe("0px");
  expect(second.style.getPropertyValue("--lane-y")).toBe("-26px");
  expect(second.style.getPropertyValue("--lane-x")).toBe("14px");
});

it("names the spell of each number from the generated tables (ADR 0096)", () => {
  const entry = {
    id: 1,
    source: "Player",
    target: "Opponent1",
    delta: -7_500,
    spell: "pulse" as const,
    periodic: false,
    x: 0.4,
    y: 0.3,
    progress: 0,
  };
  const pulse = SPELLS.find((row) => row.id === "pulse");
  expect(combatTextSpell(entry)?.name).toBe(pulse?.name);
  expect(combatTextSpell({ ...entry, spell: null })).toBeNull();
  // Valid: a spell, a pulse over time of a spell, no spell at all, or the
  // older shape without the fields.
  for (const ok of [
    entry,
    { ...entry, spell: "blight" as const, periodic: true },
    { ...entry, spell: null, periodic: false },
    { ...entry, spell: undefined, periodic: undefined },
  ]) {
    expect(validCombatText(ok)).toBe(true);
  }
  // Refused: a spell the data lacks, a pulse without its spell, a non-boolean flag.
  for (const bad of [
    { ...entry, spell: "fireworks" },
    { ...entry, spell: 0 },
    { ...entry, spell: null, periodic: true },
    { ...entry, periodic: "yes" },
  ]) {
    expect(validCombatText(bad as unknown as typeof entry)).toBe(false);
  }
  error.set("");
  nameplateScene.set(
    snapshot({
      combatText: [entry, { ...entry, id: 2, spell: "blight", periodic: true, delta: -1_500 }],
    }),
  );
  render(<CombatText />);
  expect(screen.getByText("7,500").dataset.spell).toBe("pulse");
  expect(screen.getByText("7,500").dataset.periodic).toBeUndefined();
  expect(screen.getByText("1,500").dataset.spell).toBe("blight");
  expect(screen.getByText("1,500").dataset.periodic).toBe("");
});
