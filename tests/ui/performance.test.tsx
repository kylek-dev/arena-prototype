import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { initial } from "../../web/src/domain/preferences/schema";
import type { LinkState, NetworkStatus } from "../../web/src/domain/network";
import {
  PerformanceDisplay,
  togglePerformanceDisplay,
} from "../../web/src/features/performance/PerformanceDisplay";
import { Settings } from "../../web/src/features/settings/Settings";
import { UnitMenu } from "../../web/src/features/unit-frames/UnitMenu";
import { interaction, selectedLayout } from "../../web/src/state/session";
import { config, persistence, preferences } from "../../web/src/state/config";
import { networkLink } from "../../web/src/state/network";
import { engine } from "../../web/src/state/session";
import { closeUnitMenu } from "../../web/src/state/unit-menu";
import { createStore } from "../../web/src/state/store";
import { snapshot } from "./fixtures";

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["performance", "setInterval", "clearInterval"] });
  preferences.set(initial());
});
afterEach(() => {
  cleanup();
  networkLink.set(null);
  engine.set(null);
  closeUnitMenu();
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  clearTimeout(persistence.timer);
  vi.useRealTimers();
});

const link = (rttMs: number | null) =>
  createStore<LinkState>({
    phase: "open",
    attempt: 0,
    ended: null,
    status: { phase: "playing", rttMs } as unknown as NetworkStatus,
  });

it("turns on in Settings, then shows the frame rate and latency coloured by grade", () => {
  render(
    <>
      <Settings />
      <PerformanceDisplay />
    </>,
  );
  expect(screen.queryByRole("status", { name: /frames a second/ })).toBeNull();
  fireEvent.click(screen.getByLabelText("Show FPS and latency"));
  expect(config().frames.performance.visible).toBe(true);
  const rtt = link(42);
  networkLink.set({ state: rtt } as unknown as ReturnType<typeof networkLink.get>);
  act(() => engine.set(snapshot({ frames: 100 })));
  act(() => vi.advanceTimersByTime(500));
  act(() => engine.set(snapshot({ frames: 130 })));
  act(() => vi.advanceTimersByTime(500));
  const display = screen.getByRole("status", { name: /frames a second/ });
  expect(display.getAttribute("aria-label")).toBe("60 frames a second, 42 milliseconds latency");
  const [fps, latency] = display.querySelectorAll(".perf-reading");
  expect(fps.getAttribute("data-grade")).toBe("good");
  expect(latency.getAttribute("data-grade")).toBe("good");
  // A slow link and a slow frame rate turn red and gold.
  act(() => rtt.set({ ...rtt.get(), status: { ...rtt.get().status!, rttMs: 240 } }));
  act(() => engine.set(snapshot({ frames: 150 })));
  act(() => vi.advanceTimersByTime(500));
  expect(fps.getAttribute("data-grade")).toBe("fair");
  expect(latency.getAttribute("data-grade")).toBe("poor");
});

it("says offline in practice, and /fps's toggle hides it again", () => {
  act(() => togglePerformanceDisplay());
  render(<PerformanceDisplay />);
  act(() => vi.advanceTimersByTime(500));
  expect(screen.getByRole("status").getAttribute("aria-label")).toContain("offline");
  act(() => togglePerformanceDisplay());
  expect(screen.queryByRole("status")).toBeNull();
});

it("right-click opens the game's menu: edit its place in layout mode, or hide it", () => {
  act(() => togglePerformanceDisplay(true));
  render(
    <>
      <PerformanceDisplay />
      <UnitMenu />
    </>,
  );
  const open = () => {
    const event = new MouseEvent("contextmenu", { bubbles: true, cancelable: true });
    act(() => {
      screen.getByRole("status").dispatchEvent(event);
    });
    expect(event.defaultPrevented).toBe(true);
    return screen.getByRole("menu", { name: "FPS and latency options" });
  };
  const menu = open();
  expect([...menu.querySelectorAll("[role=menuitem]")].map((i) => i.textContent)).toEqual([
    "Edit layout",
    "Hide",
  ]);
  fireEvent.click(screen.getByRole("menuitem", { name: "Edit layout" }));
  expect(interaction.get().layout).toBe(true);
  expect(selectedLayout.get()).toBe("performance");
  act(() =>
    interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null }),
  );
  open();
  fireEvent.click(screen.getByRole("menuitem", { name: "Hide" }));
  expect(config().frames.performance.visible).toBe(false);
  expect(screen.queryByRole("status")).toBeNull();
});
