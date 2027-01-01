import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { Nameplates } from "../../web/src/features/nameplates/Nameplates";
import { NameplateSettings } from "../../web/src/features/settings/NameplateSettings";
import { config, preferences, persistence, updateConfig } from "../../web/src/state/config";
import { initial } from "../../web/src/domain/preferences/schema";
import {
  draggingSpell,
  engine,
  error,
  focus,
  interaction,
  nameplateScene,
} from "../../web/src/state/session";
import { input } from "../../web/src/runtime/commands";
import { clearCastEndings, observeCastEnds } from "../../web/src/runtime/cast-endings";
import { snapshot, teamSnapshot } from "./fixtures";

beforeEach(() => {
  preferences.set(initial());
  input.cancel();
  engine.set(snapshot());
  nameplateScene.set(snapshot({ nameplates: [{ tag: "Opponent1", x: 0.4, y: 0.3 }] }));
  error.set("");
  focus.set(null);
  draggingSpell.set(false);
  interaction.set({
    panel: null,
    quick: false,
    layout: false,
    hovered: null,
    capture: null,
  });
});
afterEach(() => {
  cleanup();
  clearTimeout(persistence.timer);
});

/** Where a plate is moved to, and where a point of the view is, in whole px. */
const movedTo = (plate: HTMLElement) =>
  (plate.style as unknown as { translate: string }).translate.split(" ").map(Number.parseFloat);
const onScreen = (x: number, y: number) => [
  Math.round(x * window.innerWidth),
  Math.round(y * window.innerHeight),
];

it("marks the targeted plate at render rate, independently of focus and HUD delivery", () => {
  const plates = [
    { tag: "Team1" as const, x: 0.3, y: 0.4 },
    { tag: "Opponent2" as const, x: 0.5, y: 0.4 },
  ];
  engine.set(teamSnapshot(3, 1));
  focus.set("practice-actor-3");
  nameplateScene.set({ ...teamSnapshot(3, 2), nameplates: plates });
  render(<Nameplates />);
  expect(screen.getByRole("button", { pressed: true }).textContent).toBe("Teammate 1");
  act(() => nameplateScene.set({ ...teamSnapshot(3, 3), nameplates: plates }));
  expect(screen.getByRole("button", { pressed: true }).textContent).toBe("Enemy Bot 2");
  expect(engine.get()?.selectedActor).toBe(1);
  act(() => nameplateScene.set({ ...teamSnapshot(3, null), nameplates: plates }));
  expect(screen.queryByRole("button", { pressed: true })).toBeNull();
  act(() => nameplateScene.set({ ...teamSnapshot(3, 0), nameplates: plates }));
  expect(screen.queryByRole("button", { pressed: true })).toBeNull();
});

it("shows a small unit name with the health bar, targets on click and targets and attacks on right-click, never focusing or mouse look", () => {
  const { container } = render(<Nameplates />);
  const bar = screen.getByRole("button", { name: /Enemy Bot health 75\/100/ });
  expect(bar.textContent).toBe("Enemy Bot");
  expect(bar.querySelector(".nameplate-name")?.getAttribute("aria-hidden")).toBe("true");
  expect(screen.getAllByRole("button")).toHaveLength(1);
  expect(container.querySelector(".nameplate-fill")).toBeTruthy();
  fireEvent.click(bar);
  expect(input.readInput()[3]).toBe(1);
  // A right-click interacts (ADR 0146): an enemy is targeted and attacked.
  expect(fireEvent.contextMenu(bar)).toBe(false);
  expect(focus.get()).toBeNull();
  expect(input.looking).toBe(false);
  expect(input.readInput().slice(2, 4)).toEqual([1, 1]);
});

it("labels friendly and enemy plates with their roster names, never the player", () => {
  const state = teamSnapshot(3);
  nameplateScene.set({
    ...state,
    nameplates: [
      { tag: "Team1", x: 0.3, y: 0.4 },
      { tag: "Team2", x: 0.4, y: 0.4 },
      { tag: "Opponent2", x: 0.5, y: 0.4 },
    ],
  });
  render(<Nameplates />);
  expect(screen.getByText("Teammate 1")).toBeTruthy();
  expect(screen.getByText("Teammate 2")).toBeTruthy();
  expect(screen.getByText("Enemy Bot 2")).toBeTruthy();
  expect(screen.queryByText("Player")).toBeNull();
});

it("follows render-rate projections and health independently of ordinary HUD delivery", () => {
  render(<Nameplates />);
  act(() =>
    nameplateScene.set(
      snapshot({
        target: { ...snapshot().target, health: 25 },
        nameplates: [{ tag: "Opponent1", x: 0.65, y: 0.2 }],
      }),
    ),
  );
  const bar = screen.getByRole("button", { name: /health 25\/100/ });
  expect(movedTo(bar)).toEqual(onScreen(0.65, 0.2));
  expect((bar.firstElementChild as HTMLElement).style.width).toBe("25%");
  expect(engine.get()?.target.health).toBe(75);
  act(() => nameplateScene.set(snapshot({ nameplates: [] })));
  expect(screen.queryByRole("button")).toBeNull();
  act(() => nameplateScene.set(snapshot()));
  expect(screen.queryByRole("button")).toBeNull();
});

it("suppresses drag clicks and exclusive-mode interaction", () => {
  render(<Nameplates />);
  const bar = screen.getByRole("button");
  fireEvent.mouseDown(bar, { clientX: 100, clientY: 100 });
  fireEvent.click(bar, { clientX: 120, clientY: 100 });
  expect(input.select).toBe(false);
  for (const patch of [
    { layout: true },
    { quick: true },
    { capture: { action: "menu", entry: 0 as const } },
  ]) {
    act(() =>
      interaction.set({
        panel: null,
        quick: false,
        layout: false,
        hovered: null,
        capture: null,
        ...patch,
      }),
    );
    expect(screen.queryByRole("button")).toBeNull();
  }
  act(() => {
    interaction.set({ ...interaction.get(), capture: null });
    draggingSpell.set(true);
  });
  expect(screen.queryByRole("button")).toBeNull();
});

it("settings independently toggle each category using the saved profile configuration", () => {
  render(
    <>
      <Nameplates />
      <NameplateSettings />
    </>,
  );
  fireEvent.click(screen.getByRole("checkbox", { name: "Friendly nameplates" }));
  expect(config().nameplates).toEqual({ friendly: false, enemy: true });
  expect(screen.queryByRole("button", { name: /Enemy Bot/ })).toBeTruthy();
  fireEvent.click(screen.getByRole("checkbox", { name: "Enemy nameplates" }));
  expect(config().nameplates).toEqual({ friendly: false, enemy: false });
  expect(screen.queryByRole("button", { name: /Enemy Bot/ })).toBeNull();
});

it("renders an overhead cast bar while casting and a locked indicator when silenced", () => {
  nameplateScene.set(
    snapshot({
      target: {
        ...snapshot().target,
        cast: { spell: "rift_bolt", remainingTicks: 22, totalTicks: 45 },
      },
      nameplates: [{ tag: "Opponent1", x: 0.4, y: 0.3 }],
    }),
  );
  render(<Nameplates />);
  const bar = screen.getByRole("button", {
    name: /Enemy Bot health 75\/100, casting Rift Bolt/,
  });
  expect(bar.querySelector(".nameplate-cast-label")?.textContent).toBe("Rift Bolt");
  expect(bar.querySelector(".nameplate-lockout")).toBeNull();
  act(() =>
    nameplateScene.set(
      snapshot({
        target: {
          ...snapshot().target,
          cast: null,
          lockoutRemaining: 45,
        },
        nameplates: [{ tag: "Opponent1", x: 0.4, y: 0.3 }],
      }),
    ),
  );
  const lockedBar = screen.getByRole("button", {
    name: /Enemy Bot health 75\/100\./,
  });
  expect(lockedBar.querySelector(".nameplate-cast")).toBeNull();
  expect(lockedBar.querySelector(".nameplate-lockout")?.textContent).toBe("Locked");
  // With the school of the longest lock (ADR 0107), it names it.
  act(() =>
    nameplateScene.set(
      snapshot({
        target: {
          ...snapshot().target,
          cast: null,
          lockoutRemaining: 45,
          lockoutSchool: "Alchemy",
        },
        nameplates: [{ tag: "Opponent1", x: 0.4, y: 0.3 }],
      }),
    ),
  );
  expect(
    screen
      .getByRole("button", { name: /Enemy Bot health 75\/100\./ })
      .querySelector(".nameplate-lockout")?.textContent,
  ).toBe("Alchemy locked");
});

it("shares the frames' health and cast reactions: hit trail, heal wave, low pulse, cast endings", () => {
  clearCastEndings();
  const plate = { tag: "Opponent1" as const, x: 0.4, y: 0.3 };
  const scene = (target: Partial<ReturnType<typeof snapshot>["target"]>) =>
    snapshot({
      nameplates: [plate],
      target: { ...snapshot().target, ...target },
    });
  act(() =>
    nameplateScene.set(
      scene({
        health: 80,
        cast: { spell: "rift_bolt", remainingTicks: 9, totalTicks: 45 },
      }),
    ),
  );
  const { container } = render(<Nameplates />);
  const bar = () => container.querySelector<HTMLElement>("button.nameplate")!;
  expect(bar().querySelector(".nameplate-fill .bar-spark")).toBeTruthy();
  expect(bar().querySelector(".nameplate-cast .bar-spark")).toBeTruthy();

  act(() => nameplateScene.set(scene({ health: 60, cast: null, lockoutRemaining: 30 })));
  const trail = bar().querySelector<HTMLElement>(".health-trail")!;
  expect([trail.style.left, trail.style.width]).toEqual(["60%", "20%"]);
  act(() =>
    observeCastEnds(
      snapshot({
        castEnds: [
          {
            id: 1,
            unit: "practice-opponent",
            spell: "rift_bolt",
            outcome: "interrupted",
          },
        ],
      }),
    ),
  );
  // The interrupt plays before the lockout label.
  expect(bar().querySelector(".nameplate-cast.cast-ending.interrupted")?.textContent).toBe(
    "Interrupted",
  );
  expect(bar().querySelector(".nameplate-lockout")).toBeNull();
  act(() => clearCastEndings());
  expect(bar().querySelector(".nameplate-lockout")).toBeTruthy();

  act(() => nameplateScene.set(scene({ health: 20 })));
  expect(bar().classList).toContain("low-health");
  act(() => nameplateScene.set(scene({ health: 50 })));
  expect(bar().classList).toContain("healing");
  expect(bar().classList).not.toContain("low-health");
  expect(bar().querySelector(".health-heal-wave")).toBeTruthy();
});

it("applies the nameplate settings: scale, colours, stacking and the target's marks", () => {
  const plates = [
    { tag: "Opponent1" as const, x: 0.5, y: 0.5 },
    { tag: "Opponent2" as const, x: 0.502, y: 0.499 },
    { tag: "Team1" as const, x: 0.1, y: 0.5 },
  ];
  updateConfig((c) => ({
    ...c,
    nameplateStyle: { ...c.nameplateStyle, stacking: "overlap" },
  }));
  engine.set(teamSnapshot(3, 1));
  nameplateScene.set({ ...teamSnapshot(3, 1), nameplates: plates });
  render(
    <>
      <NameplateSettings />
      <Nameplates />
    </>,
  );
  const layer = document.querySelector<HTMLElement>(".nameplates")!;
  const plate = (name: RegExp) => screen.getByRole("button", { name });
  // Overlapping plates overlap when asked to; by default the orbiting light marks the target.
  expect(movedTo(plate(/Enemy Bot 2 health/))[1]).toBe(onScreen(0, 0.499)[1]);
  expect(layer.dataset.highlight).toBe("orbit");
  fireEvent.change(screen.getByLabelText("Nameplate scale"), {
    target: { value: "1.3" },
  });
  expect(layer.style.getPropertyValue("--plate-scale")).toBe("1.3");
  fireEvent.change(screen.getByLabelText("Enemy bars"), {
    target: { value: "purple" },
  });
  expect(layer.style.getPropertyValue("--plate-enemy")).toBe("var(--pal-arcane-4)");
  fireEvent.change(screen.getByLabelText("Friendly bars"), {
    target: { value: "blue" },
  });
  expect(layer.style.getPropertyValue("--plate-friendly")).toBe("var(--pal-sky-4)");
  fireEvent.change(screen.getByLabelText("When nameplates overlap"), {
    target: { value: "stack" },
  });
  expect(config().nameplateStyle.stacking).toBe("stack");
  // The plate higher on screen moves up out of the lower one's way; the
  // friendly plate far to the side stays.
  expect(movedTo(plate(/Enemy Bot health/))[1]).toBe(onScreen(0, 0.5)[1]);
  expect(movedTo(plate(/Enemy Bot 2 health/))[1]).toBeLessThan(onScreen(0, 0.499)[1] - 5);
  expect(movedTo(plate(/Teammate 1 health/))[1]).toBe(onScreen(0, 0.5)[1]);
  fireEvent.change(screen.getByLabelText("Target highlight"), {
    target: { value: "glow" },
  });
  expect(layer.dataset.highlight).toBe("glow");
  fireEvent.click(screen.getByRole("checkbox", { name: "Enlarge the target's nameplate" }));
  expect(layer.classList.contains("enlarge-target")).toBe(true);
  fireEvent.click(
    screen.getByRole("checkbox", {
      name: "Fade other nameplates while you have a target",
    }),
  );
  expect(layer.classList.contains("fade-others")).toBe(true);
  // Without a target, nothing fades.
  act(() => nameplateScene.set({ ...teamSnapshot(3, null), nameplates: plates }));
  expect(layer.classList.contains("fade-others")).toBe(false);
});

it("puts names with titles over heads: on plates, alone without one, and the player's own when chosen (ADR 0151)", () => {
  const state = teamSnapshot(3);
  const titled = {
    ...state,
    roster: state.roster?.map((unit) =>
      unit.tag === "Team1"
        ? {
            ...unit,
            name: "Wren",
            title: { name: "the Steady", position: "suffix" as const },
          }
        : unit.tag === "Opponent2"
          ? {
              ...unit,
              name: "Ash",
              title: { name: "Arena Veteran", position: "prefix" as const },
            }
          : unit,
    ),
  };
  nameplateScene.set({
    ...titled,
    nameplates: [
      { tag: "Team1", x: 0.3, y: 0.4 },
      { tag: "Opponent2", x: 0.5, y: 0.4 },
    ],
    ownPlate: { x: 0.45, y: 0.6 },
  });
  const { container } = render(
    <>
      <Nameplates />
      <NameplateSettings />
    </>,
  );
  // On each plate, centred in its side's colour, with the title in place.
  expect(container.querySelector(".nameplate.friendly .head-name")?.textContent).toBe(
    "Wren the Steady",
  );
  expect(container.querySelector(".nameplate.enemy .head-name")?.textContent).toBe(
    "Arena Veteran Ash",
  );
  // The player's own is off by default.
  expect(container.querySelector(".nameplates > .head-name")).toBeNull();
  act(() => {
    fireEvent.click(screen.getByRole("checkbox", { name: /show my own name/i }));
  });
  expect(config().unitNames.own).toBe(true);
  // A player's own name is a friendly player's: light blue (2026-12-22).
  const own = container.querySelector(".nameplates > .head-name.player") as HTMLElement;
  expect(own.textContent).toBe(titled.player.name);
  expect(movedTo(own)[0]).toBe(onScreen(0.45, 0)[0]);
  // Without enemy plates, the enemy's name stands alone where its plate
  // would be; others' names can be turned off.
  act(() => {
    fireEvent.click(screen.getByRole("checkbox", { name: "Enemy nameplates" }));
  });
  expect(container.querySelector(".nameplates > .head-name.enemy")?.textContent).toBe(
    "Arena Veteran Ash",
  );
  act(() => {
    fireEvent.click(screen.getByRole("checkbox", { name: /other characters' names/i }));
  });
  expect(container.querySelector(".nameplates > .head-name.enemy")).toBeNull();
  // The friendly plate keeps its own plain name.
  expect(container.querySelector(".nameplate.friendly .nameplate-name")?.textContent).toBe("Wren");
});

it("scales a name standing alone with the zoom, never by its font size, which pulses, and keeps a plate and its name one size (the user, 2026-12-24)", () => {
  updateConfig((c) => ({
    ...c,
    unitNames: { ...c.unitNames, own: true, others: true },
  }));
  const at = (metre: number) =>
    snapshot({
      nameplates: [{ tag: "Opponent1", x: 0.4, y: 0.3, metre }],
      ownPlate: { x: 0.5, y: 0.5, metre },
    });
  nameplateScene.set(at(0.1));
  const { container } = render(<Nameplates />);
  const find = (selector: string) => container.querySelector(selector) as HTMLElement;
  const alone = () => find(".nameplates > .head-name.world-sized");
  const scale = () => Number(alone().style.getPropertyValue("--name-scale"));
  const plate = () => {
    return [find(".nameplate").style.cssText, find(".nameplate .head-name").style.cssText];
  };
  const [near, fixed] = [scale(), plate()];
  expect(near).toBeGreaterThan(0);
  act(() => nameplateScene.set(at(0.2)));
  expect(scale()).toBeCloseTo(near * 2);
  expect(alone().style.fontSize).toBe("");
  expect(plate()).toEqual(fixed);
  // Its name still follows the name size setting.
  act(() => updateConfig((c) => ({ ...c, unitNames: { ...c.unitNames, size: 1.25 } })));
  expect(find(".nameplate .head-name").style.getPropertyValue("--name-scale")).toBe("1.25");
  // Without the plate, the name stands alone and follows the zoom.
  act(() =>
    updateConfig((c) => ({
      ...c,
      nameplates: { ...c.nameplates, enemy: false },
    })),
  );
  expect(find(".nameplates > .head-name.enemy").classList).toContain("world-sized");
});

it("draws the nearer unit's plate over the farther's, and the target's over both (the user's report of 2026-12-24)", () => {
  const plates = [
    { tag: "Opponent2" as const, x: 0.5, y: 0.42, metre: 0.08 },
    { tag: "Team1" as const, x: 0.5, y: 0.4, metre: 0.04 },
  ];
  engine.set(teamSnapshot(3, null));
  nameplateScene.set({ ...teamSnapshot(3, null), nameplates: plates });
  render(<Nameplates />);
  const z = (name: RegExp) => Number(screen.getByRole("button", { name }).style.zIndex);
  expect(z(/Enemy Bot 2/)).toBeGreaterThan(z(/Teammate 1/));
  act(() => nameplateScene.set({ ...teamSnapshot(3, 2), nameplates: plates }));
  expect(z(/Teammate 1/)).toBeGreaterThan(z(/Enemy Bot 2/));
});

it("shows the icon of a stance over the head when a unit takes it, its own player too, and not before", () => {
  const stance = (spell: string) =>
    [
      {
        spell,
        kind: "modifier",
        control: null,
        debuff: false,
        remainingTicks: 1,
        durationTicks: 1,
        amount: 0,
        caster: null,
        dispel: "None",
        untimed: true,
      },
    ] as never;
  const scene = (own: string, enemy: string) => {
    const base = snapshot({
      nameplates: [{ tag: "Opponent1", x: 0.4, y: 0.3 }],
      ownPlate: { x: 0.5, y: 0.5 },
    });
    const target = { ...base.target!, auras: stance(enemy) };
    return { ...base, player: { ...base.player, auras: stance(own) }, target };
  };
  vi.useFakeTimers();
  nameplateScene.set(scene("boneplate", "boneplate"));
  const { container } = render(<Nameplates />);
  const marks = () => [...container.querySelectorAll(".stance-mark-icon img")];
  expect(marks()).toHaveLength(0);
  act(() => nameplateScene.set(scene("coldstare", "boneplate")));
  expect(marks()).toHaveLength(1);
  const taken = marks()[0].getAttribute("src");
  act(() => nameplateScene.set(scene("coldstare", "coldstare")));
  expect(marks()).toHaveLength(2);
  act(() => nameplateScene.set(scene("boneplate", "coldstare")));
  expect(marks().some((mark) => mark.getAttribute("src") !== taken)).toBe(true);
  act(() => vi.advanceTimersByTime(1500));
  expect(marks()).toHaveLength(0);
  vi.useRealTimers();
});
