import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import type { LinkState, NetworkStatus } from "../../web/src/domain/network";
import { ArenaCover } from "../../web/src/features/loading/ArenaCover";
import { networkLink, remoteHandles } from "../../web/src/state/network";
import { engine, prematch } from "../../web/src/state/session";
import { createStore } from "../../web/src/state/store";

afterEach(() => {
  cleanup();
  networkLink.set(null);
  remoteHandles.set(null);
  engine.set(null);
  prematch.set(false);
});

const link = (status: Partial<NetworkStatus> | null) =>
  ({ phase: "open", attempt: 0, ended: null, status }) as LinkState;
const scene = (map: object) =>
  ({
    startup: { phase: "ready", ready: true, pending: 0, timedOut: false, map },
  }) as unknown as ReturnType<typeof engine.get>;

it("covers a match until its map stands, with who has loaded by team", () => {
  const state = createStore<LinkState>(link(null));
  networkLink.set({ state } as unknown as ReturnType<typeof networkLink.get>);
  remoteHandles.set(["Rook#1", "Ash#2"]);
  engine.set(scene({ wanted: false, ready: false, name: null, loaded: 0, total: 0 }));
  render(<ArenaCover />);
  expect(screen.getByRole("heading", { name: "Loading the arena" })).toBeTruthy();
  act(() => {
    state.set(link({ phase: "waiting", seat: 0, loading: { loaded: [false, true], ms: 9000 } }));
    engine.set(scene({ wanted: true, ready: false, name: "Pit", loaded: 1, total: 4 }));
  });
  expect(screen.getByRole("heading", { name: "Pit" })).toBeTruthy();
  expect(screen.getByRole("list", { name: "Your team" }).textContent).toBe("Rook#1Loading");
  expect(screen.getByRole("list", { name: "Enemy team" }).textContent).toBe("Ash#2Ready");
  act(() => engine.set(scene({ wanted: true, ready: true, name: "Pit", loaded: 4, total: 4 })));
  expect(screen.queryByRole("status")).toBeNull();
});

it("shows nothing behind the launcher page, which needs no arena", () => {
  engine.set(scene({ wanted: false, ready: false, name: null, loaded: 0, total: 0 }));
  prematch.set(true);
  render(<ArenaCover />);
  expect(screen.queryByRole("status")).toBeNull();
  act(() => prematch.set(false));
  expect(screen.getByRole("status")).toBeTruthy();
  // Nor does the Proving Ground, which stands on ground of its own.
  act(() => engine.set({ ...engine.get()!, proving: true }));
  expect(screen.queryByRole("status")).toBeNull();
});
