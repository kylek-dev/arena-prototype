// The combat log panel and the death recap (ADR 0123): opened by their keys,
// filtered, three heights, the recap opened by hand (never by a death),
// dismissed and reopened, and listed on the scoreboard.
import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it } from "vitest";
import type { Snapshot } from "../../web/src/bridge/snapshot";
import type { LogEvent } from "../../web/src/domain/combat-log";
import { defaultConfig } from "../../web/src/domain/preferences/schema";
import { initial } from "../../web/src/domain/preferences/schema";
import { CombatLogPanel, LOG_RENDER_LIMIT } from "../../web/src/features/combat-log/CombatLogPanel";
import { DeathRecap } from "../../web/src/features/combat-log/DeathRecap";
import { DeathRecaps } from "../../web/src/features/combat-log/DeathRecaps";
import { SPELLS } from "../../web/src/generated/spells.js";
import {
  clearCombatLog,
  combatLog,
  combatLogPanel,
  logUnits,
  observeCombatLog,
  recapShown,
  shownRecap,
} from "../../web/src/runtime/combat-log";
import { dispatch } from "../../web/src/runtime/commands";
import { preferences } from "../../web/src/state/config";
import { engine, interaction } from "../../web/src/state/session";
import { teamSnapshot } from "./fixtures";

const name = (id: string) => SPELLS.find((row) => row.id === id)?.name as string;

function base(spectating = false): Snapshot {
  return { ...teamSnapshot(1), tickRate: 30, spectating };
}
function feed(events: LogEvent[], tick = 60, spectating = false) {
  act(() => observeCombatLog({ ...base(spectating), tick, combatLog: events }));
}
const hit: LogEvent = {
  id: 1,
  tick: 50,
  kind: "hit",
  actor: 1,
  target: 0,
  amount: 2400,
  source: "spell",
  spell: "rift_bolt",
};
const heal: LogEvent = {
  id: 2,
  tick: 50,
  kind: "heal",
  actor: 0,
  target: 0,
  amount: 900,
  source: "spell",
  spell: "mend",
};
const died: LogEvent = {
  id: 3,
  tick: 50,
  kind: "died",
  actor: 0,
  killer: 1,
  source: "spell",
  spell: "rift_bolt",
  health: 2400,
};
const cleared: LogEvent = {
  id: 4,
  tick: 50,
  kind: "auraCleared",
  actor: 1,
  target: 0,
  spell: "blight",
  aura: { kind: "damageOverTime", control: null, debuff: true },
  ticks: 60,
};

const panel = () => document.querySelector(".combat-log-panel") as HTMLElement | null;
const lines = () =>
  [...document.querySelectorAll(".combat-log-lines .log-line")].map((l) => l.textContent);

beforeEach(() => {
  preferences.set(initial());
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  engine.set(base());
  clearCombatLog();
  combatLogPanel.set({ ...combatLogPanel.get(), open: false, height: "medium" });
});
afterEach(cleanup);

it("binds the log and recap keys by default", () => {
  const bindings = defaultConfig().bindings;
  expect(bindings.combatLog[0]?.code).toBe("KeyL");
  expect(bindings.deathRecap[0]?.code).toBe("KeyK");
});

it("opens with its key, shows readable lines, filters and changes height", async () => {
  render(<CombatLogPanel />);
  expect(panel()).toBeNull();
  act(() => dispatch("combatLog"));
  expect(panel()).not.toBeNull();
  expect(screen.getByText("Nothing yet.")).toBeTruthy();
  feed([hit, heal]);
  expect(lines()).toEqual([
    expect.stringContaining(`${name("rift_bolt")} (Enemy Bot) hits you for 2,400`),
    expect.stringContaining(`Your ${name("mend")} heals you for 900`),
  ]);
  // The same feed again (the engine repeats it for a second) adds nothing.
  feed([hit, heal], 61);
  expect(lines()).toHaveLength(2);
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "Healing" }));
  expect(lines()).toHaveLength(1);
  expect(screen.getByRole("button", { name: "Healing" }).getAttribute("aria-pressed")).toBe(
    "false",
  );
  await user.click(screen.getByRole("radio", { name: "Target" }));
  // The target (the enemy) dealt the hit.
  expect(lines()).toHaveLength(1);
  expect(panel()?.classList.contains("medium")).toBe(true);
  await user.click(screen.getByRole("button", { name: /Height/ }));
  expect(panel()?.classList.contains("tall")).toBe(true);
  await user.click(screen.getByRole("button", { name: "Close combat log" }));
  expect(panel()).toBeNull();
});

it("never opens the recap on the player's death; its key opens it and Dismiss closes it", async () => {
  render(
    <>
      <DeathRecap />
      <DeathRecaps />
    </>,
  );
  feed([hit, heal, died, cleared]);
  // Falling (and so losing a match) pops nothing up (2v2 playtest, 2026-12-21).
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(recapShown.get()).toBeNull();
  act(() => dispatch("deathRecap"));
  const recap = screen.getByRole("dialog", { name: "You died" });
  expect(recap.textContent).toContain(`Killing blow: ${name("rift_bolt")} (Enemy Bot) for 2,400`);
  expect(recap.textContent).toContain("Damage taken2,400");
  expect(recap.textContent).toContain("Healing taken900");
  expect(recap.textContent).toContain(`${name("blight")} (Enemy Bot) · 2 s left`);
  expect(recap.textContent).toContain("Top damage");
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "Dismiss" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  act(() => dispatch("deathRecap"));
  expect(screen.getByRole("dialog", { name: "You died" })).toBeTruthy();
  act(() => dispatch("deathRecap"));
  expect(screen.queryByRole("dialog")).toBeNull();
  // The scoreboard's list opens it too.
  await user.click(screen.getByRole("button", { name: /You · 0:01/ }));
  expect(recapShown.get()).toBe(died.id);
});

it("never opens a recap by itself for a spectator, and a new round clears the log", () => {
  render(<DeathRecap />);
  feed([died], 60, true);
  expect(screen.queryByRole("dialog")).toBeNull();
  // The tick going back is a new round: the log starts empty.
  feed([], 10, true);
  act(() => dispatch("deathRecap"));
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("draws only the newest lines and hides while the layout, quick binding or a capture is on", () => {
  render(<CombatLogPanel />);
  act(() => dispatch("combatLog"));
  const many: LogEvent[] = Array.from({ length: LOG_RENDER_LIMIT + 50 }, (_, i) => ({
    ...hit,
    id: 100 + i,
    tick: 50,
    amount: i + 1,
  }));
  feed(many);
  const drawn = lines();
  expect(drawn).toHaveLength(LOG_RENDER_LIMIT);
  expect(drawn[drawn.length - 1]).toContain(`for ${LOG_RENDER_LIMIT + 50} `);
  expect(combatLog.get().lines).toHaveLength(LOG_RENDER_LIMIT + 50);
  for (const mode of [
    { layout: true },
    { quick: true },
    { capture: { action: "menu", entry: 0 as const } },
  ]) {
    act(() => interaction.set({ ...interaction.get(), ...mode }));
    expect(panel(), JSON.stringify(mode)).toBeNull();
    act(() =>
      interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null }),
    );
    expect(panel()).not.toBeNull();
  }
});

it("works a recap out once as it opens, and times deaths from the gates opening", () => {
  render(<DeathRecaps />);
  feed([hit, died]);
  act(() => dispatch("deathRecap"));
  const opened = shownRecap.get();
  expect(opened?.id).toBe(died.id);
  // Later events leave the open recap as it was.
  feed([{ ...heal, id: 9, tick: 70 }], 80);
  expect(shownRecap.get()).toBe(opened);
  // A 30-tick preparation phase: the death at tick 50 is 0:00 into the round.
  act(() => engine.set({ ...base(), preparationTicks: 30 }));
  expect(screen.getByRole("button", { name: /You · 0:00/ })).toBeTruthy();
});

it("starts a new log on a practice restart and on a new session", () => {
  feed([hit, heal]);
  expect(combatLog.get().events).toHaveLength(2);
  act(() => dispatch("reset"));
  expect(combatLog.get().events).toHaveLength(0);
  feed([{ ...hit, id: 20 }]);
  expect(combatLog.get().events).toHaveLength(1);
  // The same tick, but now a networked match: another session.
  act(() =>
    observeCombatLog({ ...base(), tick: 61, networked: true, combatLog: [{ ...heal, id: 21 }] }),
  );
  expect(combatLog.get().events.map((e) => e.id)).toEqual([21]);
});

it("names summons with their owner, and without a roster only the selected unit", () => {
  const withSummon = {
    ...base(),
    summons: [{ actor: 4, name: "Wolf", owner: 1 }],
  } as unknown as Snapshot;
  expect(logUnits(withSummon).names.get(4)).toBe("Wolf (Enemy Bot)");
  const bare = { ...base(), roster: undefined, selectedActor: 3, selected: true };
  const names = logUnits(bare).names;
  expect(names.get(3)).toBe(bare.target.name);
  expect(names.has(1)).toBe(false);
  expect(names.get(0)).toBe(bare.player.name);
});
