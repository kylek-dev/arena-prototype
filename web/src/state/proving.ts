// The admin panel's side of the engine (ADR 0194): what it asks, read by the
// engine once a frame, and what the engine reports while the panel is open.
// Everything asked acts on this browser's own Proving Ground or draws over
// what this client already knows; nothing here is sent to a server.
import { LOADING_ACCOUNT } from "../runtime/account";
import { accountService } from "./account";
import { mapEditorAllowed, mapEditorVisible } from "./map-editor";
import { createStore } from "./store";
import { adminWindowVisible } from "./windows";

export type UnitDoes = "stand" | "strafe" | "attack" | "cast";
/** How much of its drawing the Proving Ground's floor has. */
export type FloorDetail = "off" | "basic" | "full";
export type UnitLook = "keep" | "toward" | "away";
export type Placing = "player" | "dummy" | "ally" | "attacker" | "caster" | "strafer";
export type Switch = "held" | "unhurt" | "endless" | "ready";
export type Layer = "bodies" | "facing" | "spell" | "sight" | "collision" | "velocity" | "backs";

/** `crates/arena-client/src/proving/mod.rs` `Command`, one for one. */
export type Ask =
  | { do: "watch"; on: boolean }
  | { do: "enter" | "leave" | "reset" | "step" }
  | { do: "spot"; id: string }
  | { do: "place"; what: Placing | null }
  | { do: "cheat"; actor: number; switch: Switch; on: boolean }
  | { do: "combat"; actor: number; on: boolean | null }
  | { do: "pace" | "speed"; percent: number }
  | { do: "health"; actor: number; value: number }
  | { do: "resource"; actor: number; index: number; value: number }
  | { do: "floor"; detail: FloorDetail }
  | { do: "look"; actor: number; look: UnitLook }
  | { do: "cooldowns" | "refresh" | "clearAuras" | "remove"; actor: number }
  | { do: "aura"; actor: number; caster: number; spell: string; effect: number }
  | { do: "does"; actor: number; does: UnitDoes }
  | { do: "freeze" | "pause"; on: boolean }
  | { do: "overlay"; layer: Layer; on: boolean }
  | { do: "shape"; spell: string | null };

export type Switches = Record<Switch, boolean> & { pace: number; combat: boolean | null };
export type Resource = { name: string; value: number; max: number };
type Timed = { name: string; seconds: number };
export type UnitReport = {
  actor: number;
  name: string | null;
  class: string;
  does: UnitDoes | null;
  look: UnitLook | null;
  practice: boolean;
  health: number;
  maxHealth: number;
  resources: Resource[];
  x: number;
  z: number;
  facing: number;
  distance: number;
  sight: boolean;
  faced: boolean;
  combat: number;
  gcd: number;
  swing: number;
  cast: Timed | null;
  cooldowns: Timed[];
  auras: (Timed & { kind: string | null; harmful: boolean; amount: number })[];
  switches: Switches | null;
};
export type AuraChoice = {
  class: string;
  spell: string;
  effect: number;
  name: string;
  kind: string;
  harmful: boolean;
  seconds: number;
};
export type ProvingLists = {
  name: string;
  spots: { id: string; name: string }[];
  auras: AuraChoice[];
};
export type ProvingState = {
  zone: boolean;
  networked: boolean;
  /** Overlays and readouts: not in a live match. */
  allowed: boolean;
  paused: boolean;
  speed: number;
  placing: Placing | null;
  layers: Record<Layer, boolean>;
  floor: FloorDetail;
  shape: string | null;
  tick: number;
  player: {
    x: number;
    z: number;
    height: number;
    facing: number;
    speed: number;
    combat: number;
    switches: Switches | null;
    health: number;
    maxHealth: number;
    resources: Resource[];
  };
  unit: UnitReport | null;
  units: { actor: number; name: string; does: UnitDoes; held: boolean }[];
  /** The floor under the cursor (mm). */
  cursor: [number, number] | null;
  spell: {
    name: string;
    range: number;
    minRange: number;
    shape: string | null;
    reaches: number;
    refused: string | null;
  } | null;
};

/** The engine's latest report; null while the panel is closed. */
export const proving = createStore<ProvingState | null>(null);
export const provingLists = createStore<ProvingLists | null>(null);

let asked: Ask[] = [];
/** The way back to the hub, for a zone entered from there. */
let back: (() => boolean) | null = null;

export function ask(...commands: Ask[]) {
  asked.push(...commands);
}

/** Polled by the engine every frame. */
export function readAdmin(): string | undefined {
  if (!asked.length) return undefined;
  const json = JSON.stringify(asked);
  asked = [];
  return json;
}

export function onAdmin(raw: unknown) {
  // A report on its way as the panel closed.
  if (!adminWindowVisible.get()) return;
  const { lists, ...state } = raw as ProvingState & { lists?: ProvingLists };
  if (lists) provingLists.set(lists);
  proving.set(state);
}

/** Opens the Proving Ground. From a hub world, `leave` closes its connection
 * and the engine opens the zone in the frame it is gone; `toHub` is the way
 * back there, or null when the player did not come from it. */
export function enterProving(leave: () => void, toHub: (() => boolean) | null) {
  mapEditorVisible.set(false);
  back = toHub;
  ask({ do: "enter" });
  leave();
}

/** Back to where the zone was entered from: the hub, whose arrival closes
 * the zone, or the practice arena. A second press always ends in the arena,
 * should the hub not answer. */
export function leaveProving() {
  const toHub = back;
  back = null;
  if (!toHub?.()) ask({ do: "leave" });
}

/** The map editor works on the arena, so the zone closes first. */
export function openMapEditor() {
  if (proving.get()?.zone) ask({ do: "leave" });
  mapEditorVisible.set(true);
}

/** While the panel is open the engine reports to it. */
export function watchProving() {
  ask({ do: "watch", on: true });
  return () => {
    proving.set(null);
    ask({ do: "watch", on: false });
  };
}

/** The panel's key: nothing for a player who may not open it. */
export function toggleAdminPanel() {
  const account = accountService.get()?.state.get() ?? LOADING_ACCOUNT;
  const admin = !!account.me?.admin;
  if (mapEditorAllowed(admin)) adminWindowVisible.set(!adminWindowVisible.get());
}
