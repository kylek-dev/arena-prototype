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
  /** Where the near one's right side is on the canvas (CSS pixels); null
   * with none near or behind the camera. It moves with the camera. */
  screen?: [number, number] | null;
};

export const isStation = (id: unknown): id is StationId =>
  typeof id === "string" && Object.hasOwn(STATIONS, id);

export function validStationView(raw: unknown): raw is StationView {
  if (typeof raw !== "object" || raw === null) return false;
  const { near, within, hovered, screen } = raw as Record<string, unknown>;
  return (
    (near === null || isStation(near)) &&
    (hovered === null || isStation(hovered)) &&
    Array.isArray(within) &&
    within.every(isStation) &&
    (near === null || within.includes(near)) &&
    (screen === undefined ||
      screen === null ||
      (Array.isArray(screen) && screen.length === 2 && screen.every(Number.isFinite)))
  );
}

/** The same stations; where they are on the screen aside. */
export function sameStationView(a: StationView | undefined, b: StationView | undefined) {
  return (
    a?.near === b?.near &&
    a?.hovered === b?.hovered &&
    (a?.within.join() ?? null) === (b?.within.join() ?? null)
  );
}

/** The cursor's size on the screen (cursor-art.css): what a label beside
 * it keeps clear of. */
const CURSOR = 32;
const GAP = 10;
const MARGIN = 8;

type Pair = readonly [number, number];

/** The top left corner of a label of `size` beside `at`: right of it, left
 * of it with no room there, and always inside `view`. `at` is the cursor's
 * tip, or with `beside` "object" the object's right side. */
export function placeLabel(
  at: Pair,
  size: Pair,
  view: Pair,
  beside: "cursor" | "object",
): [number, number] {
  const cursor = beside === "cursor";
  const right = at[0] + (cursor ? CURSOR : 0) + GAP;
  const left = cursor && right + size[0] > view[0] - MARGIN ? at[0] - GAP - size[0] : right;
  const top = at[1] + (cursor ? CURSOR / 2 : 0) - size[1] / 2;
  const inside = (value: number, length: number, room: number) =>
    Math.round(Math.max(MARGIN, Math.min(value, room - MARGIN - length)));
  return [inside(left, size[0], view[0]), inside(top, size[1], view[1])];
}
