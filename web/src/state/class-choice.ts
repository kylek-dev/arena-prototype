// The class this player chose (ADR 0097), kept on this device like the
// other per-player choices (appearance, weapons): the door is told it with
// every queue, lobby and challenge request, and checks it.

import { isSelectable, classById, loadClassChoice, saveClassChoice } from "../domain/classes";
import { createStore } from "./store";

function storage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

/** The chosen class's data id: the saved choice, else the default class. */
export const classChoice = createStore(loadClassChoice(storage()));
/** Why the last choice could not be saved on this device (empty when saved). */
export const classSaveError = createStore("");

/** Chooses class `id`, if a seat may play it; saves it on this device. */
export function chooseClass(id: string) {
  const row = classById(id);
  if (!row || !isSelectable(row)) return false;
  classChoice.set(row.id);
  classSaveError.set(
    saveClassChoice(storage(), row.id)
      ? ""
      : "Your class applies now but could not be saved on this device.",
  );
  return true;
}
