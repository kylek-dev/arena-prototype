// The ambience of the hub and of arenas (ADR 0199): the checked shape of what the engine says
// of it, and its commands. No browser audio here.

/** What the engine says once as it starts (`Data::setup_json`). */
export interface AmbienceSetup {
  /** Names, in the order the commands number them. */
  sounds: string[];
  /** The numbers of the sounds each place has: the hub, then arenas. */
  places: number[][];
  /** How much of itself a loop's file has at either end. */
  loopPadMs: number;
  loading: { settleMs: number; pauseMs: number };
}

export function parseAmbienceSetup(value: unknown): AmbienceSetup | null {
  const v = value as Partial<AmbienceSetup> | null;
  if (typeof v !== "object" || v === null) return null;
  const { sounds, loopPadMs, loading } = v;
  if (!Array.isArray(sounds) || !sounds.every((name) => typeof name === "string")) return null;
  // An older engine has one place.
  const places = v.places ?? [sounds.map((_, number) => number)];
  const known = (number: unknown) => Number.isInteger(number) && Number(number) in sounds;
  if (!Array.isArray(places) || !places.every((of) => Array.isArray(of) && of.every(known)))
    return null;
  const times = [loopPadMs, loading?.settleMs, loading?.pauseMs];
  if (!loading || !times.every((ms) => Number.isFinite(ms) && Number(ms) >= 0)) return null;
  return {
    sounds,
    places,
    loopPadMs: Number(loopPadMs),
    loading: { settleMs: loading.settleMs, pauseMs: loading.pauseMs },
  };
}

/** The engine's commands (crates/arena-client/src/audio/ambience.rs): which,
 * voice, sound, gain, side, share of the loop or speed, fade. */
export const AMBIENCE_SIZE = 7;
export const AMBIENCE = { loop: 1, place: 2, stop: 3, step: 4, silence: 5 } as const;
