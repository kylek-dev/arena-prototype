import { InputState } from "../../input.js";
import {
  availability,
  canActivate,
  canBuffer,
  isEngineReady,
  raisesWall,
  readyButForTarget,
  SPELLS,
} from "../domain/abilities/catalog";
import { isAbilityId } from "../domain/action-bars/model";
import { isWeaponAttackSlot, ownKit } from "../domain/classes";
import { beginCast, clearCastFeedback, rejectCast } from "./cast-feedback";
import { nameplateNotice, setNameplates } from "./nameplate-feedback";
import { toggleMute } from "./sound-feedback";
import { pressRite, resetRiteProgress } from "./rites";
import { resolveUnit, type UnitTag, type UnitRoster } from "../domain/units/tags";
import { type Reaction, reactionTo } from "../domain/units/reaction";
import type { Aura } from "../domain/units/auras";
import type { Snapshot } from "../bridge/snapshot";
import { config } from "../state/config";
import {
  characterWindowVisible,
  inventoryWindowVisible,
  ritesWindowVisible,
} from "../state/windows";
import { toggleAdminPanel } from "../state/proving";
import { clearCombatLog, toggleCombatLog, toggleRecap } from "./combat-log";
import { tabTarget, targetEnemyFor } from "./tab-targeting";
import { useNearStation } from "./stations";
import { drawWeapon, toggleSheath } from "../state/sheath";
import {
  draggingSpell,
  blocksGameplay,
  engine,
  error,
  focus,
  interaction,
  inputReset,
  setMode,
  setPanel,
} from "../state/session";
export const input = new InputState();
export function setSpectatorCamera(target: "free" | number) {
  const s = engine.get();
  if (!s?.spectating || error.get() || blocksGameplay()) return;
  if (target === "free") {
    input.requestSpectatorCamera("free");
    return;
  }
  const count = s.roster?.length ?? 0;
  if (Number.isInteger(target) && target >= 0 && target < count) {
    input.requestSpectatorCamera(target);
  }
}
export function cycleSpectatorCamera(step: 1 | -1) {
  const s = engine.get();
  if (!s?.spectating || error.get() || blocksGameplay()) return;
  const count = s.roster?.length ?? 0;
  if (count <= 0) return;
  const current = s.spectatorFollow ?? null;
  const next = current === null ? (step > 0 ? 0 : count - 1) : (current + step + count) % count;
  input.requestSpectatorCamera(next);
}
export function unitRoster(s: Snapshot, focused: string | null): UnitRoster {
  // A standing summon or companion may be the target (ADR 0111).
  const standing = s.summons?.filter((unit) => unit.health > 0) ?? [];
  return {
    player: s.player,
    target: s.roster
      ? (s.roster.find((unit) => unit.actor === s.selectedActor) ??
        standing.find((unit) => unit.actor === s.selectedActor) ??
        null)
      : s.selected
        ? s.selectedPlayer
          ? s.player
          : s.target
        : null,
    focus: focused,
    opponents: s.roster?.filter((unit) => unit.tag.startsWith("Opponent")) ?? [s.target],
    team: s.roster?.filter((unit) => unit.tag.startsWith("Team") && unit.id !== s.player.id) ?? [],
    summons: standing,
  };
}
/** What a click on a unit does: target it, focus it, or interact with it
 * (a right-click on its body or nameplate, ADR 0146). */
export type UnitAction = "target" | "focus" | "interact";

export function interactUnit(tag: UnitTag, action: UnitAction) {
  const s = engine.get();
  if (!s || s.spectating) return;
  const roster = unitRoster(s, focus.get());
  const unit = resolveUnit(tag, roster);
  if (!unit) return;
  if (action === "interact") interact(unit.id, reactionTo(unit, roster));
  else interactEntity(unit.id, action);
}

/**
 * The interact action (ADR 0146): what a right-click on a unit does, by
 * its reaction to the player. An enemy is targeted and attacked (the
 * attack input, as the attack slot sends it: a weapon engages it, a caster
 * casts its basic spell at it); a friend, or the player, is targeted.
 * Focus stays in the unit menu and its keybinding.
 */
export function interact(id: string, reaction: Reaction | null) {
  switch (reaction) {
    case "self":
    case "friendly":
      interactEntity(id, "target");
      return;
    case "hostile":
      // The engine selects first, then judges the attack at the new
      // target, both from this one input sample.
      if (interactEntity(id, "target")) {
        drawWeapon();
        input.requestAttack();
      }
      return;
    case null:
      return;
  }
}

// Local practice identities only; focus never changes selection as a side
// effect. Says whether it acted.
export function interactEntity(id: string, action: "target" | "focus"): boolean {
  const s = engine.get();
  if (draggingSpell.get() || error.get() || blocksGameplay() || !isEngineReady(s)) return false;
  if (!s || s.spectating) return false;
  const unit =
    s.roster?.find((unit) => unit.id === id) ??
    s.summons?.find((unit) => unit.id === id && unit.health > 0);
  if (s.roster ? !unit : s.target.id !== id && s.player.id !== id) return false;
  if (action === "focus") focus.set(id);
  else {
    if (unit) {
      input.selectActor = unit.actor;
      return true;
    }
    input.select = s.target.id === id;
    input.selectPlayer = s.player.id === id;
  }
  return true;
}

/**
 * A right-click on one of the player's own buffs (ADR 0146): asks the
 * server to cancel the player's buffs of that spell. Never a debuff, never
 * another unit's aura, never one its data keeps (`noCancel`); the rules
 * judge the rest (links and passives stay).
 */
export function cancelOwnBuff(aura: Aura) {
  if (aura.debuff || aura.kind === "link") return;
  if (draggingSpell.get() || error.get() || blocksGameplay()) return;
  const s = engine.get();
  if (!isEngineReady(s) || !s || s.spectating) return;
  if (SPELLS[aura.spell]?.noCancel) return;
  if (!s.player.auras?.some((own) => own.spell === aura.spell && !own.debuff)) return;
  input.requestCancelAura(aura.spell);
}
export function activateSlot(id: string) {
  if (draggingSpell.get() || error.get() || blocksGameplay()) return;
  const slot = config()
    .bars.flatMap((b) => b.slots)
    .find((s) => s.id === id);
  const state = engine.get();
  // A slot holding a rite presses it (the game's macros, runtime/rites.ts).
  if (slot?.rite) {
    if (isEngineReady(state) && !state.spectating) pressRite(slot.rite);
    return;
  }
  if (!slot?.ability || !isAbilityId(slot.ability) || !isEngineReady(state) || state?.spectating)
    return;
  // The attack slot of a class with a weapon (ADR 0125): its attack
  // input engages the target; the engine answers with its status.
  if (isWeaponAttackSlot(state, slot.ability)) {
    // Without an enemy targeted, the attack picks one as Tab does; the
    // engine judges the fresh target (its status here is the old one's).
    const retargeted = !state.won && targetEnemyFor(state);
    if (!retargeted && state.attackStatus !== "Ready") {
      rejectCast(state.attackStatus);
      return;
    }
    drawWeapon();
    input.requestAttack();
    return;
  }
  // Another class's spell in the slot: the slot shows empty, and so does nothing.
  if (!ownKit(state).has(slot.ability)) return;
  const { castBufferMs } = config();
  // A harmful spell without an enemy targeted picks one as Tab does; the
  // engine and the server judge the fresh target, and the cast's feedback
  // reports a refusal (its status here is the old target's).
  const retargeted =
    !SPELLS[slot.ability]?.friendly &&
    (readyButForTarget(state, slot.ability) || canBuffer(state, slot.ability, castBufferMs)) &&
    targetEnemyFor(state);
  if (
    !retargeted &&
    !canActivate(state, slot.ability) &&
    !canBuffer(state, slot.ability, castBufferMs)
  ) {
    rejectCast(availability(state, slot.ability), slot.ability);
    return;
  }
  drawWeapon(); // fighting draws the sword from the back
  beginCast(state, slot.ability);
  input.setCastBuffer(castBufferMs);
  input.setGroundAtCursor(config().groundCastAtCursor);
  input.requestCast(slot.ability);
}
/** Whether the local player has an active cast (never while spectating). */
export function isCasting(s: Snapshot | null = engine.get()) {
  return !!s && !s.spectating && isEngineReady(s) && !!s.player.cast;
}

/** Whether the local player is aiming a ground spell (ADR 0101): Escape
 * ends aiming before it stops a cast or opens anything. */
export function isAiming(s: Snapshot | null = engine.get()) {
  return !!s && !s.spectating && isEngineReady(s) && !!s.aiming;
}

/** Whether the spell being aimed raises a wall: the mouse wheel turns it
 * (ADR 0232), whatever the wheel is bound to. */
export function isAimingWall(s: Snapshot | null = engine.get()) {
  return isAiming(s) && raisesWall(s!.aiming!.spell);
}

/** How long after a stop request Escape stops intercepting (about one round trip). */
export const STOP_CAST_GRACE_MS = 500;
let lastStopAt = Number.NEGATIVE_INFINITY;

/** Whether a stop was requested within {@link STOP_CAST_GRACE_MS}. */
export function stopRecentlyRequested(now = performance.now()) {
  return now - lastStopAt < STOP_CAST_GRACE_MS;
}

/** Ends ground aiming, or else cancels the local player's active cast, on
 * the next tick (a no-op when idle). */
export function stopCasting() {
  if (!isCasting() && !isAiming()) return;
  input.requestStopCast();
  lastStopAt = performance.now();
}

export function dispatch(action: string) {
  const interfaceAction = [
    "menu",
    "settings",
    "spellbook",
    "rites",
    "inventory",
    "character",
    "combatLog",
    "deathRecap",
    "adminPanel",
    "quickBind",
    "layout",
  ].includes(action);
  if (!interfaceAction && (draggingSpell.get() || error.get() || blocksGameplay())) return;
  const s = engine.get();
  if (!interfaceAction && !isEngineReady(s)) return;
  if (action.startsWith("slot:")) {
    if (!s?.spectating) activateSlot(action.slice(5));
    return;
  }
  // The same key in the hub, in a match and while watching one.
  if (action === "toggleMute") {
    toggleMute();
    return;
  }
  if (s?.spectating) {
    switch (action) {
      case "toggleEnemyNameplates":
      case "toggleFriendlyNameplates": {
        const side = action === "toggleEnemyNameplates" ? "enemy" : "friendly";
        setNameplates(side, !config().nameplates[side]);
        break;
      }
      case "jump":
        input.jump = true;
        break;
      case "nextTarget":
        cycleSpectatorCamera(1);
        break;
      case "previousTarget":
        cycleSpectatorCamera(-1);
        break;
      case "clearTarget":
        setSpectatorCamera("free");
        break;
      case "menu":
        setPanel(interaction.get().panel === "menu" ? null : "menu");
        break;
      case "settings":
        setPanel(interaction.get().panel === "settings" ? null : "settings");
        break;
      case "inventory":
        inventoryWindowVisible.set(!inventoryWindowVisible.get());
        break;
      case "character":
        characterWindowVisible.set(!characterWindowVisible.get());
        break;
      case "combatLog":
        toggleCombatLog();
        break;
      case "deathRecap":
        toggleRecap(null);
        break;
      case "adminPanel":
        toggleAdminPanel();
        break;
    }
    return;
  }
  switch (action) {
    case "toggleEnemyNameplates":
    case "toggleFriendlyNameplates": {
      const side = action === "toggleEnemyNameplates" ? "enemy" : "friendly";
      setNameplates(side, !config().nameplates[side]);
      break;
    }
    case "jump":
      input.jump = true;
      break;
    case "stopCasting":
      stopCasting();
      break;
    case "interact":
      useNearStation();
      break;
    case "toggleSheath":
      toggleSheath();
      break;
    case "autorun":
      input.autorun = !input.autorun;
      break;
    case "forward":
    case "back":
      input.autorun = false;
      break;
    case "menu":
      setPanel(interaction.get().panel === "menu" ? null : "menu");
      break;
    case "nextTarget":
    case "previousTarget":
      if (s) tabTarget(s, action === "nextTarget" ? 1 : -1);
      break;
    case "clearTarget":
      input.clear = true;
      break;
    case "setFocus":
      if (s) focus.set(unitRoster(s, focus.get()).target?.id ?? null);
      break;
    case "clearFocus":
      focus.set(null);
      break;
    case "targetFocus":
      interactUnit("Focus", "target");
      break;
    case "reset":
      inputReset.set(inputReset.get() + 1);
      // A practice restart starts a new log (ADR 0123).
      clearCombatLog();
      nameplateNotice.set(null);
      clearCastFeedback();
      resetRiteProgress();
      focus.set(null);
      input.requestReset();
      break;
    case "settings":
      setPanel(interaction.get().panel === "settings" ? null : "settings");
      break;
    case "spellbook":
      setPanel(interaction.get().panel === "spellbook" ? null : "spellbook");
      break;
    case "rites":
      if (!s?.spectating) ritesWindowVisible.set(!ritesWindowVisible.get());
      break;
    case "inventory":
      inventoryWindowVisible.set(!inventoryWindowVisible.get());
      break;
    case "character":
      characterWindowVisible.set(!characterWindowVisible.get());
      break;
    case "combatLog":
      toggleCombatLog();
      break;
    case "deathRecap":
      toggleRecap(0);
      break;
    case "adminPanel":
      toggleAdminPanel();
      break;
    case "quickBind":
      setMode("quick");
      break;
    case "layout":
      setMode("layout");
      break;
  }
}
