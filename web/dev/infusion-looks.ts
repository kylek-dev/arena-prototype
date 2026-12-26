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

const NUMBER = /-?\d+(?:\.\d+)?/y;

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
  let line = at[0];
  for (const row of text.slice(...at).split("\n")) {
    const head = row.match(/^([a-z_]+)\s*=\s*/);
    if (head) {
      const [start, key] = [head[0].length, head[1]];
      const read = (name: string, offset: number) => {
        NUMBER.lastIndex = offset;
        const match = NUMBER.exec(row);
        if (match)
          found.push({
            key: name,
            value: Number(match[0]),
            from: line + offset,
            to: line + offset + match[0].length,
          });
      };
      if (row[start] === "{") {
        for (const field of row.slice(start).matchAll(/([a-z_]+)\s*=\s*(?=-?\d)/g))
          read(`${key}.${field[1]}`, start + field.index + field[0].length);
      } else if (/^\[\s*-?\d/.test(row.slice(start))) {
        const list = row.slice(start, row.indexOf("]"));
        [...list.matchAll(/-?\d+(?:\.\d+)?/g)].forEach((item, k) => {
          read(`${key}.${k}`, start + item.index);
        });
      } else read(key, start);
    }
    line += row.length + 1;
  }
  return found;
}

/** `text` with the number `key` of the infusion `id` set to `value`; the rest,
 * comments too, is as it was. */
export function withNumber(text: string, id: string, key: string, value: number): string {
  const number = numbers(text, id).find((each) => each.key === key);
  if (!number) return text;
  const written = String(Number(value.toFixed(4)));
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

/** How far a slider of a number goes; `was` is the file's own value. The file
 * check in the engine has the last word. */
export function range(key: string, was: number): [min: number, max: number] {
  const known: Record<string, [number, number]> = {
    halo_width: [0.08, 0.3],
    drift: [-4, 4],
    pattern_scale: [0.1, 4],
    pattern_speed: [0, 4],
    "light.range": [0.2, 6],
    "light.brightness": [0, 0.05],
    "light.flicker_rate": [0, 30],
    "pulse.1": [0, 8],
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
