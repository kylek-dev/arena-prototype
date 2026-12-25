// Game sound (ADR 0135): the player's settings, and the checked shapes of
// what the engine and the build hand the page. No browser audio here.

/** Device-local, like the graphics settings. */
export interface AudioPreferences {
  version: 1;
  /** Percent, 0 to 100. */
  master: number;
  effects: number;
  /** The hub's wind, water, fires and steps (ADR 0199). */
  ambience: number;
  /** The interface's own sounds (ADR 0197), and whether there are any. */
  interface: number;
  interfaceSounds: boolean;
  muted: boolean;
  muteInBackground: boolean;
}

export const VOLUME = { min: 0, max: 100, step: 5 } as const;

export const defaultAudio: AudioPreferences = {
  version: 1,
  master: 80,
  effects: 100,
  ambience: 100,
  interface: 100,
  interfaceSounds: true,
  muted: false,
  muteInBackground: true,
};

const record = (value: unknown): Record<string, unknown> | null =>
  typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;

/** Saved settings, checked: a missing or broken field takes its default;
 * anything that is not a version 1 record is refused. */
export function parseAudio(value: unknown): AudioPreferences | null {
  const v = record(value);
  if (v?.version !== 1) return null;
  const volume = (field: unknown, fallback: number) =>
    typeof field === "number" && Number.isFinite(field)
      ? Math.min(VOLUME.max, Math.max(VOLUME.min, Math.round(field)))
      : fallback;
  const flag = (field: unknown, fallback: boolean) =>
    typeof field === "boolean" ? field : fallback;
  return {
    version: 1,
    master: volume(v.master, defaultAudio.master),
    effects: volume(v.effects, defaultAudio.effects),
    ambience: volume(v.ambience, defaultAudio.ambience),
    interface: volume(v.interface, defaultAudio.interface),
    interfaceSounds: flag(v.interfaceSounds, defaultAudio.interfaceSounds),
    muted: flag(v.muted, defaultAudio.muted),
    muteInBackground: flag(v.muteInBackground, defaultAudio.muteInBackground),
  };
}

/** A volume slider's level: squared, so each step sounds like one. */
export const volumeGain = (percent: number) => (percent / 100) ** 2;

/** Whether the player hears spells at all: if not, none is even loaded. */
export const wantsSound = (p: AudioPreferences) => !p.muted && p.master > 0 && p.effects > 0;
/** The same for the interface's sounds. */
export const wantsUiSound = (p: AudioPreferences) =>
  !p.muted && p.interfaceSounds && p.master > 0 && p.interface > 0;

/** The same for the hub's ambience. */
export const wantsAmbience = (p: AudioPreferences) => !p.muted && p.master > 0 && p.ambience > 0;

/** What the engine says once as it starts (`Sounds::setup_json`). */
export interface AudioSetup {
  /** Names, in the order the commands number them. */
  sounds: string[];
  master: {
    drive: number;
    ceiling: number;
    limitFrom: number;
    limitRatio: number;
    limitAttackMs: number;
    limitReleaseMs: number;
  };
  loading: { settleMs: number; pauseMs: number };
}

const numbers = <K extends string>(value: unknown, keys: readonly K[]) => {
  const v = record(value);
  return v && keys.every((key) => Number.isFinite(v[key])) ? (v as Record<K, number>) : null;
};

export function parseAudioSetup(value: unknown): AudioSetup | null {
  const v = record(value);
  const master = numbers(v?.master, [
    "drive",
    "ceiling",
    "limitFrom",
    "limitRatio",
    "limitAttackMs",
    "limitReleaseMs",
  ] as const);
  const loading = numbers(v?.loading, ["settleMs", "pauseMs"] as const);
  if (!v || !master || !loading) return null;
  if (!Array.isArray(v.sounds) || !v.sounds.every((name) => typeof name === "string")) return null;
  return { sounds: v.sounds, master, loading };
}

/** The build's `assets/audio/index.json` (scripts/audio/pack_sounds.py):
 * where each sound lies in the bundle, or no bundle at all. */
export interface SoundIndex {
  bundle: string | null;
  sounds: Map<string, readonly [offset: number, length: number]>;
}

export function parseSoundIndex(value: unknown): SoundIndex | null {
  const v = record(value);
  const sounds = record(v?.sounds);
  if (v?.version !== 1 || !sounds) return null;
  if (v.bundle === null) return { bundle: null, sounds: new Map() };
  if (typeof v.bundle !== "string" || !/^[a-z0-9-]+\.bin$/.test(v.bundle)) return null;
  const found: SoundIndex["sounds"] = new Map();
  for (const [name, at] of Object.entries(sounds)) {
    if (!Array.isArray(at) || at.length !== 2) return null;
    const [offset, length] = at;
    if (!Number.isSafeInteger(offset) || !Number.isSafeInteger(length)) return null;
    if (offset < 0 || length <= 0) return null;
    found.set(name, [offset, length]);
  }
  return { bundle: v.bundle, sounds: found };
}

/** The engine's commands (crates/arena-client/src/audio/mixer.rs): so many
 * numbers each, the first one saying which. */
export const COMMAND_SIZE = 9;
export const COMMAND = { start: 1, place: 2, stop: 3, silence: 4 } as const;
