import type { FrameParts } from "./frame-parts";

export type Layout = {
  x: number;
  y: number;
  /** Px added to where `x`/`y` put it (times the interface scale), so the
   * default frames keep clear of each other on every screen (ADR 0202).
   * Gone once the player moves the frame. */
  px?: { x: number; y: number };
  scale: number;
  visible: boolean;
  locked: boolean;
  /** The frame's background opacity (0 = none, 1 = solid), for frames that
   * draw one (unit frames and action bars); absent for the others. */
  background?: number;
  /** Whether a unit frame shows its round portrait socket; absent for
   * other frames. */
  portrait?: boolean;
  /** A unit frame's parts the player placed (ADR 0202). */
  parts?: FrameParts;
  /** The px between the frames of a list; absent, `LIST_GAP.initial`. */
  gap?: number;
  /** The chat box only: until the player sizes it, it narrows to the room
   * beside the default action bars (`fittedChat`). */
  fit?: true;
};
/** Unit frames' default background opacity: none (the bars carry them). */
export const FRAME_BACKGROUND = 0;
/** Action bars draw no background by default. */
export const BAR_BACKGROUND = 0;
export const clamp = (n: number, min: number, max: number) => Math.min(max, Math.max(min, n));
export function layout(x = 0.04, y = 0.18, background?: number): Layout {
  const l: Layout = { x, y, scale: 1, visible: true, locked: false };
  if (background !== undefined) l.background = background;
  return l;
}
/** A unit frame's default place, with its portrait shown. */
export function unitFrameLayout(x: number, y: number): Layout {
  return { ...layout(x, y, FRAME_BACKGROUND), portrait: true };
}
/** A default place: `layout`, moved by `px` and drawn at `scale`. */
export function placedAt(l: Layout, px: { x: number; y: number }, scale = l.scale): Layout {
  return { ...l, px, scale };
}
/** The default action bars: their size, how far apart their rows are, and
 * the px a full bar and its row take before the scale. */
export const BARS = { scale: 0.85, pitch: 60, width: 824, height: 76, rows: 3 } as const;
/** The player's cast bar stands on the third row, whether a class has it
 * or not, so it is in the same place for every class. */
export const CAST_BAR_LIFT = 192;
/** The `index`th action bar's default place: rows from the bottom of the
 * screen up, centred, no background; a fourth above the cast bar. */
export function barLayout(index = 0): Layout {
  const lift = index < BARS.rows ? BARS.pitch * index : CAST_BAR_LIFT + 44;
  return placedAt(layout(0.5, 1, BAR_BACKGROUND), { x: 0, y: 0 - lift }, BARS.scale);
}
/** Every bar at its default place, each one row. */
export function placeBars<T extends { rows: number; vertical: boolean; layout: Layout }>(
  bars: readonly T[],
): T[] {
  return bars.map((bar, index) => ({
    ...bar,
    rows: 1,
    vertical: false,
    layout: barLayout(index),
  }));
}
/** The size of a chat box that still fits (`Layout.fit`): beside the default
 * action bars and under the party frames, no smaller than can be read. */
export function fittedChat(
  size: { width: number; height: number },
  viewport: { width: number; height: number },
  zoom: number,
) {
  const width = (viewport.width / 2 - 20) / zoom - (BARS.width * BARS.scale) / 2;
  const height = (0.6 * viewport.height) / zoom - 290;
  return {
    width: Math.round(clamp(width, Math.min(260, size.width), size.width)),
    height: Math.round(clamp(height, Math.min(140, size.height), size.height)),
  };
}
// x/y are normalized fractions of the available top-left travel, not the viewport.
export function position(
  l: Layout,
  viewport: { width: number; height: number },
  size: { width: number; height: number },
  zoom = 1,
) {
  const axis = (share: number, px: number, travel: number) =>
    clamp(clamp(share, 0, 1) * travel + px * zoom, 0, travel);
  return {
    left: axis(l.x, l.px?.x ?? 0, Math.max(0, viewport.width - size.width * l.scale)),
    top: axis(l.y, l.px?.y ?? 0, Math.max(0, viewport.height - size.height * l.scale)),
  };
}
export function move(l: Layout, dx: number, dy: number, width: number, height: number): Layout {
  return {
    ...l,
    x: clamp(l.x + dx / Math.max(1, width), 0, 1),
    y: clamp(l.y + dy / Math.max(1, height), 0, 1),
  };
}

/** The layout fractions that put a frame's top-left corner at `left`/`top`
 * (px from the usable area's origin) for its current size: a frame resized
 * from its bottom-right corner keeps its top-left where it was. */
export function anchorAt(
  l: Layout,
  left: number,
  top: number,
  viewport: { width: number; height: number },
  size: { width: number; height: number },
): Layout {
  const { px: _, ...rest } = l;
  const travelX = viewport.width - size.width * l.scale;
  const travelY = viewport.height - size.height * l.scale;
  return {
    ...rest,
    x: travelX > 0 ? clamp(left / travelX, 0, 1) : 0,
    y: travelY > 0 ? clamp(top / travelY, 0, 1) : 0,
  };
}

/** Where an attached frame (the chat box) goes beside the launcher: flush
 * to its right with their bottoms aligned, and as wide as the space up to
 * the action bar (`width`, unscaled; `null` when no bar is level with it,
 * so the saved width applies). `null` when even `minWidth` does not fit:
 * the frame then keeps its own place. Coordinates are usable-area px (the
 * viewport minus 12 px each side), as `position` and `anchorAt` use. */
export function besideLauncher(
  launcher: { right: number; bottom: number },
  barLeft: number | null,
  height: number,
  scale: number,
  viewportWidth: number,
  minWidth: number,
  gap = 8,
) {
  const left = launcher.right + gap;
  const right = barLeft !== null ? barLeft - gap : viewportWidth - 12;
  if (right - left < minWidth * scale) return null;
  return {
    left: left - 12,
    top: launcher.bottom - height * scale - 12,
    width: barLeft !== null ? (right - left) / scale : null,
  };
}

/** The layout editor's grid (Settings → Layout): drawn while editing, and
 * whether dragged frames snap to it. `size` is the spacing in px. */
export type LayoutGrid = { show: boolean; snap: boolean; size: number };
export const GRID_SIZE = { min: 8, max: 64, step: 4 } as const;
export const DEFAULT_LAYOUT_GRID: LayoutGrid = { show: true, snap: true, size: 32 };

/** Frames sit this far in from the screen's edges (px); the grid's lines
 * start there, so a frame pushed to an edge still sits on a line. */
export const GRID_INSET = 12;

/**
 * Snapping a frame being moved: its top-left corner (viewport px) goes to
 * the nearest grid lines (every `grid` px from {@link GRID_INSET}), and a
 * frame whose centre comes within half a grid step of the screen's centre
 * line (either axis) is centred on it instead, so bars and cast bars line
 * up in the middle. `width`/`height` are its drawn size.
 */
export function snapPoint(
  left: number,
  top: number,
  size: { width: number; height: number },
  grid: number,
  viewport: { width: number; height: number },
) {
  const step = Math.max(1, grid);
  const axis = (start: number, length: number, screen: number) => {
    const middle = screen / 2;
    return Math.abs(start + length / 2 - middle) <= step / 2
      ? middle - length / 2
      : GRID_INSET + Math.round((start - GRID_INSET) / step) * step;
  };
  return {
    left: axis(left, size.width, viewport.width),
    top: axis(top, size.height, viewport.height),
  };
}
