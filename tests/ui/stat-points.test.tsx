import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { STATS_KEY } from "../../web/src/domain/stats";
import type { LinkState } from "../../web/src/domain/network";
import { CharacterWindow } from "../../web/src/features/character/CharacterWindow";
import { StatPoints } from "../../web/src/features/character/StatPoints";
import { PLAYER_DEFAULT_CLASS, STAT_RULES } from "../../web/src/generated/spells.js";
import { type Account, LOADING_ACCOUNT } from "../../web/src/runtime/account";
import type { Link } from "../../web/src/runtime/network";
import { accountService } from "../../web/src/state/account";
import { classChoice, customChoice, customClass } from "../../web/src/state/class-choice";
import { networkLink } from "../../web/src/state/network";
import { buildOf, setBuild, statBuilds } from "../../web/src/state/stat-builds";
import { createStore } from "../../web/src/state/store";
import { TooltipProvider } from "../../web/src/ui/Tooltip";
import { fakeQueue } from "./fake-queue";

// Stat points (ADR 0164) in the Character window, and as the door hears them.

const NONE = { castSpeed: 0, crit: 0, defense: 0 };
const wire = (cast_speed: number, crit: number, defense: number) => ({ cast_speed, crit, defense });

beforeEach(() => {
  localStorage.clear();
  classChoice.set(PLAYER_DEFAULT_CLASS);
  customClass.set(null);
  statBuilds.set({});
});
afterEach(() => {
  cleanup();
  networkLink.set(null);
});

describe("the Stats section", () => {
  const row = (name: string) => screen.getByRole("group", { name });
  const button = (name: string) => screen.getByRole("button", { name }) as HTMLButtonElement;

  it("spends the class's points up to the budget, saves them, and resets", async () => {
    const user = userEvent.setup();
    setBuild(PLAYER_DEFAULT_CLASS, NONE);
    render(<StatPoints />);
    const total = STAT_RULES.points;
    expect(screen.getByText(`${total} of ${total} points left`)).toBeTruthy();
    expect(button("Remove a point from Defense").disabled).toBe(true);
    await user.click(button("Add a point to Defense"));
    expect(within(row("Defense")).getByText(/% less damage taken/)).toBeTruthy();
    expect(buildOf(PLAYER_DEFAULT_CLASS)).toEqual({ ...NONE, defense: 1 });
    // Shift moves five, and never past the budget.
    await user.keyboard("{Shift>}");
    await user.click(button("Add a point to Critical strike"));
    expect(buildOf(PLAYER_DEFAULT_CLASS).crit).toBe(Math.min(5, total - 1));
    for (let spent = 0; spent < total; spent += 5) {
      if (!button("Add a point to Cast speed").disabled)
        await user.click(button("Add a point to Cast speed"));
    }
    await user.keyboard("{/Shift}");
    expect(screen.getByText(`0 of ${total} points left`)).toBeTruthy();
    for (const stat of ["Cast speed", "Critical strike", "Defense"])
      expect(button(`Add a point to ${stat}`).disabled).toBe(true);
    expect(JSON.parse(localStorage.getItem(STATS_KEY) ?? "null")).toEqual({
      [PLAYER_DEFAULT_CLASS]: buildOf(PLAYER_DEFAULT_CLASS),
    });
    await user.click(button("Reset to default"));
    expect(buildOf(PLAYER_DEFAULT_CLASS)).toEqual(STAT_RULES.defaultBuild);
    expect(button("Reset to default").disabled).toBe(true);
  });

  it("works from the keyboard and keeps one build per class", async () => {
    const user = userEvent.setup();
    render(<StatPoints />);
    button("Remove a point from Critical strike").focus();
    await user.keyboard("{Enter}");
    expect(buildOf(PLAYER_DEFAULT_CLASS).crit).toBe(STAT_RULES.defaultBuild.crit - 1);
    expect(screen.getByRole("heading", { name: /Stats · Gladiator/ })).toBeTruthy();
    act(() => classChoice.set("nightblade"));
    expect(screen.getByRole("heading", { name: /Stats · Nightblade/ })).toBeTruthy();
    expect(button("Reset to default").disabled).toBe(true);
  });

  it("says that a match keeps its stats, and a hub world does not", () => {
    const state = createStore<LinkState>({ phase: "open", attempt: 0, ended: null, status: null });
    networkLink.set({ state } as unknown as Link);
    render(<StatPoints />);
    expect(screen.getByText(/apply from your next match/)).toBeTruthy();
    act(() => state.set({ ...state.get(), world: true }));
    expect(screen.queryByText(/apply from your next match/)).toBeNull();
  });

  it("never keeps a build over the budget", () => {
    expect(setBuild(PLAYER_DEFAULT_CLASS, { ...NONE, crit: STAT_RULES.points + 1 })).toBe(false);
    expect(buildOf(PLAYER_DEFAULT_CLASS)).toEqual(STAT_RULES.defaultBuild);
  });
});

describe("the Character window's stats", () => {
  afterEach(() => accountService.set(null));
  const show = async (me: object) => {
    accountService.set({
      state: createStore({ ...LOADING_ACCOUNT, me }),
    } as unknown as Account);
    render(<CharacterWindow />, { wrapper: TooltipProvider });
    await act(async () => {});
  };

  it("are there for a guest, beside the log-in line", async () => {
    await show({ account: null, admin: false, login: true, handle: null, rename_at: null });
    expect(screen.getByText(/Log in on the launcher page/)).toBeTruthy();
    expect(screen.getByRole("region", { name: "Stats" })).toBeTruthy();
  });
});

describe("the door hears the stat points", () => {
  const door = () =>
    fakeQueue(undefined, {
      classChoice: () => classChoice.get(),
      customClass: customChoice,
      statBuild: buildOf,
    });
  const hello = { type: "hello", guest: "07".repeat(16) };

  it("after the class, with each request, and as they are when an offline one goes out", () => {
    const fake = door();
    const id = PLAYER_DEFAULT_CLASS;
    fake.queue.queue("1v1");
    setBuild(id, { castSpeed: 1, crit: 2, defense: 3 });
    fake.open();
    const stats = wire(1, 2, 3);
    expect(fake.sent()).toEqual([
      hello,
      { type: "set_class", class: id },
      { type: "set_stats", stats },
      { type: "queue", mode: "1v1", class: id, stats },
    ]);
    // Queued: the build may still change.
    fake.say({ type: "queued", mode: "1v1", waiting: 1, expected_ms: null, waited_ms: 0 });
    setBuild(id, { castSpeed: 3, crit: 2, defense: 1 });
    fake.queue.statsChanged();
    expect(fake.sent().slice(4)).toEqual([{ type: "set_stats", stats: wire(3, 2, 1) }]);
    // Another class brings its own.
    classChoice.set("nightblade");
    setBuild("nightblade", { ...NONE, crit: 4 });
    fake.queue.classChanged();
    expect(fake.sent().slice(5)).toEqual([
      { type: "set_class", class: "nightblade" },
      { type: "set_stats", stats: wire(0, 4, 0) },
    ]);
  });

  it("a declined challenge carries neither, and nothing goes out while offline", () => {
    const fake = door();
    fake.queue.statsChanged();
    expect(fake.sockets).toHaveLength(0);
    fake.queue.connect();
    fake.open();
    fake.say({ type: "challenged", from: "Rook#0042", remaining_ms: 30_000 });
    fake.queue.answerChallenge("Rook#0042", false);
    expect(fake.sent().at(-1)).toEqual({
      type: "answer_challenge",
      from: "Rook#0042",
      accept: false,
    });
  });

  it("a custom lobby's own class brings that class's points", () => {
    const fake = door();
    customClass.set("test");
    setBuild("test", { ...NONE, defense: 7 });
    fake.queue.connect();
    fake.open();
    fake.queue.createLobby("1v1");
    expect(fake.sent().at(-1)).toMatchObject({ class: "test", stats: wire(0, 0, 7) });
    fake.queue.queue("1v1");
    expect(fake.sent().at(-1)).toMatchObject({ class: PLAYER_DEFAULT_CLASS });
    expect(fake.sent().at(-1).stats).toEqual(
      wire(
        STAT_RULES.defaultBuild.castSpeed,
        STAT_RULES.defaultBuild.crit,
        STAT_RULES.defaultBuild.defense,
      ),
    );
  });
});
