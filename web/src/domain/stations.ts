// The hub's stations (ADR 0193): objects the player walks up to and uses.
// Where they stand, how far they reach and which is near is the engine's
// (`assets/hub/stations.json`, `stations.rs`); the page names and opens them.

export const STATIONS = {
  mirror: { label: "Appearance" },
  forge: { label: "Forge" },
} as const;
export type StationId = keyof typeof STATIONS;

/** The stations about the player, as the engine publishes them. */
export type StationView = {
  /** The one the interact key uses: in reach, and faced or pointed at. */
  near: StationId | null;
  /** Every one in reach, whichever way the player looks. */
  within: StationId[];
  /** The one under the cursor, at any distance it can be seen from. */
  hovered: StationId | null;
};

export const isStation = (id: unknown): id is StationId =>
  typeof id === "string" && Object.hasOwn(STATIONS, id);

export function validStationView(raw: unknown): raw is StationView {
  if (typeof raw !== "object" || raw === null) return false;
  const { near, within, hovered } = raw as Record<string, unknown>;
  return (
    (near === null || isStation(near)) &&
    (hovered === null || isStation(hovered)) &&
    Array.isArray(within) &&
    within.every(isStation) &&
    (near === null || within.includes(near))
  );
}

export function sameStationView(a: StationView | undefined, b: StationView | undefined) {
  return (
    a?.near === b?.near &&
    a?.hovered === b?.hovered &&
    (a?.within.join() ?? null) === (b?.within.join() ?? null)
  );
}
