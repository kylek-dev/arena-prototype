// Each class keeps its own action bars (ADR 0128): when the class the
// player plays changes (a class chosen in the hub or for practice, or the
// class a match seats them in) or another profile comes into use, the bars
// of the class in play are brought in and the others kept for later.

import { switchClassBars } from "../domain/preferences/schema";
import { config, preferences, updateConfig } from "../state/config";

type EngineStore = {
  get(): { playerClass?: string; spectating?: boolean } | null;
  subscribe(listener: () => void): () => void;
};

/** Keeps the bars in play those of the class the engine says the player
 * plays; nothing changes while spectating or before a class is known. */
export function installPerClassBars(engine: EngineStore) {
  const sync = () => {
    const state = engine.get();
    const playing = state && !state.spectating ? state.playerClass : undefined;
    if (!playing || playing === config().barsClass) return;
    updateConfig((current) => switchClassBars(current, playing));
  };
  sync();
  const stopEngine = engine.subscribe(sync);
  const stopPreferences = preferences.subscribe(sync);
  return () => {
    stopEngine();
    stopPreferences();
  };
}
