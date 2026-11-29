import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { LinkState, NetworkStatus } from "../../web/src/domain/network";
import { MatchCountdown } from "../../web/src/features/round-clock/MatchCountdown";
import { networkLink } from "../../web/src/state/network";
import { interaction } from "../../web/src/state/session";
import { createStore } from "../../web/src/state/store";

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["performance", "setInterval", "clearInterval"] });
});
afterEach(() => {
  cleanup();
  networkLink.set(null);
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  vi.useRealTimers();
});

const state = (patch: Partial<LinkState>, countdownMs: number | null) =>
  ({
    phase: "open",
    attempt: 0,
    ended: null,
    status: { phase: "waiting", seat: 0, countdownMs } as unknown as NetworkStatus,
    ...patch,
  }) as LinkState;
const shown = () => screen.queryByRole("timer", { name: "The match begins in" })?.textContent;

it("counts the seconds down while a full match waits, then shows nothing", () => {
  const link = createStore<LinkState>(state({}, null));
  networkLink.set({ state: link } as unknown as ReturnType<typeof networkLink.get>);
  render(<MatchCountdown />);
  expect(shown()).toBeUndefined();
  act(() => link.set(state({}, 4200)));
  expect(shown()).toBe("5");
  act(() => vi.advanceTimersByTime(300));
  expect(shown()).toBe("4");
  // A later report slightly off never steps the count back up.
  act(() => link.set(state({}, 4000)));
  expect(shown()).toBe("4");
  act(() => vi.advanceTimersByTime(3000));
  expect(shown()).toBe("1");
  // Run out while the client still reports 0: nothing.
  act(() => link.set(state({}, 0)));
  act(() => vi.advanceTimersByTime(1000));
  expect(shown()).toBeUndefined();
  // Started: nothing, at once.
  act(() =>
    link.set({
      ...state({}, null),
      status: { phase: "playing", seat: 0 } as unknown as NetworkStatus,
    }),
  );
  expect(shown()).toBeUndefined();
});

it("never shows in a hub world or while editing the layout", () => {
  const link = createStore<LinkState>(state({ world: true }, 3000));
  networkLink.set({ state: link } as unknown as ReturnType<typeof networkLink.get>);
  render(<MatchCountdown />);
  expect(shown()).toBeUndefined();
  act(() => link.set(state({}, 3000)));
  expect(shown()).toBe("3");
  act(() => interaction.set({ ...interaction.get(), layout: true }));
  expect(shown()).toBeUndefined();
});
