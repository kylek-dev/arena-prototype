// What the infusion lab's page works out by itself: the numbers of one
// infusion in visuals.toml, the camera's reach, and the messages between the
// page and its views. No DOM.

/** The looks' path in the repository. */
export const LOOKS = "assets/data/visuals.toml";

/** What the engine is asked to show (`Wish` in infusion_lab.rs). */
export interface Wish {
  glow: string | null;
  all: boolean;
  weapon: string;
  background: string;
  shade: boolean;
  motion: string;
  speed: number;
  paused: boolean;
  view: [yaw: number, pitch: number, distance: number];
  swings: number;
  steps: number;
  restarts: number;
}

export type ToView = { lab: "set"; wish: Wish; bloom: boolean } | { lab: "looks"; text: string };

export interface Told {
  error?: string;
  source?: string;
  errors?: string[];
  seconds?: number;
  standing?: { wide: number; tall: number; glows: string[] };
  labels?: [glow: string, at: [x: number, y: number]][];
}
export type FromView =
  | { lab: "file"; looks: string }
  | { lab: "started"; renderer: string }
  | { lab: "told"; what: Told };

/** Views come from this computer's own dev servers. */
export const isLocal = (origin: string) => /^http:\/\/(?:127\.0\.0\.1|localhost):\d+$/.test(origin);

/** A number of an infusion: its name (`light.range` in a table, `pulse.1` in
 * a list), its value and where it is written. */
export interface Num {
  key: string;
  value: number;
  from: number;
  to: number;
}

/** Where `[glows.<id>]` begins and ends in `text`. */
function section(text: string, id: string): [number, number] | undefined {
  const head = `[glows.${id}]`;
  const start = text.startsWith(head) ? 0 : text.indexOf(`\n${head}`) + 1;
  if (start === 0 && !text.startsWith(head)) return undefined;
  const next = text.slice(start + head.length).search(/^\[/m);
  return [start, next < 0 ? text.length : start + head.length + next];
}

/** The numbers of the infusion `id`, in the file's order. Those of a list of
 * tables (`shed`) are left to the file. */
export function numbers(text: string, id: string): Num[] {
  const at = section(text, id);
  if (!at) return [];
  const found: Num[] = [];
  // One token at a time: a comment, a string, a name with its `=`, a number or
  // a bracket. `path` holds what is open: a table's name, or a list and how far
  // along it is.
  const token = /#.*|"[^"]*"|([a-z_]+)\s*=\s*|-?\d+(?:\.\d+)?|[{}[\],]/g;
  token.lastIndex = text.indexOf("\n", at[0]);
  const path: { name: string; at?: number }[] = [];
  let name = "";
  for (let match = token.exec(text); match && match.index < at[1]; match = token.exec(text)) {
    const word = match[0];
    const list = path.at(-1);
    if (match[1]) name = match[1];
    else if (word === "{" || word === "[") {
      path.push({ name, at: word === "[" ? 0 : undefined });
      name = "";
    } else if (word === "}" || word === "]") path.pop();
    else if (word === ",") {
      if (list?.at !== undefined) list.at += 1;
    } else if (/^-?\d/.test(word)) {
      // In a list of tables: left to the file.
      if (path.some((open, k) => open.at !== undefined && k < path.length - 1)) continue;
      const names = path.map((open) => open.name);
      found.push({
        key: [...names, list?.at ?? name].join("."),
        value: Number(word),
        from: match.index,
        to: match.index + word.length,
      });
    }
  }
  return found;
}

/** A number's name as the page shows it: the last table it is in, and words
 * for the places of a color or a reach. */
export function label(key: string): string {
  const color = ["red", "green", "blue"];
  return key
    .replace(/^coat\.(?:plasma\.)?/, "")
    .replace(/_color\.(\d)$/, (_, k) => ` ${color[Number(k)]}`)
    .replace(/_reach\.(\d)$/, (_, k) => ` reach ${k === "0" ? "least" : "most"}`)
    .replace(/[_.]/g, " ");
}

/** What is counted: a fraction of one is refused by the engine. */
const COUNTED = /(?:^|\.)(?:cards|arcs|arc_flashes|count|strands)$/;

/** `text` with the number `key` of the infusion `id` set to `value`; the rest,
 * comments too, is as it was. */
export function withNumber(text: string, id: string, key: string, value: number): string {
  const number = numbers(text, id).find((each) => each.key === key);
  if (!number) return text;
  const written = String(Number(value.toFixed(COUNTED.test(key) ? 0 : 5)));
  // The file writes its numbers as decimals.
  const decimal = /\./.test(written) ? written : `${written}.0`;
  const whole = !text.slice(number.from, number.to).includes(".");
  return (
    text.slice(0, number.from) +
    (whole && !written.includes(".") ? written : decimal) +
    text.slice(number.to)
  );
}

/** The infusion's own lines, ready to paste into the file. */
export function lines(text: string, id: string): string {
  const at = section(text, id);
  if (!at) return "";
  // What follows its last line belongs to the next one's comment.
  return `${text
    .slice(...at)
    .replace(/(?:\n(?:#.*)?)+$/, "")
    .trimEnd()}\n`;
}

/** How far a slider of a number goes, and in what steps; `was` is the file's
 * own value. The file check in the engine (`glows.rs`) has the last word. */
export function range(id: string, key: string, was: number): [min: number, max: number, step: number] {
  // A bolt of Thunder Vein is 24 cards, a moon one: never a part of one.
  if (key === "coat.cards") return id === "glow-thunder-vein" ? [0, 240, 24] : [0, Math.max(was, 3), 1];
  const [min, max] = reach(key, was);
  return [min, max, COUNTED.test(key) ? 1 : (max - min) / 400];
}

function reach(key: string, was: number): [min: number, max: number] {
  if (/^coat\.plasma\.[a-z]+_color\.\d$/.test(key)) return [0, 3];
  if (/^coat\.extra\.\d$/.test(key)) return [Math.min(0, was * 10), Math.min(20, Math.max(2, was * 10))];
  const known: Record<string, [number, number]> = {
    halo_width: [0.08, 0.3],
    drift: [-4, 4],
    pattern_scale: [0.1, 4],
    pattern_speed: [0, 4],
    "light.range": [0.2, 6],
    "light.brightness": [0, 0.05],
    "light.flicker_rate": [0, 30],
    "pulse.1": [0, 8],
    "coat.light": [0, 10],
    "coat.edge": [0, 10],
    "coat.relief": [0, 10],
    "coat.depth": [0, 10],
    "coat.fringe": [0, 10],
    "coat.air": [0, 10],
    "coat.reach": [0, 4],
    "coat.tall": [0.05, 3],
    "coat.long": [0.5, 16],
    "coat.open": [0, 1.5],
    "coat.from": [0, 0.9],
    "coat.plasma.core_hdr_intensity": [0, 40],
    "coat.plasma.scroll_speed": [0, 20],
    "coat.plasma.arc_thickness": [0.0002, 0.03],
    "coat.plasma.blade_envelope_radius": [0.005, 0.3],
    "coat.coil.strands": [1, 4],
    "coat.plasma.arcs": [0, 24],
    "coat.plasma.arc_reach.0": [0, 2],
    "coat.plasma.arc_reach.1": [0, 2],
    "coat.plasma.arc_flashes": [1, 12],
    "coat.plasma.arc_flash_seconds": [0.02, 2],
    "coat.plasma.arc_gap_seconds": [0, 2],
    "coat.plasma.arc_rest_seconds": [0, 10],
    "coat.plasma.arc_rest_random": [0, 1],
    "coat.plasma.arc_together": [0, 1],
    "coat.plasma.arc_snap": [0, 60],
    "coat.plasma.arc_jagged": [0, 4],
    "coat.plasma.arc_branches": [0, 4],
    "coat.plasma.glow_softness": [0, 1],
    "coat.plasma.glow_brightness": [0, 10],
  };
  const share =
    /^(?:veil|grime|rag|cover|torn|dark|pulse\.0|light\.flicker|light\.at|(?:studs|orbit)\.(?:from|to|lean)|lean\.by|strike\.chance)$/;
  if (known[key]) return known[key];
  if (share.test(key)) return [0, 1];
  const most = Math.max(1, Math.abs(was) * 3);
  return [was < 0 ? -most : 0, most];
}

/** The game camera's farthest usual place: its distance (m) and height
 * (radians), as `Orbit::default` in the client. */
export const GAME_VIEW = { distance: 13, pitch: 0.65 };
export const NEAREST = 0.12;
export const FARTHEST = 20;

/** How far off a picture `wide` by `tall` metres just fits a view `aspect`
 * times as wide as it is high, at the game's field of view. */
export function fit(wide: number, tall: number, aspect: number): number {
  const high = (2 * 9) / 16; // twice the tangent of half the angle up and down
  return Math.max(tall / high, wide / (high * aspect)) * 1.3;
}

/** The view after a drag of `dx`, `dy` pixels or a turn of the wheel. */
export function turned(view: Wish["view"], dx: number, dy: number, wheel = 0): Wish["view"] {
  const clamp = (x: number, low: number, high: number) => Math.min(high, Math.max(low, x));
  return [
    view[0] - dx * 0.008,
    clamp(view[1] + dy * 0.008, -1.45, 1.45),
    clamp(view[2] * Math.exp(wheel * 0.0012), NEAREST, FARTHEST),
  ];
}
