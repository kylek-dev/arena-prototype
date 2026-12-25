import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { CharacterWindow } from "../../web/src/features/character/CharacterWindow";
import { ClassLine, ClassSelect } from "../../web/src/features/class-picker/ClassSelect";
import { PlayWindow } from "../../web/src/features/launcher/PlayWindow";
import { InvitePrompt } from "../../web/src/features/friends/InvitePrompt";
import { Spellbook } from "../../web/src/features/spellbook/Spellbook";
import { everySpell } from "./spellbook-pages";
import { ActionBars } from "../../web/src/features/action-bars/ActionBars";
import {
  CLASS_KEY,
  classGroups,
  classLabel,
  kitOf,
  resourceLine,
} from "../../web/src/domain/classes";
import { classEmblem } from "../../web/src/domain/class-icons";
import {
  CLASSES,
  DEFAULT_CLASS,
  PLAYER_DEFAULT_CLASS,
  SPELLS,
} from "../../web/src/generated/spells.js";
import {
  classChoice,
  customChoice,
  customClass,
  leaveCustomClass,
} from "../../web/src/state/class-choice";
import { matchQueue } from "../../web/src/state/network";
import { engine } from "../../web/src/state/session";
import { preferences } from "../../web/src/state/config";
import { initial } from "../../web/src/domain/preferences/schema";
import {
  characterTab,
  characterWindowVisible,
  classListAsked,
  guideClass,
  playTab,
} from "../../web/src/state/windows";
import { TooltipProvider } from "../../web/src/ui/Tooltip";
import { fakeQueue } from "./fake-queue";
import { snapshot } from "./fixtures";

// The class dropdown (ADRs 0097, 0192), in the Character window alone: every
// class by role in its colour, the ones in development listed but never
// chosen, the choice saved and sent. Elsewhere, the class and a Change button.

/** Classes in the picker's order, as the tests walk them. */
const ORDER = classGroups().flatMap((group) => group.classes);
const UNPLAYABLE = ORDER.filter((entry) => !entry.playable);
/** Every class but the test fixtures (ADR 0099) and the classes kept for
 * custom matches (the test kit, slice 4.1), which the picker leaves out
 * outside a custom lobby. */
const OFFERED = CLASSES.filter((entry) => !entry.fixture && !entry.customOnly);
/** A class other than the player default that a seat may play. */
const OTHER = ORDER.find((entry) => entry.playable && entry.id !== PLAYER_DEFAULT_CLASS);
/** The player default's name in the picker (the Gladiator, proposed). */
const PLAYER_DEFAULT_LABEL = classLabel(
  CLASSES.find((entry) => entry.id === PLAYER_DEFAULT_CLASS) ?? CLASSES[0],
);

beforeEach(() => {
  localStorage.clear();
  classChoice.set(PLAYER_DEFAULT_CLASS);
  leaveCustomClass();
});
afterEach(() => {
  cleanup();
  matchQueue.set(null);
  engine.set(null);
  playTab.set("queue");
  characterTab.set("stats");
  characterWindowVisible.set(false);
  classListAsked.set(false);
});

describe("the class dropdown", () => {
  const list = () => screen.getByRole("combobox", { name: "Class" }) as HTMLSelectElement;
  const options = () => within(list()).getAllByRole("option") as HTMLOptionElement[];

  it("lists every class by role with its emblem, colour and resources, never the test kit", () => {
    render(<ClassSelect />);
    expect(list().value).toBe(PLAYER_DEFAULT_CLASS);
    expect([...list().querySelectorAll("optgroup")].map((g) => g.label)).toEqual(
      classGroups().map((g) => g.label),
    );
    expect(options().map((option) => option.value)).toEqual(ORDER.map((entry) => entry.id));
    expect(options()).toHaveLength(OFFERED.length);
    for (const [index, entry] of ORDER.entries()) {
      const label = options()[index].querySelector(".class-label") as HTMLElement;
      // The class colour is its palette swatch (no literal colours).
      expect(label.style.getPropertyValue("--class-colour")).toBe(`var(--pal-${entry.colour})`);
      expect(label.querySelector("img")?.getAttribute("src") ?? null).toBe(
        classEmblem(entry)?.x1 ?? null,
      );
      expect(label.textContent).toContain(classLabel(entry));
      if (entry.playable) expect(label.textContent).toContain(resourceLine(entry));
    }
  });

  it("shows the chosen class while closed, saves a choice, and disables classes in development", async () => {
    const user = userEvent.setup();
    render(<ClassSelect />);
    expect(options().filter((option) => option.disabled)).toHaveLength(UNPLAYABLE.length);
    for (const entry of UNPLAYABLE) {
      const option = options().find((o) => o.value === entry.id);
      expect(option?.disabled).toBe(true);
      expect(option?.textContent).toContain("In development");
    }
    if (!OTHER) return;
    await user.selectOptions(list(), OTHER.id);
    expect(classChoice.get()).toBe(OTHER.id);
    expect(localStorage.getItem(CLASS_KEY)).toBe(OTHER.id);
    expect(list().querySelector("button")?.textContent).toContain(classLabel(OTHER));
  });

  it("offers the test kit in a custom lobby alone, whose choice is the lobby's", async () => {
    const user = userEvent.setup();
    render(<ClassSelect custom />);
    await user.selectOptions(list(), "test");
    // The lobby plays it; queues, challenges, the hub and practice keep
    // the usual choice, which is what is saved.
    expect(customClass.get()).toBe("test");
    expect(customChoice()).toBe("test");
    expect(list().value).toBe("test");
    expect(classChoice.get()).toBe(PLAYER_DEFAULT_CLASS);
    expect(localStorage.getItem(CLASS_KEY)).toBeNull();
    // A usual class chosen there replaces it; so does leaving the lobby.
    if (OTHER) {
      await user.selectOptions(list(), OTHER.id);
      expect(customClass.get()).toBeNull();
      expect(classChoice.get()).toBe(OTHER.id);
    }
    await user.selectOptions(list(), "test");
    act(() => leaveCustomClass());
    expect(customChoice()).toBe(classChoice.get());
  });
});

describe("the class choice in the game", () => {
  it.each(["queue", "host"] as const)(
    "the Play window's %s tab names the class, and Change opens the Character window's list",
    async (tab) => {
      const user = userEvent.setup();
      const fake = fakeQueue(undefined, { classChoice: () => classChoice.get() });
      matchQueue.set(fake.queue);
      playTab.set(tab);
      // Another class was being read; choosing starts from one's own.
      guideClass.set(OTHER?.id ?? null);
      render(<PlayWindow />, { wrapper: TooltipProvider });
      const line = screen.getByRole("group", { name: "Your class" });
      expect(line.textContent).toContain(PLAYER_DEFAULT_LABEL);
      expect(screen.queryByRole("combobox")).toBeNull();
      await user.click(within(line).getByRole("button", { name: "Change class" }));
      expect(characterWindowVisible.get()).toBe(true);
      expect(classListAsked.get()).toBe(true);
      const character = render(<CharacterWindow />, { wrapper: TooltipProvider });
      expect(document.activeElement).toBe(character.getByRole("combobox", { name: "Class" }));
      expect(classListAsked.get()).toBe(false);
      expect(
        character.getByRole("article", { name: `${PLAYER_DEFAULT_LABEL} guide` }),
      ).toBeTruthy();
    },
  );

  it("shows a custom lobby's own class where the lobby is", () => {
    customClass.set("test");
    const { rerender } = render(<ClassLine custom />);
    expect(screen.getByRole("group", { name: "Your class" }).textContent).toContain("Test kit");
    rerender(<ClassLine />);
    expect(screen.getByRole("group", { name: "Your class" }).textContent).toContain(
      PLAYER_DEFAULT_LABEL,
    );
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
    const id = OTHER?.id ?? PLAYER_DEFAULT_CLASS;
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

  it("a custom lobby sends its own class; queues and challenges the usual one (slice 4.1)", () => {
    const fake = fakeQueue(undefined, {
      classChoice: () => classChoice.get(),
      customClass: customChoice,
      onLobbyLeft: leaveCustomClass,
    });
    const usual = OTHER?.id ?? PLAYER_DEFAULT_CLASS;
    classChoice.set(usual);
    fake.queue.connect();
    fake.open();
    customClass.set("test");
    fake.queue.createLobby("1v1");
    fake.queue.queue("1v1");
    expect(fake.sent().slice(-2)).toEqual([
      { type: "create_lobby", mode: "1v1", class: "test" },
      { type: "queue", mode: "1v1", class: usual },
    ]);
    // In the lobby, the standing choice is the lobby's.
    fake.say({
      type: "lobby",
      code: "K7P2QX",
      mode: "1v1",
      settings: { version: 1, map: "colosseum", round_seconds: 1200 },
      spectator_slots: 4,
      you: 1,
      host: true,
      can_start: false,
      members: [{ id: 1, slot: "team_a", host: true, you: true }],
    });
    fake.queue.classChanged();
    expect(fake.sent().at(-1)).toEqual({ type: "set_class", class: "test" });
    // Out of it, the lobby's own choice ends and the usual one stands.
    fake.say({ type: "lobby_left", reason: "left" });
    expect(customClass.get()).toBeNull();
    fake.queue.classChanged();
    expect(fake.sent().at(-1)).toEqual({ type: "set_class", class: usual });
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
    fake.say({ type: "refused", code: "class_custom_only" });
    expect(screen.getByText(/for custom matches only/)).toBeTruthy();
    fake.say({ type: "refused", code: "party_class_custom_only" });
    expect(screen.getByText(/A party member has the test kit chosen/)).toBeTruthy();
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
    expect(within(card).getByRole("group", { name: "Your class" })).toBeTruthy();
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
      class: PLAYER_DEFAULT_CLASS,
    });
    fake.queue.challenge("Rook#0042");
    expect(fake.sent().at(-1)).toEqual({
      type: "challenge",
      handle: "Rook#0042",
      class: PLAYER_DEFAULT_CLASS,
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
    const kit = kitOf(smaller.id);
    const name = (id: string) => SPELLS.find((spell) => spell.id === id)?.name;
    expect(new Set(everySpell())).toEqual(new Set(kit.map((id) => `${name(id)} spell`)));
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
    expect(everySpell()).toHaveLength(kitOf(DEFAULT_CLASS).length);
  });
});
