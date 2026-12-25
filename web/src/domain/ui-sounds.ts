// The interface's sounds (ADR 0197): which there are, and which one of those
// asked for at a moment is heard. Their numbers are in
// assets/data/ui-sounds.json. No browser audio here.
import data from "../../../assets/data/ui-sounds.json";

/** Every sound of the interface, by what happened. */
export const UI_SOUNDS = [
  "window_open",
  "window_close",
  "tab",
  /** An ordinary button or menu item. */
  "press",
  /** The main, lit button of a set. */
  "confirm",
  /** A checkbox, a choice of several, a dropdown's new value. */
  "toggle",
  "slider",
  /** The spellbook's page. */
  "page",
  /** A spell, rite or item taken in hand, and put somewhere. */
  "pick_up",
  "put_down",
  /** An infusion or a title worn or taken off. */
  "equip",
  "forge",
  /** The server or the game refused what was asked. */
  "denied",
  "queue_joined",
  "match_found",
  /** Each of the last seconds before a match or its gates open. */
  "countdown",
  /** An invite or a challenge arrived. */
  "invite",
  "whisper",
  "reward",
  "level_up",
  "item_rare",
  "item_epic",
  "item_legendary",
] as const;
export type UiSound = (typeof UI_SOUNDS)[number];

export interface UiSoundRow {
  /** The file, in the private folder's `audio/ui/`. */
  sound: string;
  /** Beside the file's own gain. */
  level: number;
  speed: number;
  /** Of several at one moment, the highest is heard. */
  priority: number;
  /** At most one in this time. */
  every_ms: number;
  /** The most its speed strays to either side, as a share. */
  pitch: number;
}
/** Heard with the tab in the background, whatever "Mute while the tab is in the
 * background" says: missing it costs the player a match. */
export const HEARD_IN_BACKGROUND: ReadonlySet<UiSound> = new Set<UiSound>(["match_found"]);
export const uiSoundRows: Record<UiSound, UiSoundRow> = data.events;
export const uiSoundFiles: Record<string, { length_ms: number; gain: number }> = data.sounds;
/** How many may sound at once, and how far a level strays (dB). */
export const UI_VOICES = data.voices;
export const UI_VOLUME_DB = data.volume_db;

/** Decides what is heard of what is asked for. One action often asks for
 * several (a button that closes one window and opens another): only the most
 * important is played. */
export function createUiSoundGate() {
  const last = new Map<UiSound, number>();
  let playing: { until: number; priority: number }[] = [];
  return (asked: readonly UiSound[], now: number): UiSound | null => {
    let best: UiSound | null = null;
    for (const event of asked)
      if (!best || uiSoundRows[event].priority > uiSoundRows[best].priority) best = event;
    if (!best) return null;
    const row = uiSoundRows[best];
    if (now - (last.get(best) ?? Number.NEGATIVE_INFINITY) < row.every_ms) return null;
    playing = playing.filter((voice) => voice.until > now);
    // With all voices taken, only something more important than one of them.
    if (playing.length >= UI_VOICES && playing.every((voice) => voice.priority >= row.priority))
      return null;
    last.set(best, now);
    const length = (uiSoundFiles[row.sound]?.length_ms ?? 0) / row.speed;
    playing.push({ until: now + length, priority: row.priority });
    return best;
  };
}
