import { type AudioPreferences, defaultAudio, parseAudio } from "../domain/audio";
import { createStore } from "./store";

export const AUDIO_KEY = "arena.audio.v1";

export function loadAudio(storage: Pick<Storage, "getItem">): AudioPreferences {
  try {
    return (
      parseAudio(JSON.parse(storage.getItem(AUDIO_KEY) ?? "null")) ?? {
        ...defaultAudio,
      }
    );
  } catch {
    return { ...defaultAudio };
  }
}

function initialAudio() {
  try {
    return loadAudio(localStorage);
  } catch {
    return { ...defaultAudio };
  }
}

export const audio = createStore(initialAudio());
export const audioSaveError = createStore("");
/** Where the sounds are: not loaded yet, loading, ready to play, or missing
 * from this build (ADR 0135: they are not in the public repository). */
export const soundStatus = createStore<"waiting" | "loading" | "ready" | "missing">("waiting");

export function updateAudio(patch: Partial<Omit<AudioPreferences, "version">>) {
  const next = parseAudio({ ...audio.get(), ...patch });
  if (!next) return;
  audio.set(next);
  try {
    localStorage.setItem(AUDIO_KEY, JSON.stringify(next));
    audioSaveError.set("");
  } catch {
    audioSaveError.set("Sound settings apply now but could not be saved on this device.");
  }
}
