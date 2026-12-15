// The class this player chose (ADR 0097), kept on this device like the
// other per-player choices (appearance, weapons): the door is told it with
// every queue, lobby and challenge request, and checks it.
//
// Two parts since slice 4.1: the choice for queues, challenges, the hub and
// practice (`classChoice`, never a class kept for custom matches), and a
// custom lobby's own choice of such a class (`customClass`, the test kit),
// which lasts while the player is in that lobby and is not saved.

import { isSelectable, classById, loadClassChoice, saveClassChoice } from "../domain/classes";
import { createStore } from "./store";

function storage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

/** The chosen class's data id: the saved choice, else the player default. */
export const classChoice = createStore(loadClassChoice(storage()));
/** A class kept for custom matches chosen in a custom lobby (slice 4.1),
 * or null: custom lobbies play it instead of `classChoice`. */
export const customClass = createStore<string | null>(null);
/** Why the last choice could not be saved on this device (empty when saved). */
export const classSaveError = createStore("");

/** The class a custom lobby plays: its own choice, else the usual one. */
export function customChoice() {
  return customClass.get() ?? classChoice.get();
}

/** Chooses class `id`, if a seat may play it (in a custom lobby when
 * `custom`); saves a usual choice on this device. A class kept for custom
 * matches is chosen for custom lobbies only, and a usual choice replaces
 * it there too. */
export function chooseClass(id: string, custom = false) {
  const row = classById(id);
  if (!row) return false;
  if (!isSelectable(row)) {
    if (!custom || !isSelectable(row, true)) return false;
    customClass.set(row.id);
    return true;
  }
  customClass.set(null);
  classChoice.set(row.id);
  classSaveError.set(
    saveClassChoice(storage(), row.id)
      ? ""
      : "Your class applies now but could not be saved on this device.",
  );
  return true;
}

/** Out of the custom lobby: its own choice ends (slice 4.1). */
export function leaveCustomClass() {
  customClass.set(null);
}
