import type { Snapshot } from "../bridge/snapshot";
import type { AbilityId } from "../domain/action-bars/model";
import { engineStatus, spellCooldown } from "../domain/abilities/catalog";
import { missingResource } from "../domain/abilities/missing-resource";
import { createStore } from "../state/store";

const NO_RESOURCE = "Not enough resource";

export const castError = createStore<{ message: string } | null>(null);
let pending: { snapshot: Snapshot; ability: AbilityId } | null = null;

/** Shows why a cast was refused; with its `ability`, which resource it lacks. */
export function rejectCast(message: string, ability?: AbilityId) {
  pending = null;
  castError.set({
    message: message === NO_RESOURCE && ability ? missingResource(ability) : message,
  });
}

export function beginCast(state: Snapshot, ability: AbilityId = "pulse") {
  castError.set(null);
  pending = { snapshot: state, ability };
}

export function clearCastFeedback() {
  pending = null;
  castError.set(null);
}

/** A melee blow needs its enemy in front (ADR 0167). */
export const FACING_AWAY = "You are facing the wrong way";

/** How often the line repeats while the weapon still waits. */
const FACING_REPEAT_MS = 2_500;
let facingSaidAt: number | null = null;

/** Says why the weapon does not swing while its enemy is in reach but
 * behind the player: as it starts to wait, then every little while. */
export function observeSwingFacing(next: Snapshot, now = performance.now()) {
  if (!next.facingAway || next.spectating) {
    facingSaidAt = null;
    return;
  }
  if (facingSaidAt !== null && now - facingSaidAt < FACING_REPEAT_MS) return;
  facingSaidAt = now;
  castError.set({ message: FACING_AWAY });
}

/** The engine's feedback lines that name why a submitted cast was refused. */
const REJECTED_FEEDBACK = [
  "Select a target",
  "Out of range",
  "On cooldown",
  "Global cooldown",
  "Already casting",
  NO_RESOURCE,
  "Stand still to cast",
  "Locked out",
  "Line of sight blocked",
  FACING_AWAY,
  "Too close",
  "No summons",
  "Rooted",
  "Can't target that location",
  "Aim at the ground",
  "Round complete",
  "You are defeated",
  "Not possible now",
];

// Observe only submitted attempts, never turn passive availability into an error.
export function observeCastResult(next: Snapshot) {
  if (!pending) return;
  if (next.tick < pending.snapshot.tick) {
    clearCastFeedback();
    return;
  }
  if (next.tick === pending.snapshot.tick) return;
  const { snapshot: previous, ability } = pending;
  // A ground spell being aimed (ADR 0101): nothing is cast until the click,
  // so keep watching until it is cast, refused or the aim is cancelled. A
  // refusal while still aiming ("Aim at the ground") shows at once.
  if (next.aiming?.spell === ability) {
    if (next.feedback !== previous.feedback && REJECTED_FEEDBACK.includes(next.feedback)) {
      castError.set({ message: next.feedback });
    }
    pending = { snapshot: next, ability };
    return;
  }
  // Held by the cast buffer: keep watching until it fires or fails.
  if (next.player.buffered === ability) {
    pending = { snapshot: next, ability };
    return;
  }
  pending = null;
  if (
    spellCooldown(next, ability) > spellCooldown(previous, ability) ||
    next.player.cast?.spell === ability ||
    next.target.health < previous.target.health
  )
    return;
  const status = engineStatus(next, ability) ?? next.attackStatus;
  if (next.feedback !== previous.feedback && REJECTED_FEEDBACK.includes(next.feedback)) {
    rejectCast(next.feedback, ability);
  } else if (status !== "Ready") {
    rejectCast(status, ability);
  }
}
