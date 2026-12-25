// What the loading screen and the hub cover show: one bar each, filled by
// real progress (the user's request of 2026-12-12), not an endless sweep.
// Pure, so it is unit tested.

/** Bytes of the engine read so far, of its whole size when known. */
export type Download = { loaded: number; total: number };

/** The engine's startup report, from its HUD snapshot. */
type Startup = {
  phase: string;
  ready: boolean;
  loaded?: number;
  total?: number;
  warm?: number;
  hub?: { ready: boolean; loaded: number; total: number; warm?: number };
};

type Scene = { hub?: boolean; proving?: boolean; startup?: Startup } | null;

export type Progress = { value: number; label: string };

const share = (done: number, total: number) => (total > 0 ? Math.min(1, done / total) : 0);

/** The share of the bar each stage of the arena's startup fills. */
const DOWNLOAD = 0.4;
const ASSETS = 0.4;

/** The arena's startup: the engine downloads, then its characters and
 * textures load, then the camera sweeps once to build the graphics. */
export function arenaProgress(download: Download | null, scene: Scene): Progress {
  const startup = scene?.startup;
  if (!scene) {
    if (download && download.total > 0 && download.loaded >= download.total)
      return { value: DOWNLOAD, label: "Starting the game" };
    return {
      value: DOWNLOAD * (download ? share(download.loaded, download.total) : 0),
      label: "Downloading the game",
    };
  }
  if (!startup) return { value: DOWNLOAD, label: "Loading characters and textures" };
  if (startup.ready) return { value: 1, label: "Ready" };
  if (startup.phase === "assets")
    return {
      value: DOWNLOAD + ASSETS * share(startup.loaded ?? 0, startup.total ?? 0),
      label: "Loading characters and textures",
    };
  return {
    value: DOWNLOAD + ASSETS + (1 - DOWNLOAD - ASSETS) * Math.min(1, startup.warm ?? 0),
    label: "Preparing the graphics",
  };
}

/** The share of the hub cover's bar its models fill; the sweep fills the rest. */
const MODELS = 0.85;

/** Entering a hub world: its town's models load, then the camera sweeps. */
export function hubProgress(scene: Scene): Progress {
  const town = scene?.startup?.hub;
  if (!scene?.hub || scene.proving || !town) return { value: 0, label: "Entering the hub" };
  if (town.ready) return { value: 1, label: "Ready" };
  if (town.total > 0 && town.loaded < town.total)
    return { value: MODELS * share(town.loaded, town.total), label: "Loading the town" };
  return {
    value: MODELS + (1 - MODELS) * Math.min(1, town.warm ?? 0),
    label: "Preparing the town",
  };
}

/** A bar's value as a whole percentage, for its label. */
export const percent = (value: number) => Math.round(Math.max(0, Math.min(1, value)) * 100);
