import { placeRiteInBars, removeRitesFromBars } from "../domain/action-bars/model";
import {
  cleanRiteName,
  cleanRiteText,
  newRiteId,
  type ClassBars,
  type Config,
} from "../domain/preferences/schema";
import { MAX_RITES, type SavedRite } from "../domain/rites/types";
import { config, updateConfig } from "./config";

/**
 * The player's saved rites (the game's macros, `domain/rites/types.ts`):
 * what the Rites window calls to make, change, delete and place them. They
 * are kept in the active profile, shared by every class's bars.
 */

/** The active profile's rites. */
export const rites = (): readonly SavedRite[] => config().rites;

/** The saved rite `id`, or undefined. */
export const riteById = (id: string): SavedRite | undefined =>
  config().rites.find((rite) => rite.id === id);

/** Saves a new rite and gives its id; null when the profile already has
 * `MAX_RITES`. The name is trimmed and cut to `MAX_RITE_NAME` ("Rite"
 * when empty), the text cut to `MAX_RITE_TEXT`. */
export function createRite(name: string, text: string): string | null {
  const current = config().rites;
  if (current.length >= MAX_RITES) return null;
  const id = newRiteId(current.map((rite) => rite.id));
  const rite: SavedRite = { id, name: cleanRiteName(name), text: cleanRiteText(text) };
  updateConfig((c) => ({ ...c, rites: [...c.rites, rite] }));
  return id;
}

/** Changes a saved rite's name or text (each cleaned as `createRite`
 * cleans it). Nothing when there is no such rite. */
export function updateRite(id: string, change: { name?: string; text?: string }) {
  updateConfig((c) => {
    if (!c.rites.some((rite) => rite.id === id)) return c;
    return {
      ...c,
      rites: c.rites.map((rite) =>
        rite.id === id
          ? {
              ...rite,
              name: change.name === undefined ? rite.name : cleanRiteName(change.name),
              text: change.text === undefined ? rite.text : cleanRiteText(change.text),
            }
          : rite,
      ),
    };
  });
}

/** `config` without rite `id`, every slot holding it emptied (every
 * class's bars). */
export function withoutRite(c: Config, id: string): Config {
  if (!c.rites.some((rite) => rite.id === id)) return c;
  const keep = (riteId: string) => riteId !== id;
  const classBars: Record<string, ClassBars> = {};
  for (const [classId, saved] of Object.entries(c.classBars))
    classBars[classId] = { ...saved, bars: removeRitesFromBars(saved.bars, keep) };
  return {
    ...c,
    rites: c.rites.filter((rite) => rite.id !== id),
    bars: removeRitesFromBars(c.bars, keep),
    classBars,
  };
}

/** Deletes a saved rite and empties every slot holding it. */
export function deleteRite(id: string) {
  updateConfig((c) => withoutRite(c, id));
}

/** Puts a saved rite in an action bar slot of the bars in play, as
 * dropping a spell there does. Nothing for an unknown rite or slot. */
export function placeRite(slotId: string, riteId: string) {
  updateConfig((c) => {
    if (c.assignmentsLocked || !c.rites.some((rite) => rite.id === riteId)) return c;
    const bars = placeRiteInBars(c.bars, slotId, riteId);
    return bars === c.bars ? c : { ...c, bars };
  });
}
