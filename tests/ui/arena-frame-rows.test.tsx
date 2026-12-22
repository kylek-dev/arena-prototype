import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { adaptSnapshot } from "../../web/src/bridge/snapshot";
import { Frames } from "../../web/src/features/unit-frames/Frames";
import { InterfaceSettings } from "../../web/src/features/settings/InterfaceSettings";
import { input } from "../../web/src/runtime/commands";
import { updateConfig } from "../../web/src/state/config";
import { engine, error, focus, interaction } from "../../web/src/state/session";
import { teamSnapshot } from "./fixtures";

const CAST = { spell: "rift_bolt", remainingTicks: 20, totalTicks: 45 };

/** A 3v3 snapshot whose first enemy (actor 1) carries `patch`. */
function arena(patch: object) {
  const valid = { ...teamSnapshot(3), maxHealth: 100 };
  return adaptSnapshot({
    ...valid,
    roster: valid.roster?.map((unit, index) => (index === 1 ? { ...unit, ...patch } : unit)),
  });
}

/** The first enemy's frame. */
function firstEnemy() {
  return within(screen.getAllByRole("region", { name: "opponent status" })[0]);
}

beforeEach(() => {
  input.cancel();
  error.set("");
  focus.set(null);
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  updateConfig((c) => ({ ...c, arenaCastTarget: true }));
});
afterEach(() => cleanup());

it("shows each diminished kind under an arena frame with its step and reset countdown", () => {
  engine.set(
    arena({
      dr: [
        { category: "stun", next: 50, ms: 12_300 },
        { category: "incapacitate", next: 25, ms: 4_000 },
        { category: "silence", next: 0, ms: 900 },
      ],
    }),
  );
  render(<Frames />);
  const row = within(firstEnemy().getByRole("list", { name: "Diminishing returns" }));
  const badges = row.getAllByRole("listitem");
  expect(badges).toHaveLength(3);
  expect(badges[0].getAttribute("aria-label")).toBe("Stun: next lasts 1/2, resets in 13 seconds");
  expect(badges[0].textContent).toBe("½13");
  expect(badges[0].querySelector("img.dr-icon")?.getAttribute("src")).toContain("stun");
  expect(badges[0].className).toContain("half");
  expect(badges[1].getAttribute("aria-label")).toBe(
    "Incapacitate: next lasts 1/4, resets in 4 seconds",
  );
  expect(badges[1].textContent).toBe("¼4");
  expect(badges[1].querySelector("img.dr-icon")?.getAttribute("src")).toContain("incapacitate");
  expect(badges[1].className).toContain("quarter");
  expect(badges[2].getAttribute("aria-label")).toBe("Silence: next immune, resets in 1 seconds");
  expect(badges[2].textContent).toBe("✕1");
  expect(badges[2].className).toContain("immune");
  // The sweep holds the share of the window still to run.
  expect(badges[0].style.getPropertyValue("--dr-left")).toBe(String(12_300 / 20_000));
  // A unit with nothing diminished shows no row; the countdown follows the
  // snapshot and the row goes once the kinds reset.
  expect(
    within(screen.getAllByRole("region", { name: "opponent status" })[1]).queryByRole("list"),
  ).toBeNull();
  act(() => engine.set(arena({ dr: [{ category: "stun", next: 50, ms: 2_000 }] })));
  expect(firstEnemy().getByRole("listitem").textContent).toBe("½2");
  act(() => engine.set(arena({ dr: [] })));
  expect(firstEnemy().queryByRole("list", { name: "Diminishing returns" })).toBeNull();
});

it("shows an arena enemy's cast on its own row beside the frame, naming its target", () => {
  engine.set(arena({ cast: CAST, castTarget: 0 }));
  const { container } = render(<Frames />);
  const enemy = firstEnemy();
  const bar = enemy.getByRole("progressbar", { name: "opponent casting Rift Bolt" });
  // Its own row, outside the frame's own cast bar place.
  expect(bar.closest(".arena-cast")).not.toBeNull();
  expect(container.querySelector(".unit-frame.opponent > .cast-track")).toBeNull();
  expect(bar.textContent).toContain("Rift Bolt");
  expect(enemy.getByText("you").closest(".arena-cast-target")?.textContent).toBe("→ at you");
  // A teammate by name.
  act(() => engine.set(arena({ cast: CAST, castTarget: 2 })));
  expect(firstEnemy().getByText("Teammate 1").closest(".arena-cast-target")).not.toBeNull();
  // No unit target: no name.
  act(() => engine.set(arena({ cast: CAST, castTarget: -1 })));
  expect(container.querySelector(".arena-cast-target")).toBeNull();
});

it("hides the cast's target with the setting off, from the unit frame settings", () => {
  engine.set(arena({ cast: CAST, castTarget: 2 }));
  const { container } = render(
    <>
      <Frames />
      <InterfaceSettings />
    </>,
  );
  expect(container.querySelector(".arena-cast-target")?.textContent).toBe("→ at Teammate 1");
  const toggle = screen.getByRole("checkbox", { name: /Show who arena enemies are casting at/ });
  expect((toggle as HTMLInputElement).checked).toBe(true);
  act(() => toggle.click());
  expect((toggle as HTMLInputElement).checked).toBe(false);
  expect(container.querySelector(".arena-cast-target")).toBeNull();
  // The bar itself stays.
  expect(
    firstEnemy().getByRole("progressbar", { name: "opponent casting Rift Bolt" }),
  ).toBeTruthy();
});

it("sizes the diminishing-returns icons from the unit frame settings", () => {
  engine.set(arena({ dr: [{ category: "fear", next: 50, ms: 5_000 }] }));
  render(
    <>
      <Frames />
      <InterfaceSettings />
    </>,
  );
  const row = () => firstEnemy().getByRole("list", { name: "Diminishing returns" });
  expect(row().style.getPropertyValue("--dr-size")).toBe("28px");
  const slider = screen.getByRole("slider", { name: "Diminishing returns icon size" });
  act(() => {
    slider.focus();
  });
  fireEvent.change(slider, { target: { value: "40" } });
  expect(row().style.getPropertyValue("--dr-size")).toBe("40px");
  updateConfig((c) => ({ ...c, arenaDrSize: 28 }));
});

it("shows no opponent frames for the hub's training dummies; a match keeps them", () => {
  render(<Frames />);
  act(() => engine.set({ ...arena({}), hub: true }));
  expect(screen.queryAllByRole("region", { name: "opponent status" })).toHaveLength(0);
  expect(screen.queryByRole("group", { name: "Opponents" })).toBeNull();
  act(() => engine.set(arena({})));
  expect(screen.getAllByRole("region", { name: "opponent status" }).length).toBeGreaterThan(0);
});
