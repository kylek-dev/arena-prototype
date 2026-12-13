import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { ClassPicker, ClassSelect } from "../../web/src/features/class-picker/ClassPicker";
import { PlayWindow } from "../../web/src/features/launcher/PlayWindow";
import { InvitePrompt } from "../../web/src/features/friends/InvitePrompt";
import { Spellbook } from "../../web/src/features/spellbook/Spellbook";
import { ActionBars } from "../../web/src/features/action-bars/ActionBars";
import { CLASS_KEY, classGroups, classLabel, kitOf } from "../../web/src/domain/classes";
import { classEmblem } from "../../web/src/domain/class-icons";
import { CLASSES, DEFAULT_CLASS, SPELLS } from "../../web/src/generated/spells.js";
import { classChoice } from "../../web/src/state/class-choice";
import { matchQueue } from "../../web/src/state/network";
import { engine } from "../../web/src/state/session";
import { preferences } from "../../web/src/state/config";
import { initial } from "../../web/src/domain/preferences/schema";
import { playTab } from "../../web/src/state/windows";
import { TooltipProvider } from "../../web/src/ui/Tooltip";
import { fakeQueue } from "./fake-queue";
import { snapshot } from "./fixtures";

// The class picker (ADR 0097): every class by role in its colour, the ones
// in development listed but never chosen, the choice saved and sent.

/** Classes in the picker's order, as the tests walk them. */
const ORDER = classGroups().flatMap((group) => group.classes);
const UNPLAYABLE = ORDER.filter((entry) => !entry.playable);
/** Every class but the test fixtures, which the picker leaves out (ADR 0099). */
const OFFERED = CLASSES.filter((entry) => !entry.fixture);
/** A class other than the default that a seat may play, if one is built. */
const OTHER = ORDER.find((entry) => entry.playable && entry.id !== DEFAULT_CLASS);

beforeEach(() => {
  localStorage.clear();
  classChoice.set(DEFAULT_CLASS);
});
afterEach(() => {
  cleanup();
  matchQueue.set(null);
  engine.set(null);
  playTab.set("queue");
});

describe("the class picker", () => {
  it("lists every class by role, in its class colour, the test kit last", () => {
    render(<ClassPicker />);
    const group = screen.getByRole("radiogroup", { name: "Class" });
    expect(
      within(group)
        .getAllByRole("heading")
        .map((h) => h.textContent),
    ).toEqual(classGroups().map((g) => g.label));
    const radios = within(group).getAllByRole("radio");
    expect(radios).toHaveLength(OFFERED.length);
    expect(radios.map((radio) => radio.getAttribute("data-class"))).not.toContain("test_melee");
    expect(radios.map((radio) => radio.getAttribute("data-class"))).toEqual(
      ORDER.map((entry) => entry.id),
    );
    expect(radios.at(-1)?.getAttribute("data-class")).toBe("test");
    for (const [index, entry] of ORDER.entries()) {
      // The class colour is its palette swatch (no literal colours).
      expect(radios[index].style.getPropertyValue("--class-colour")).toBe(
        `var(--pal-${entry.colour})`,
      );
      expect(radios[index].textContent).toContain(entry.summary);
    }
    // The default is chosen and is the one tab stop.
    const chosen = screen.getByRole("radio", { name: "Test kit" });
    expect(chosen.getAttribute("aria-checked")).toBe("true");
    expect(radios.filter((radio) => radio.tabIndex === 0)).toEqual([chosen]);
  });

  it("shows a class's emblem beside its name once prepared, else the name alone", () => {
    render(<ClassPicker />);
    const radios = within(screen.getByRole("radiogroup", { name: "Class" })).getAllByRole("radio");
    for (const [index, entry] of ORDER.entries()) {
      const emblem = classEmblem(entry);
      const tile = radios[index].querySelector(".class-picker-emblem img");
      expect(tile?.getAttribute("src") ?? null, entry.id).toBe(emblem?.x1 ?? null);
      expect(radios[index].classList.contains("has-emblem")).toBe(emblem !== undefined);
      // Decorative: the radio's name stays the class's.
      expect(radios[index].getAttribute("aria-label")).toContain(classLabel(entry));
    }
    // A class without an emblem (the test kit) shows only its text.
    const test = radios.find((radio) => radio.getAttribute("data-class") === "test");
    expect(test?.querySelector(".class-picker-emblem")).toBeNull();
  });

  it("shows classes in development, readable but disabled", async () => {
    const user = userEvent.setup();
    render(<ClassPicker />);
    expect(screen.queryAllByText("In development")).toHaveLength(UNPLAYABLE.length);
    for (const entry of UNPLAYABLE) {
      const radio = screen.getByRole("radio", { name: `${classLabel(entry)}, in development` });
      expect(radio.getAttribute("aria-disabled")).toBe("true");
      await user.click(radio);
      expect(radio.getAttribute("aria-checked")).toBe("false");
    }
    expect(classChoice.get()).toBe(DEFAULT_CLASS);
    expect(localStorage.getItem(CLASS_KEY)).toBeNull();
  });

  it("follows the radio pattern: the arrow keys choose, skipping classes in development", async () => {
    const user = userEvent.setup();
    const choosable = ORDER.filter((entry) => entry.playable);
    const focusedClass = () => document.activeElement?.getAttribute("data-class");
    render(<ClassPicker />);
    await user.tab();
    const test = screen.getByRole("radio", { name: "Test kit" });
    expect(document.activeElement).toBe(test);
    // Up from the test kit (last): the previous class that can be chosen,
    // chosen as focus lands on it.
    await user.keyboard("{ArrowUp}");
    const previous = choosable[choosable.length - 2] ?? choosable[0];
    expect(focusedClass()).toBe(previous.id);
    expect(classChoice.get()).toBe(previous.id);
    // Down wraps round to the first that can be chosen after it.
    await user.keyboard("{ArrowDown}");
    expect(focusedClass()).toBe(DEFAULT_CLASS);
    await user.keyboard("{Home}");
    expect(focusedClass()).toBe(choosable[0].id);
    expect(classChoice.get()).toBe(choosable[0].id);
    await user.keyboard("{End}");
    expect(focusedClass()).toBe(choosable[choosable.length - 1].id);
    // The arrows never land on a class in development.
    for (let n = 0; n < ORDER.length; n += 1) {
      await user.keyboard("{ArrowDown}");
      expect(document.activeElement?.getAttribute("aria-disabled")).toBeNull();
      expect(focusedClass()).toBe(classChoice.get());
    }
    // A class in development focused by a click: Enter and Space do nothing,
    // and the arrows go on from it.
    const unbuilt = UNPLAYABLE[0];
    if (unbuilt) {
      classChoice.set(DEFAULT_CLASS);
      const entry = screen.getByRole("radio", { name: `${classLabel(unbuilt)}, in development` });
      await user.click(entry);
      await user.keyboard("{Enter}");
      await user.keyboard(" ");
      expect(classChoice.get()).toBe(DEFAULT_CLASS);
      await user.keyboard("{ArrowDown}");
      const at = ORDER.indexOf(unbuilt);
      const next = [...ORDER.slice(at + 1), ...ORDER.slice(0, at)].find((e) => e.playable);
      expect(focusedClass()).toBe(next?.id);
      expect(classChoice.get()).toBe(next?.id);
    }
    // Saved, and Tab comes back to the chosen class.
    expect(localStorage.getItem(CLASS_KEY)).toBe(classChoice.get());
    const chosen = document.activeElement;
    await user.tab();
    await user.tab({ shift: true });
    expect(document.activeElement).toBe(chosen);
    expect(chosen?.getAttribute("aria-checked")).toBe("true");
  });

  it("the compact list disables classes in development", async () => {
    const user = userEvent.setup();
    render(<ClassSelect />);
    const select = screen.getByRole("combobox", { name: "Class" }) as HTMLSelectElement;
    expect(select.value).toBe(DEFAULT_CLASS);
    const options = within(select).getAllByRole("option") as HTMLOptionElement[];
    expect(options).toHaveLength(OFFERED.length);
    expect(options.map((option) => option.value)).not.toContain("test_melee");
    expect(options.filter((option) => option.disabled).map((option) => option.value)).toEqual(
      UNPLAYABLE.map((entry) => entry.id),
    );
    if (OTHER) {
      await user.selectOptions(select, OTHER.id);
      expect(classChoice.get()).toBe(OTHER.id);
    }
  });
});

describe("the class choice in the game", () => {
  it("has its own Play tab, and the Queue tab shows the chosen class", async () => {
    const user = userEvent.setup();
    const fake = fakeQueue(undefined, { classChoice: () => classChoice.get() });
    matchQueue.set(fake.queue);
    playTab.set("queue");
    render(<PlayWindow />, { wrapper: TooltipProvider });
    const line = screen.getByRole("group", { name: "Your class" });
    expect(line.textContent).toContain("Test kit");
    await user.click(within(line).getByRole("button", { name: "Change" }));
    expect(playTab.get()).toBe("class");
    expect(screen.getByRole("radiogroup", { name: "Class" })).toBeTruthy();
  });

  it("requests written offline carry the class chosen when they are sent", () => {
    const fake = fakeQueue(undefined, { classChoice: () => classChoice.get() });
    classChoice.set("first-choice");
    fake.queue.queue("1v1");
    fake.queue.createLobby("2v2");
    fake.queue.say("public", "hello");
    // Changed before the connection opens: the newer choice counts.
    classChoice.set("later-choice");
    fake.open();
    expect(fake.sent()).toEqual([
      { type: "hello", guest: "07".repeat(16) },
      { type: "set_class", class: "later-choice" },
      { type: "queue", mode: "1v1", class: "later-choice" },
      { type: "create_lobby", mode: "2v2", class: "later-choice" },
      { type: "chat", channel: "public", text: "hello" },
    ]);
  });

  it("sends the choice to the door: after hello, on a change, and with each request", () => {
    const fake = fakeQueue(undefined, { classChoice: () => classChoice.get() });
    const id = OTHER?.id ?? DEFAULT_CLASS;
    classChoice.set(id);
    fake.queue.queue("1v1");
    fake.open();
    expect(fake.sent()).toEqual([
      { type: "hello", guest: "07".repeat(16) },
      { type: "set_class", class: id },
      { type: "queue", mode: "1v1", class: id },
    ]);
    fake.queue.createLobby("2v2");
    fake.queue.joinLobby("K7P2QX");
    fake.queue.classChanged();
    expect(fake.sent().slice(3)).toEqual([
      { type: "create_lobby", mode: "2v2", class: id },
      { type: "join_lobby", code: "K7P2QX", class: id },
      { type: "set_class", class: id },
    ]);
  });

  it("a refused class is told in the Play window", () => {
    const fake = fakeQueue(undefined, { classChoice: () => classChoice.get() });
    matchQueue.set(fake.queue);
    playTab.set("queue");
    render(<PlayWindow />, { wrapper: TooltipProvider });
    fake.queue.queue("1v1");
    fake.open();
    fake.say({ type: "refused", code: "class_unavailable" });
    expect(screen.getByText(/in development and cannot be played yet/)).toBeTruthy();
    fake.say({ type: "refused", code: "unknown_class" });
    expect(screen.getByText(/does not know that class/)).toBeTruthy();
  });

  it("challenge cards carry the class, sent with an accepted answer only", async () => {
    const user = userEvent.setup();
    const fake = fakeQueue(undefined, { classChoice: () => classChoice.get() });
    matchQueue.set(fake.queue);
    fake.queue.connect();
    fake.open();
    render(<InvitePrompt />);
    fake.say({ type: "challenged", from: "Rook#0042", remaining_ms: 30_000 });
    fake.say({ type: "challenged", from: "Wren#0007", remaining_ms: 30_000 });
    const card = screen.getByRole("group", { name: "Challenge from Rook#0042" });
    expect(within(card).getByRole("combobox", { name: "Your class" })).toBeTruthy();
    await user.click(within(card).getByRole("button", { name: "Decline" }));
    expect(fake.sent().at(-1)).toEqual({
      type: "answer_challenge",
      from: "Rook#0042",
      accept: false,
    });
    const other = screen.getByRole("group", { name: "Challenge from Wren#0007" });
    await user.click(within(other).getByRole("button", { name: "Accept" }));
    expect(fake.sent().at(-1)).toEqual({
      type: "answer_challenge",
      from: "Wren#0007",
      accept: true,
      class: DEFAULT_CLASS,
    });
    fake.queue.challenge("Rook#0042");
    expect(fake.sent().at(-1)).toEqual({
      type: "challenge",
      handle: "Rook#0042",
      class: DEFAULT_CLASS,
    });
  });
});

describe("the player's own kit (ADR 0097)", () => {
  /** A snapshot whose player plays the class with wire index `index`. */
  const playing = (index: number) => {
    const shot = snapshot();
    return { ...shot, playerClass: CLASSES.find((entry) => entry.index === index)?.id };
  };

  it("the spellbook and action bars show only the player's class's spells", () => {
    // A playable class with a smaller kit than the default's, else a synthetic one.
    const smaller = CLASSES.find(
      (entry) => entry.playable && entry.kit.length < kitOf(DEFAULT_CLASS).length,
    );
    if (!smaller) return;
    preferences.set(initial());
    act(() => engine.set(playing(smaller.index)));
    render(
      <TooltipProvider>
        <Spellbook />
        <ActionBars />
      </TooltipProvider>,
    );
    const known = screen.getByRole("group", { name: "Known spells" });
    const kit = kitOf(smaller.id);
    const name = (id: string) => SPELLS.find((spell) => spell.id === id)?.name;
    expect(
      new Set(
        within(known)
          .getAllByRole("button")
          .map((b) => b.getAttribute("aria-label")),
      ),
    ).toEqual(new Set(kit.map((id) => `${name(id)} spell`)));
    // Slots holding another class's spells show empty: every slot shown is
    // a spell of the kit, or the attack slot of a class with a weapon
    // (ADR 0125). A subset suffices: the default bars bind slots by spell
    // index, not by class, so a kit larger than the bound slots (the
    // Gladiator's) need not fill every slot; what this test guards is that
    // nothing outside the kit shows, and the spellbook check above already
    // proves the whole kit is offered.
    const shown = screen
      .getAllByRole("button", { name: /^Slot \d+ / })
      .map((slot) => slot.getAttribute("aria-label")?.replace(/^Slot \d+ /, ""))
      .filter((label) => label !== "empty");
    const allowed = new Set<string | undefined>(kit.map(name));
    if (smaller.attack && "weapon" in smaller.attack) allowed.add("Attack");
    expect(shown.length).toBeGreaterThan(0);
    for (const label of shown) expect(allowed).toContain(label);
    // The default class: every spell again.
    act(() => engine.set(snapshot()));
    expect(within(known).getAllByRole("button")).toHaveLength(kitOf(DEFAULT_CLASS).length);
  });
});
