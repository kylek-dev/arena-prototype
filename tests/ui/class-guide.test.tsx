import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { ClassGuide } from "../../web/src/features/class-guide/ClassGuide";
import { ClassPicker } from "../../web/src/features/class-picker/ClassPicker";
import { WindowDock } from "../../web/src/features/launcher/WindowDock";
import { Spellbook } from "../../web/src/features/spellbook/Spellbook";
import { Frames } from "../../web/src/features/unit-frames/Frames";
import { UnitMenu } from "../../web/src/features/unit-frames/UnitMenu";
import { Nameplates } from "../../web/src/features/nameplates/Nameplates";
import { DeathRecap } from "../../web/src/features/combat-log/DeathRecap";
import { shownRecap } from "../../web/src/runtime/combat-log";
import { contextFor, spellDescription } from "../../web/src/domain/abilities/tooltip-template";
import { spellRow } from "../../web/src/domain/casting";
import { classEmblem, PASSIVE_SYMBOL, passivesOf } from "../../web/src/domain/class-icons";
import {
  classById,
  classLabel,
  GUIDE_LISTS,
  GUIDE_STEPS,
  guideClasses,
  kitOf,
} from "../../web/src/domain/classes";
import { installInput } from "../../web/src/runtime/input-router";
import { input } from "../../web/src/runtime/commands";
import { CLASSES, DEFAULT_CLASS, SPELLS, type ClassRow } from "../../web/src/generated/spells.js";
import { classChoice } from "../../web/src/state/class-choice";
import { engine, focus, interaction, nameplateScene } from "../../web/src/state/session";
import { closeUnitMenu } from "../../web/src/state/unit-menu";
import { classGuide, openClassGuide } from "../../web/src/state/windows";
import { TooltipProvider } from "../../web/src/ui/Tooltip";
import { snapshot, teamSnapshot } from "./fixtures";

// The class guide (ADR 0124): each class's guide from the class table,
// headed in its class colour, with its abilities' icons and tooltips; opened
// from the class picker, the spellbook and a unit's menu; never a fixture.

const LISTED = guideClasses();
/** A class the guide lists other than the default, preferring one in
 * development (its guide is written ahead of its kit). */
const OTHER = LISTED.find((row) => !row.playable) ?? LISTED.find((row) => row.id !== DEFAULT_CLASS);
const FIXTURES = CLASSES.filter((row) => row.fixture);

beforeEach(() => {
  localStorage.clear();
  classChoice.set(DEFAULT_CLASS);
  focus.set(null);
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
});
afterEach(() => {
  cleanup();
  closeUnitMenu();
  classGuide.set(null);
  shownRecap.set(null);
  nameplateScene.set(null);
  engine.set(null);
});

const guideWindow = () => screen.getByRole("dialog", { name: "Class guide" });
const shownClass = () => within(guideWindow()).getByRole("heading", { level: 3 }).textContent ?? "";

describe("one class's guide", () => {
  it("heads every listed class in its colour and shows each part of its guide", () => {
    for (const row of LISTED) {
      const { container, unmount } = render(<ClassGuide row={row} />);
      const article = container.querySelector("article") as HTMLElement;
      // The class colour is its palette swatch, read by the name (no literal colours).
      expect(article.style.getPropertyValue("--class-colour")).toBe(`var(--pal-${row.colour})`);
      expect(screen.getByRole("heading", { level: 3 }).textContent).toBe(classLabel(row));
      expect(article.textContent).toContain(row.summary);
      const { guide } = row;
      if (guide.role)
        expect(screen.getByRole("region", { name: "Role" }).textContent).toContain(guide.role);
      if (guide.resource)
        expect(screen.getByRole("region", { name: "Resource" }).textContent).toContain(
          guide.resource,
        );
      const steps = GUIDE_STEPS.filter((step) => guide[step.key]);
      if (steps.length > 0) {
        const play = screen.getByRole("region", { name: "How to play" });
        expect([...play.querySelectorAll("dt")].map((dt) => dt.textContent)).toEqual(
          steps.map((step) => step.label),
        );
        expect([...play.querySelectorAll("dd")].map((dd) => dd.textContent)).toEqual(
          steps.map((step) => guide[step.key]),
        );
      }
      for (const list of GUIDE_LISTS) {
        if (guide[list.key].length === 0) continue;
        const section = screen.getByRole("region", { name: list.label });
        expect(
          within(section)
            .getAllByRole("listitem")
            .map((li) => li.textContent),
        ).toEqual(guide[list.key]);
      }
      // A class in development says so, and its abilities wait for its kit.
      if (!row.playable) {
        expect(article.textContent).toContain("In development");
        if (kitOf(row.id).length === 0)
          expect(screen.getByRole("region", { name: "Abilities" }).textContent).toContain(
            "Its abilities arrive with its kit.",
          );
      }
      unmount();
    }
  });

  it("lists every ability of the kit with its icon and its tooltip at the class's pool", () => {
    const row = classById(DEFAULT_CLASS) as ClassRow;
    const kit = kitOf(row.id);
    expect(kit.length).toBeGreaterThan(0);
    const { container } = render(<ClassGuide row={row} />);
    const items = container.querySelectorAll(".class-guide-ability");
    expect([...items].map((item) => item.getAttribute("data-spell"))).toEqual([...kit]);
    const context = contextFor(row.id);
    for (const [index, key] of kit.entries()) {
      const item = items[index] as HTMLElement;
      const spell = spellRow(key);
      // The icon (painted, or its text symbol), then the filled tooltip
      // with its facts block.
      expect(
        item.querySelector(".class-guide-icon .spell-icon, .class-guide-icon .spell-symbol"),
      ).not.toBeNull();
      // Once: the card leaves the icon to the row.
      expect(item.querySelector(".tooltip-icon")).toBeNull();
      expect(item.querySelector(".tooltip-heading")?.textContent).toContain(spell.name);
      expect(item.querySelector(".tooltip-description")?.textContent).toBe(
        spellDescription(spell, context),
      );
      expect(item.querySelectorAll(".tooltip-facts dt").length).toBeGreaterThan(0);
    }
    // Shared abilities are part of the kit too (Break Free).
    expect(kit).toContain(SPELLS.find((spell) => spell.class === null)?.id);
  });

  it("lists its passives with their icons, and heads it with its emblem once prepared", () => {
    for (const row of LISTED) {
      const { container, unmount } = render(<ClassGuide row={row} />);
      const header = container.querySelector(".class-guide-header") as HTMLElement;
      const emblem = classEmblem(row);
      // The emblem's prepared tile, or the name alone.
      expect(header.querySelector(".class-guide-emblem img")?.getAttribute("src") ?? null).toBe(
        emblem?.x1 ?? null,
      );
      expect(header.classList.contains("has-emblem")).toBe(emblem !== undefined);
      const passives = passivesOf(row);
      const section = screen.queryByRole("region", { name: "Passives" });
      expect(Boolean(section), row.id).toBe(passives.length > 0);
      const items = container.querySelectorAll(".class-guide-passive");
      expect([...items].map((item) => item.getAttribute("data-passive"))).toEqual(
        passives.map((passive) => passive.id),
      );
      for (const [index, passive] of passives.entries()) {
        const item = items[index] as HTMLElement;
        expect(item.textContent).toContain(passive.name);
        if (passive.icon)
          expect(item.querySelector(".spell-icon")?.getAttribute("src")).toBe(passive.icon.x1);
        else expect(item.querySelector(".spell-symbol")?.textContent).toBe(passive.symbol);
      }
      unmount();
    }
  });

  it("falls back to a symbol and the bare name while icons are not prepared", () => {
    const base = classById(DEFAULT_CLASS) as ClassRow;
    const row: ClassRow = {
      ...base,
      emblem: "not-prepared-emblem",
      passives: [{ id: "unpainted", name: "Unpainted", icon: "not-prepared-passive" }],
    };
    const { container } = render(<ClassGuide row={row} />);
    expect(container.querySelector(".class-guide-emblem")).toBeNull();
    expect(container.querySelector(".class-guide-header.has-emblem")).toBeNull();
    const passives = within(screen.getByRole("region", { name: "Passives" }));
    expect(passives.getByText("Unpainted")).toBeTruthy();
    expect(container.querySelector(".class-guide-passive .spell-symbol")?.textContent).toBe(
      PASSIVE_SYMBOL,
    );
    expect(container.querySelector(".class-guide-passive .spell-icon")).toBeNull();
  });

  it("says when its text describes the planned kit", () => {
    for (const row of LISTED) {
      const { container, unmount } = render(<ClassGuide row={row} />);
      const notice = container.querySelector(".class-guide-notice");
      expect(Boolean(notice), row.id).toBe(!row.playable || !row.guide.checked);
      unmount();
    }
  });
});

describe("the guide window", () => {
  it("never shows a test fixture, and lists only the classes the picker shows", () => {
    render(<WindowDock />);
    for (const fixture of FIXTURES) {
      act(() => openClassGuide(fixture.id));
      expect(screen.queryByRole("dialog", { name: "Class guide" })).toBeNull();
    }
    act(() => openClassGuide(DEFAULT_CLASS));
    const options = within(guideWindow())
      .getAllByRole("option")
      .map((option) => (option as HTMLOptionElement).value);
    expect(options).toEqual(LISTED.map((row) => row.id));
    for (const fixture of FIXTURES) expect(options).not.toContain(fixture.id);
  });

  it("moves between classes with its buttons and its list, and closes with its button", async () => {
    const user = userEvent.setup();
    render(<WindowDock />);
    act(() => openClassGuide(LISTED[0].id));
    expect(shownClass()).toBe(classLabel(LISTED[0]));
    // The window's border takes the class colour all round.
    expect(guideWindow().style.getPropertyValue("--class-colour")).toBe(
      `var(--pal-${LISTED[0].colour})`,
    );
    await user.click(screen.getByRole("button", { name: "Next class" }));
    expect(classGuide.get()).toBe(LISTED[1 % LISTED.length].id);
    await user.click(screen.getByRole("button", { name: "Previous class" }));
    await user.click(screen.getByRole("button", { name: "Previous class" }));
    expect(classGuide.get()).toBe(LISTED[LISTED.length - 1].id);
    expect(shownClass()).toBe(classLabel(LISTED[LISTED.length - 1]));
    await user.selectOptions(screen.getByRole("combobox", { name: "Class" }), LISTED[0].id);
    expect(classGuide.get()).toBe(LISTED[0].id);
    await user.click(screen.getByRole("button", { name: "Close Class guide" }));
    expect(classGuide.get()).toBeNull();
    expect(screen.queryByRole("dialog", { name: "Class guide" })).toBeNull();
  });

  it("closes with Escape", async () => {
    document.body.innerHTML = '<canvas id="arena" tabindex="0"></canvas>';
    const canvas = document.getElementById("arena") as HTMLCanvasElement;
    engine.set(snapshot());
    const router = installInput(canvas, () => {});
    canvas.focus();
    try {
      const user = userEvent.setup();
      render(<WindowDock />);
      act(() => openClassGuide(DEFAULT_CLASS));
      expect(guideWindow()).toBeTruthy();
      await user.keyboard("{Escape}");
      expect(classGuide.get()).toBeNull();
      expect(screen.queryByRole("dialog", { name: "Class guide" })).toBeNull();
    } finally {
      router.dispose();
    }
  });
});

describe("where the guide opens", () => {
  it("opens from the class picker on the chosen class", async () => {
    const user = userEvent.setup();
    render(
      <>
        <ClassPicker />
        <WindowDock />
      </>,
    );
    const chosen = classById(DEFAULT_CLASS) as ClassRow;
    await user.click(screen.getByRole("button", { name: `${classLabel(chosen)} guide` }));
    expect(classGuide.get()).toBe(DEFAULT_CLASS);
    expect(shownClass()).toBe(classLabel(chosen));
  });

  it("opens from the spellbook on the player's own class", async () => {
    const user = userEvent.setup();
    engine.set({ ...snapshot(), playerClass: DEFAULT_CLASS });
    render(
      <TooltipProvider>
        <Spellbook />
        <WindowDock />
      </TooltipProvider>,
    );
    await user.click(screen.getByRole("button", { name: "Class guide" }));
    expect(classGuide.get()).toBe(DEFAULT_CLASS);
    expect(within(guideWindow()).getByRole("region", { name: "Abilities" })).toBeTruthy();
  });

  /** A 1v1 with the enemy selected, its unit naming class `id`. */
  function enemyOf(id: string, patch: object = {}) {
    const s = teamSnapshot(1, 1);
    engine.set({
      ...s,
      roster: s.roster?.map((unit) =>
        unit.tag === "Opponent1" ? { ...unit, classId: id, ...patch } : unit,
      ),
    });
  }
  const targetFrame = () => screen.getByRole("button", { name: /^Target Target:/ });

  it("opens from an enemy's unit frame, so a player can read what beat them", async () => {
    const enemy = OTHER as ClassRow;
    enemyOf(enemy.id);
    render(
      <>
        <Frames />
        <UnitMenu />
        <WindowDock />
      </>,
    );
    fireEvent.contextMenu(targetFrame());
    fireEvent.click(screen.getByRole("menuitem", { name: "Class guide" }));
    expect(screen.queryByRole("menu")).toBeNull();
    expect(classGuide.get()).toBe(enemy.id);
    expect(shownClass()).toBe(classLabel(enemy));
  });

  it("opens from an arena frame or an enemy nameplate with Shift+right-click; a plain one focuses the frame and attacks from the plate", () => {
    const enemy = OTHER as ClassRow;
    enemyOf(enemy.id);
    render(
      <>
        <Frames />
        <Nameplates />
        <UnitMenu />
        <WindowDock />
      </>,
    );
    const arenaFrame = screen.getByRole("button", { name: /^Target Enemy Bot/ });
    fireEvent.contextMenu(arenaFrame);
    expect(screen.queryByRole("menu")).toBeNull();
    expect(focus.get()).toBe(engine.get()?.roster?.find((u) => u.actor === 1)?.id);
    fireEvent.contextMenu(arenaFrame, { shiftKey: true });
    fireEvent.click(screen.getByRole("menuitem", { name: "Class guide" }));
    expect(classGuide.get()).toBe(enemy.id);
    act(() => classGuide.set(null));
    // An enemy nameplate, the same way.
    act(() =>
      nameplateScene.set({
        ...(engine.get() as NonNullable<ReturnType<typeof engine.get>>),
        nameplates: [{ tag: "Opponent1", x: 0.4, y: 0.3 }],
      }),
    );
    act(() => focus.set(null));
    const plate = screen.getByRole("button", { name: /Enemy Bot health/ });
    fireEvent.contextMenu(plate);
    // A plain right-click on a plate interacts (ADR 0146): no menu, no
    // focus, the attack input.
    expect(screen.queryByRole("menu")).toBeNull();
    expect(focus.get()).toBeNull();
    expect(input.readInput()[2]).toBe(1);
    fireEvent.contextMenu(plate, { shiftKey: true });
    fireEvent.click(screen.getByRole("menuitem", { name: "Class guide" }));
    expect(classGuide.get()).toBe(enemy.id);
  });

  it("opens from the death recap on the killer's class, never a hidden killer's", () => {
    const enemy = OTHER as ClassRow;
    const recap = {
      id: 9,
      fallen: 0,
      name: "Player",
      tick: 300,
      seconds: 10,
      killingBlow: {
        actor: 1,
        by: "Enemy Bot",
        label: "Pulse",
        spell: "pulse" as const,
        amount: 900,
      },
      damageTaken: 900,
      absorbed: 0,
      healingTaken: 0,
      topSources: [],
      controls: [],
      timeline: [],
      aurasCleared: [],
    };
    enemyOf(enemy.id);
    shownRecap.set(recap);
    render(
      <>
        <DeathRecap />
        <WindowDock />
      </>,
    );
    const blow = screen.getByText(/Killing blow/).closest("p") as HTMLElement;
    fireEvent.click(within(blow).getByRole("button", { name: "Class guide" }));
    expect(classGuide.get()).toBe(enemy.id);
    expect(shownClass()).toBe(classLabel(enemy));
    act(() => enemyOf(enemy.id, { hidden: true }));
    expect(within(blow).queryByRole("button", { name: "Class guide" })).toBeNull();
    act(() => enemyOf(FIXTURES[0]?.id ?? "none"));
    expect(within(blow).queryByRole("button", { name: "Class guide" })).toBeNull();
  });

  it("offers no guide for a hidden enemy, a test fixture or a unit without a class", () => {
    render(
      <>
        <Frames />
        <UnitMenu />
      </>,
    );
    const offered = () => {
      fireEvent.contextMenu(targetFrame());
      const menu = screen.queryByRole("menu");
      const has = !!menu && !!within(menu).queryByRole("menuitem", { name: "Class guide" });
      act(() => closeUnitMenu());
      return has;
    };
    act(() => enemyOf(DEFAULT_CLASS));
    expect(offered()).toBe(true);
    act(() => enemyOf(DEFAULT_CLASS, { hidden: true }));
    expect(offered()).toBe(false);
    for (const fixture of FIXTURES) {
      act(() => enemyOf(fixture.id));
      expect(offered()).toBe(false);
    }
    act(() => engine.set(teamSnapshot(1, 1)));
    expect(offered()).toBe(false);
  });
});
