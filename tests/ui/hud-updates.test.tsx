// The HUD draws only what changed (ADR 0204). Whatever arrives, in whatever
// order, the page that was already open must show what a page opened now
// would: no part may keep an old state.
import * as Tooltip from "@radix-ui/react-tooltip";
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import type { Snapshot } from "../../web/src/bridge/snapshot";
import { iconImage } from "../../web/src/domain/abilities/catalog";
import { kitOf } from "../../web/src/domain/classes";
import { initial } from "../../web/src/domain/preferences/schema";
import type { Aura } from "../../web/src/domain/units/auras";
import { ActionBars } from "../../web/src/features/action-bars/ActionBars";
import { slotView } from "../../web/src/features/action-bars/slot-view";
import { PlayerAuras } from "../../web/src/features/auras/PlayerAuras";
import { sameIcon } from "../../web/src/features/auras/AuraIcons";
import { Nameplates } from "../../web/src/features/nameplates/Nameplates";
import { Frames } from "../../web/src/features/unit-frames/Frames";
import { preferences, updateConfig } from "../../web/src/state/config";
import { engine, focus, interaction, nameplateScene } from "../../web/src/state/session";
import { DEFAULT_CLASS } from "../../web/src/generated/spells.js";
import { teamSnapshot } from "./fixtures";

const KIT = kitOf(DEFAULT_CLASS);
const aura = (patch: Partial<Aura> = {}): Aura => ({
  spell: "blight",
  kind: "damageOverTime",
  control: null,
  debuff: true,
  remainingTicks: 300,
  durationTicks: 600,
  caster: "Opponent1",
  dispel: "Poison",
  ...patch,
});
const stun = aura({ spell: "clout", kind: "control", control: "stun", remainingTicks: 50 });

const ready = {
  cooldown: 0,
  maxCooldown: 8,
  lockout: 0,
  status: "Ready",
  cost: 0,
  range: 30,
  castTime: 0,
  power: 1,
};
type Patch = Omit<Partial<Snapshot>, "player"> & {
  player?: Partial<Snapshot["player"]>;
  unit?: Record<number, object>;
  spell?: object;
};
function state({ player, unit, spell, ...patch }: Patch = {}): Snapshot {
  const base = teamSnapshot(3, patch.selectedActor === undefined ? 1 : patch.selectedActor);
  return {
    ...base,
    networked: true,
    nameplates: [
      { tag: "Opponent1", x: 0.7, y: 0.3 },
      { tag: "Team1", x: 0.2, y: 0.6 },
    ],
    spells: Object.fromEntries(KIT.map((id, i) => [id, i < 2 ? { ...ready, ...spell } : ready])),
    ...patch,
    player: { ...base.player, ...player },
    roster: base.roster?.map((entry) => ({ ...entry, ...unit?.[entry.actor] })),
  } as Snapshot;
}

/** One thing after another, as a match brings them. */
const STORY: [string, Snapshot | null][] = [
  ["nothing yet", null],
  [
    "joined late, auras and casts already running",
    state({ unit: { 1: { auras: [aura(), stun] } } }),
  ],
  [
    "time runs a little: nothing to redraw",
    state({
      tick: 32,
      unit: { 1: { auras: [aura({ remainingTicks: 298 }), { ...stun, remainingTicks: 48 }] } },
    }),
  ],
  [
    "the debuff refreshed",
    state({ tick: 40, unit: { 1: { auras: [aura({ remainingTicks: 600 })] } } }),
  ],
  [
    "another player's debuff in its place",
    state({ tick: 41, unit: { 1: { auras: [aura({ remainingTicks: 600, caster: "Team1" })] } } }),
  ],
  [
    "its dispel type and shield change",
    state({
      tick: 42,
      unit: {
        1: {
          auras: [
            aura({ remainingTicks: 600, dispel: "Curse" }),
            aura({ kind: "shield", debuff: false, amount: 40, dispel: "Magic" }),
          ],
        },
      },
    }),
  ],
  [
    "the player's own debuff in its last seconds",
    state({
      tick: 42,
      unit: { 1: { auras: [aura({ remainingTicks: 89, caster: "Player", level: 1, count: 2 })] } },
    }),
  ],
  [
    "a stage on",
    state({
      tick: 42,
      unit: { 1: { auras: [aura({ remainingTicks: 89, caster: "Player", level: 2, count: 0 })] } },
    }),
  ],
  ["a cooldown starts", state({ tick: 43, spell: { cooldown: 8, status: "On cooldown" } })],
  ["it runs", state({ tick: 60, spell: { cooldown: 7.4, status: "On cooldown" } })],
  [
    "the school is locked",
    state({
      tick: 61,
      spell: { lockout: 3, status: "Locked out" },
      player: { lockoutRemaining: 90, lockoutSchool: "Alchemy" },
    }),
  ],
  ["the lock runs", state({ tick: 70, spell: { lockout: 2.7, status: "Locked out" } })],
  [
    "free, with charges",
    state({ tick: 90, spell: { charges: 1, maxCharges: 2, recharge: 4, maxRecharge: 8 } }),
  ],
  [
    "a charge back, a proc",
    state({ tick: 91, spell: { charges: 2, maxCharges: 2, proc: true, modified: true } }),
  ],
  ["held by the cast buffer", state({ tick: 92, player: { buffered: KIT[1] } })],
  ["out of range", state({ tick: 93, distance: 90 })],
  ["another target", state({ tick: 94, selectedActor: 3 })],
  ["no target", state({ tick: 95, selectedActor: null })],
  [
    "the player and a mate fall",
    state({ tick: 96, player: { health: 0 }, unit: { 0: { health: 0 }, 2: { health: 0 } } }),
  ],
  [
    "an enemy leaves, another is unseen",
    state({ tick: 97, unit: { 1: { disconnected: true }, 5: { hidden: true } } }),
  ],
  ["the round is won", state({ tick: 98, won: true, roundResult: "won" })],
  ["the next round, its clock back at the start", state({ tick: 1 })],
  ["another class", state({ tick: 2, playerClass: "nightblade" })],
  ["the connection lost", null],
  ["and back, in a smaller match", { ...teamSnapshot(1), tick: 900 }],
];

const Hud = () => (
  <Tooltip.Provider>
    <ActionBars />
    <Frames />
    <PlayerAuras />
    <Nameplates />
  </Tooltip.Provider>
);
/** What is shown, without what remembers the moment before by design (a
 * hit's trail, a heal's wave, a running sweep) and React's own ids. */
function shown(root: HTMLElement) {
  const copy = root.cloneNode(true) as HTMLElement;
  for (const node of copy.querySelectorAll(".health-trail, .health-heal-wave")) node.remove();
  for (const node of copy.querySelectorAll(".cooldown")) node.replaceChildren();
  for (const node of copy.querySelectorAll("*")) {
    node.classList.remove("healing");
    for (const name of ["id", "aria-describedby", "aria-controls"]) node.removeAttribute(name);
    if (node.classList.contains("cooldown")) node.removeAttribute("style");
    // In one order: an attribute that came later stands last.
    const all = [...node.attributes].map((a) => [a.name, a.value]).sort();
    for (const [name] of all) node.removeAttribute(name);
    for (const [name, value] of all) node.setAttribute(name, value);
  }
  return copy.innerHTML.replaceAll("><", ">\n<");
}

beforeEach(() => {
  preferences.set(initial());
  updateConfig((c) => ({ ...c, nameplates: { ...c.nameplates } }));
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
  focus.set("practice-actor-3");
  engine.set(null);
  nameplateScene.set(null);
});
afterEach(cleanup);

it("shows after every change what a page opened at that moment shows", () => {
  const open = render(<Hud />);
  for (const [what, next] of STORY) {
    act(() => {
      nameplateScene.set(next);
      engine.set(next);
    });
    const fresh = render(<Hud />);
    expect(shown(open.container), what).toBe(shown(fresh.container));
    fresh.unmount();
  }
});

it("leaves a slot and an aura alone while nothing they show changes", () => {
  const { container } = render(<Hud />);
  const at = (tick: number, left: number) =>
    state({ tick, unit: { 1: { auras: [aura({ remainingTicks: left })] } } });
  act(() => engine.set(at(10, 290)));
  const changed: string[] = [];
  const watch = new MutationObserver((all) => {
    for (const { target } of all)
      changed.push((target as Element).className ?? target.parentElement?.className);
  });
  watch.observe(container, { subtree: true, childList: true, attributes: true });
  act(() => engine.set(at(11, 289)));
  act(() => engine.set(at(12, 288)));
  for (const { target } of watch.takeRecords()) changed.push((target as Element).className);
  watch.disconnect();
  expect(changed.filter((name) => /aura|action-slot/.test(name))).toEqual([]);
});

it("tells apart auras that show something different", () => {
  const icon = (patch: Partial<Aura>, props = {}) => ({
    aura: aura(patch),
    tickRate: 30,
    ...props,
  });
  expect(sameIcon(icon({ remainingTicks: 290 }), icon({ remainingTicks: 289 }))).toBe(true);
  const cancel = () => {};
  for (const other of [
    icon({ remainingTicks: 200 }),
    icon({ remainingTicks: 600 }),
    icon({ spell: "clout" }),
    icon({ caster: "Player" }),
    icon({ debuff: false }),
    icon({}, { tickRate: 15 }),
    icon({}, { showTime: false }),
    icon({ level: 1 }),
    icon({ count: 3 }),
    icon({}, { also: [aura({ kind: "modifier", level: 2 })] }),
    icon({}, { onCancel: cancel }),
    icon({}, { also: [aura({ kind: "movement" })] }),
    icon({}, { dispel: { label: "Poison", edge: "poison", type: "Poison" } }),
  ])
    expect(sameIcon(icon({}), other)).toBe(false);
});

it("redraws a lit icon only when it lights and when its tenth changes", () => {
  const icon = (remainingTicks: number, renewable = true) => ({
    aura: aura({ spell: "test_wither", remainingTicks, durationTicks: 360, caster: "Player" }),
    tickRate: 30,
    renewable,
  });
  expect(sameIcon(icon(90), icon(89)), "the window opens").toBe(false);
  expect(sameIcon(icon(86), icon(85)), "the same tenth").toBe(true);
  expect(sameIcon(icon(60), icon(60, false)), "another's effect never lights").toBe(false);
  expect(sameIcon(icon(200), icon(200, false)), "no difference before").toBe(true);
});

it("leaves the icons on a nameplate alone while the plate moves", () => {
  const { container } = render(<Nameplates />);
  const at = (tick: number, left: number, x: number) => ({
    ...state({
      tick,
      unit: { 1: { auras: [aura({ remainingTicks: left, caster: "Player" })] } },
    }),
    nameplates: [{ tag: "Opponent1" as const, x, y: 0.5 }],
  });
  act(() => nameplateScene.set(at(10, 290, 0.4)));
  const row = container.querySelector(".nameplate-auras") as Element;
  expect(row.querySelectorAll(".aura-icon")).toHaveLength(1);
  const watch = new MutationObserver(() => {});
  watch.observe(row, { subtree: true, childList: true, attributes: true, characterData: true });
  act(() => nameplateScene.set(at(11, 289, 0.41)));
  act(() => nameplateScene.set(at(12, 288, 0.42)));
  expect(watch.takeRecords()).toEqual([]);
  watch.disconnect();
});

it("reads a slot with no engine, and finds an icon once for all", () => {
  expect(slotView(null, KIT[0], null)).toMatchObject({
    ready: false,
    cooling: false,
    lockout: null,
  });
  const files = { "a/rift-bolt-128.webp": "1", "a/rift-bolt-256.webp": "2" };
  expect(iconImage("rift-bolt", files)).toBe(iconImage("rift-bolt", files));
  // Other files are another search; a missing icon stays missing.
  expect(iconImage("rift-bolt", {})).toBeUndefined();
  expect(iconImage("other", files)).toBeUndefined();
});
