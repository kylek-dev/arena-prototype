import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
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

const NONE = { castSpeed: 0, crit: 0, defense: 0, ruin: 0 };
const wire = (cast_speed: number, crit: number, defense: number, ruin = 0) => ({
  cast_speed,
  crit,
  defense,
  ruin,
});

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
  const slider = (name: string) =>
    screen.getByRole("slider", { name: `${name} points` }) as HTMLInputElement;
  const slide = (name: string, value: number) =>
    fireEvent.change(slider(name), { target: { value: String(value) } });
  const reset = () => screen.getByRole("button", { name: "Reset to default" }) as HTMLButtonElement;
  const total = STAT_RULES.points;

  it("spends the class's points in one slide each, saves them, and resets", async () => {
    setBuild(PLAYER_DEFAULT_CLASS, NONE);
    render(<StatPoints />);
    expect(screen.getByText(`${total} of ${total} points left`)).toBeTruthy();
    slide("Defense", 12);
    expect(
      within(screen.getByRole("group", { name: "Defense" })).getByText(/less damage/),
    ).toBeTruthy();
    expect(slider("Defense").value).toBe("12");
    expect(screen.getByText(`${total - 12} of ${total} points left`)).toBeTruthy();
    slide("Ruin", 6);
    expect(
      within(screen.getByRole("group", { name: "Ruin" })).getByText(/more damage/),
    ).toBeTruthy();
    // Past the points left, the others give theirs.
    slide("Critical strike", total);
    expect(buildOf(PLAYER_DEFAULT_CLASS)).toEqual({ ...NONE, crit: total });
    expect(screen.getByText(`0 of ${total} points left`)).toBeTruthy();
    expect(JSON.parse(localStorage.getItem(STATS_KEY) ?? "null")).toEqual({
      [PLAYER_DEFAULT_CLASS]: buildOf(PLAYER_DEFAULT_CLASS),
    });
    await userEvent.setup().click(reset());
    expect(buildOf(PLAYER_DEFAULT_CLASS)).toEqual(STAT_RULES.defaultBuild);
    expect(reset().disabled).toBe(true);
  });

  it("gives the other stats their points back when a drag returns", () => {
    render(<StatPoints />);
    const start = STAT_RULES.defaultBuild;
    fireEvent.pointerDown(slider("Defense"));
    slide("Defense", total);
    expect(buildOf(PLAYER_DEFAULT_CLASS)).toEqual({ ...NONE, defense: total });
    slide("Defense", start.defense);
    expect(buildOf(PLAYER_DEFAULT_CLASS)).toEqual(start);
    // Let go, a new move starts from what is there.
    slide("Defense", total);
    fireEvent.pointerUp(window);
    slide("Defense", 0);
    expect(buildOf(PLAYER_DEFAULT_CLASS)).toEqual(NONE);
  });

  it("keeps one build per class", () => {
    render(<StatPoints />);
    slide("Critical strike", 0);
    expect(screen.getByRole("heading", { name: /Stats · Gladiator/ })).toBeTruthy();
    act(() => classChoice.set("nightblade"));
    expect(screen.getByRole("heading", { name: /Stats · Nightblade/ })).toBeTruthy();
    expect(reset().disabled).toBe(true);
    expect(buildOf(PLAYER_DEFAULT_CLASS).crit).toBe(0);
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
    setBuild(id, { castSpeed: 1, crit: 2, defense: 3, ruin: 4 });
    fake.open();
    const stats = wire(1, 2, 3, 4);
    expect(fake.sent()).toEqual([
      hello,
      { type: "set_class", class: id },
      { type: "set_stats", stats },
      { type: "queue", mode: "1v1", class: id, stats },
    ]);
    // Queued: the build may still change.
    fake.say({ type: "queued", mode: "1v1", waiting: 1, expected_ms: null, waited_ms: 0 });
    setBuild(id, { castSpeed: 3, crit: 2, defense: 1, ruin: 0 });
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
        STAT_RULES.defaultBuild.ruin,
      ),
    );
  });
});
