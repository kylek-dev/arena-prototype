// What the infusion lab's page works out by itself: the numbers of one
// infusion in the looks, the camera's reach, and the messages between the
// page and its views. No DOM.

/** The looks' folder in the repository; the dev server sends all its files as
 * one text, each under a line with its path (ADR 0213). */
export const LOOKS = "assets/data/visuals";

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

/** Where a look's numbers stand: an infusion, or what one sheds. */
export type Table = "glows" | "emitters";

/** One value of a look: its name (`light.range` in a table, `pulse.1` in a
 * list), and where it is written. */
interface Item<T = number | string | boolean> {
  key: string;
  value: T;
  from: number;
  to: number;
  /** In a list of tables (`shed`): left to the file. */
  deep: boolean;
}
export type Num = Item<number>;

/** Where `[<table>.<id>]` begins and ends in `text`. */
function section(text: string, id: string, table: Table): [number, number] | undefined {
  const head = `[${table}.${id}]`;
  const start = text.startsWith(head) ? 0 : text.indexOf(`\n${head}`) + 1;
  if (start === 0 && !text.startsWith(head)) return undefined;
  const next = text.indexOf("\n[", start + head.length);
  return [start, next < 0 ? text.length : next + 1];
}

/** All values of a look, in the file's order. */
function items(text: string, id: string, table: Table): Item[] {
  const at = section(text, id, table);
  if (!at) return [];
  const found: Item[] = [];
  // One token at a time: a comment, a string, a name with its `=`, a number,
  // a yes or no, or a bracket. `path` holds what is open: a table's name, or a
  // list and how far along it is.
  const token = /#.*|"[^"]*"|([a-z_]+)\s*=\s*|-?\d+(?:\.\d+)?|\b(?:true|false)\b|[{}[\],]/g;
  token.lastIndex = text.indexOf("\n", at[0]);
  const path: { name: string; at?: number }[] = [];
  let name = "";
  for (let match = token.exec(text); match && match.index < at[1]; match = token.exec(text)) {
    const word = match[0];
    const list = path.at(-1);
    if (word.startsWith("#")) continue;
    if (match[1]) name = match[1];
    else if (word === "{" || word === "[") {
      path.push({ name, at: word === "[" ? 0 : undefined });
      name = "";
    } else if (word === "}" || word === "]") path.pop();
    else if (word === ",") {
      if (list?.at !== undefined) list.at += 1;
    } else {
      const names = path.flatMap((open) => [open.name, open.at]);
      if (list?.at === undefined) names.push(name);
      found.push({
        key: names.filter((each) => each !== undefined && each !== "").join("."),
        value: word.startsWith('"') ? word.slice(1, -1) : /^[tf]/.test(word) ? word === "true" : +word,
        from: match.index,
        to: match.index + word.length,
        deep: path.some((open, k) => open.at !== undefined && k < path.length - 1),
      });
      // What opens next in a list has no name of its own.
      name = "";
    }
  }
  return found;
}

/** The numbers of a look. Those of a list of tables are left to the file. */
export const numbers = (text: string, id: string, table: Table = "glows"): Num[] =>
  items(text, id, table).filter(
    (each): each is Num => typeof each.value === "number" && !each.deep,
  );

const COLOR = /^(?:tint\.\w+|lean\.toward|color\.\d|hot)$/;

/** The colors of a look: swatches of the palette, or `core`, `glow` and
 * `accent` of the infusion that sheds it. */
export const colors = (text: string, id: string, table: Table = "glows"): Item<string>[] =>
  items(text, id, table).filter(
    (each): each is Item<string> => typeof each.value === "string" && COLOR.test(each.key),
  );

/** What an infusion lets go into the air, or draws behind a swing. */
export interface Layer {
  id: string;
  trail: boolean;
  /** `Smoke`, `Sparks`...: what its picture shows. */
  what: string;
  name: string;
}

export function layers(text: string, id: string): Layer[] {
  return items(text, id, "glows")
    .filter(({ key }) => /^(?:shed\.\d+|trail)\.emit\.\d+$/.test(key))
    .map(({ key, value }) => {
      const its = String(value);
      const sprite = items(text, its, "emitters").find((each) => each.key === "sprite");
      const trail = key.startsWith("trail");
      return {
        id: its,
        trail,
        what: trail ? "Trail" : pictured(String(sprite?.value)),
        name: its.replace(/^gw-/, "").replaceAll("-", " "),
      };
    });
}

function pictured(sprite: string): string {
  if (/fog|billow|smoke|dust-roll|fume|thunderhead/.test(sprite)) return "Smoke";
  if (sprite === "spark-streak") return "Sparks";
  return sprite.replace(/^./, (first) => first.toUpperCase()).replaceAll("-", " ");
}

/** Numbers of an infusion that draw nothing since its blade is painted
 * (`coat`): they are the older glow's, and only `coat`-less ones read them. */
const OLD =
  /^(?:body|edge|rim|veil|heart|grime|halo|halo_width|rag|cover|torn|pulse\.\d|dark|drift|flow|pattern_scale|pattern_speed|air\..*|coat\.from|coat\.open)$/;

/** What each place of `coat.extra` is, where the infusion's shaders read it. */
const EXTRA: Record<string, (string | undefined)[]> = {
  "glow-thunder-vein": ["bolt reach, least", "bolt reach, most", "bolts per second"],
  "glow-ember-temper": ["burning edge", "flame speed"],
  "glow-hollow-star": ["gap width"],
  "glow-pale-procession": ["seconds per walk", "walkers"],
  "glow-rime-whisper": ["frosted side"],
  "glow-scrivened-steel": ["seconds per sign", "signs per round", "cooling time"],
  "glow-starless-maw": ["hole place", "hole size"],
  "glow-vigil-dawn": ["seconds per swell"],
  "glow-wandering-moons": ["seconds per orbit", "orbit width", "moon distance", "moon size"],
  "glow-whetstone-gleam": ["seconds per gleam"],
};

/** The same for `carved.extra`: the infusion set into a hammer's carving. */
const CARVED: Record<string, string[]> = {
  "glow-ember-temper": ["cracks reach", "melt speed", "soot"],
  "glow-hoarfrost-creep": ["frost reach", "frozen cracks", "cold steel"],
  "glow-thunder-vein": ["current reach", "current speed", "dark steel"],
};

const carved = (id: string) => CARVED[id] ?? ["cracks reach", "speed", "how much steel changes"];

/** Those whose carving stands up from the steel. */
const RAISED = /cinder|crimson|geode|hoarfrost|rime/;

/** Whether a number of the infusion `id` changes the picture. */
export function shows(text: string, id: string, key: string): boolean {
  const all = numbers(text, id);
  if (!all.some((each) => each.key.startsWith("coat."))) return true;
  const extra = /^(coat|carved)\.extra\.(\d)$/.exec(key);
  if (extra) return (extra[1] === "coat" ? EXTRA : { [id]: carved(id) })[id]?.[Number(extra[2])] !== undefined;
  const air = /^carved\.air\.extra\.(\d)$/.exec(key);
  if (air) return EXTRA[id]?.[Number(air[1])] !== undefined;
  if (key === "carved.depth" || (key === "carved.relief" && !RAISED.test(id))) return false;
  if (/^coat\.(?:reach|tall|long)$/.test(key))
    return all.some((each) => each.key === "coat.fringe" && each.value > 0);
  return !OLD.test(key) || /^coat\./.test(key);
}

export type Tab = "Blade" | "Air" | "Smoke" | "Trail and light";
export const TABS: Tab[] = ["Blade", "Air", "Smoke", "Trail and light"];

/** Under which tab a number of an infusion is found. */
export function tab(key: string): Tab {
  if (/^(?:trail|light)\./.test(key)) return "Trail and light";
  if (/^coat\.(?:light|edge|relief|depth)$/.test(key)) return "Blade";
  return /^(?:coat|studs|orbit|bands|strike|air)\b/.test(key) ? "Air" : "Blade";
}

const WORDS: Record<string, string> = {
  "coat.light": "inner light",
  "coat.edge": "edge light",
  "coat.relief": "surface relief",
  "coat.depth": "depth",
  "coat.fringe": "edge glow",
  "coat.reach": "edge glow width",
  "coat.tall": "edge glow height",
  "coat.long": "edge glow stretch",
  "coat.cards": "bolts or pictures",
  "coat.air": "brightness",
  "tint.core": "hot",
  "tint.glow": "main",
  "tint.accent": "dark",
  "lean.toward": "mixed with",
  "lean.by": "how much is mixed in",
  "light.at": "light place",
  "trail.speed": "swing speed needed (m/s)",
  hot: "highlights",
  rate: "amount",
  "life.0": "lasts, least (s)",
  "life.1": "lasts, most (s)",
  "speed.0": "speed, least",
  "speed.1": "speed, most",
  "spin.0": "spin, least",
  "spin.1": "spin, most",
  gravity: "falls (below 0 rises)",
  drag: "slows down",
  cone: "spread (degrees)",
  radius: "starts off the blade (m)",
  size_jitter: "sizes differ",
  nearer: "in front of the blade",
  wash: "light inside",
  dissolve: "torn",
};
const CARVING: Record<string, string> = {
  "carved.light": "inner light",
  "carved.edge": "light beside it",
  "carved.relief": "surface relief",
  "carved.air.cards": "bolts or moons",
  "carved.air.light": "brightness of bolts or moons",
};
const OVER = [["", ""], ["", "start", "end"], ["", "start", "middle", "end"]];

/** A value's name as the page shows it; `count` is how many its list has. */
export function label(key: string, count = 1, id = ""): string {
  if (key.startsWith("carved.")) {
    const own = /^carved\.extra\.(\d)$/.exec(key);
    const air = /^carved\.air\.extra\.(\d)$/.exec(key);
    const word = own ? carved(id)[Number(own[1])] : air ? EXTRA[id]?.[Number(air[1])] : CARVING[key];
    return `in a carving: ${word ?? key.slice(7).replace(/[_.]/g, " ")}`;
  }
  const extra = /^coat\.extra\.(\d)$/.exec(key);
  const known = WORDS[key] ?? (extra && EXTRA[id]?.[Number(extra[1])]);
  if (known) return known;
  // Over a life: at its start, its end and between.
  const curve = /^(color|size|alpha|brightness|dissolve)\.(\d)$/.exec(key);
  if (curve) {
    const when = OVER[count - 1]?.[Number(curve[2]) + 1] ?? ["start", "early", "late", "end"][Number(curve[2])];
    const what = curve[1] === "alpha" ? "thickness" : (WORDS[curve[1]] ?? curve[1]);
    return when && count > 1 ? `${what}, ${when}` : what;
  }
  const color = ["red", "green", "blue"];
  return key
    .replace(/^coat\.(?:plasma\.)?/, "")
    .replace(/_color\.(\d)$/, (_, k) => ` ${color[Number(k)]}`)
    .replace(/_reach\.(\d)$/, (_, k) => ` reach, ${k === "0" ? "least" : "most"}`)
    .replace(/[_.]/g, " ");
}

/** What is counted: a fraction of one is refused by the engine. */
const COUNTED = /(?:^|\.)(?:cards|arcs|arc_flashes|count|strands)$/;

function written(was: string, key: string, value: number | string): string {
  if (typeof value === "string") return `"${value}"`;
  const short = String(Number(value.toFixed(COUNTED.test(key) ? 0 : 5)));
  // The file writes its numbers as decimals.
  return short.includes(".") || !was.includes(".") ? short : `${short}.0`;
}

/** `text` with values of a look changed: `to` says what each becomes, or
 * nothing. The rest, comments too, is as it was. */
export function rewrite(
  text: string,
  id: string,
  table: Table,
  to: (key: string, value: number | string) => number | string | undefined,
): string {
  let made = "";
  let done = 0;
  for (const { key, value, from, to: end, deep } of items(text, id, table)) {
    if (deep || typeof value === "boolean") continue;
    const next = to(key, value);
    if (next === undefined || next === value) continue;
    made += text.slice(done, from) + written(text.slice(from, end), key, next);
    done = end;
  }
  return done ? made + text.slice(done) : text;
}

/** `text` with the value `key` of a look set to `value`. */
export const withValue = (
  text: string,
  id: string,
  key: string,
  value: number | string,
  table: Table = "glows",
) => rewrite(text, id, table, (each) => (each === key ? value : undefined));

/** What is laid over all smoke of an infusion at once, on top of each layer's
 * own numbers: 1 leaves them. */
export const ALL_SMOKE = {
  amount: /^rate$/,
  size: /^size\.\d$/,
  thickness: /^alpha\.\d$/,
  brightness: /^brightness\.\d$/,
  "lasting time": /^life\.\d$/,
  speed: /^speed\.\d$/,
};
export type Smoke = Partial<Record<keyof typeof ALL_SMOKE, number>>;

/** `text` with `smoke` laid over the infusion's smoke, and the layers in `off`
 * all but gone (an emitter without a rate is refused). */
export function withSmoke(text: string, id: string, smoke: Smoke, off: readonly string[]): string {
  const times = Object.entries(smoke) as [keyof typeof ALL_SMOKE, number][];
  let made = text;
  for (const layer of layers(text, id)) {
    const hidden = off.includes(layer.id);
    if (!hidden && (layer.what !== "Smoke" || !times.length)) continue;
    made = rewrite(made, layer.id, "emitters", (key, value) => {
      if (typeof value !== "number") return undefined;
      if (hidden && key === "rate") return 0.001;
      if (layer.what !== "Smoke") return undefined;
      const by = times.find(([name]) => ALL_SMOKE[name].test(key))?.[1];
      if (by === undefined) return undefined;
      const [min, max] = LIMITS[key.replace(/\.\d$/, "")] ?? [0, 12];
      return Math.min(max, Math.max(min, value * by));
    });
  }
  return made;
}

/** The infusion's own lines, ready to paste into the file. */
export function lines(text: string, id: string, table: Table = "glows"): string {
  const at = section(text, id, table);
  if (!at) return "";
  // What follows its last line belongs to the next one's comment.
  return `${text
    .slice(...at)
    .replace(/(?:\n(?:#.*)?)+$/, "")
    .trimEnd()}\n`;
}

/** The infusion as it is now, and each of its layers that is not as in `file`. */
export const copied = (file: string, text: string, id: string) =>
  [
    lines(text, id),
    ...layers(text, id)
      .filter((each) => lines(text, each.id, "emitters") !== lines(file, each.id, "emitters"))
      .map((each) => lines(text, each.id, "emitters")),
  ].join("\n");

/** What the engine takes of an emitter (`fx_data.rs`), where a slider or
 * `withSmoke` could go past it. */
const LIMITS: Record<string, [number, number]> = {
  rate: [0.001, 400],
  alpha: [0, 1],
  brightness: [0, 16],
  life: [0.02, 5],
  speed: [0, 200],
  size: [0, 12],
};

/** `range` for what an infusion sheds. */
export function layerRange(key: string, was: number): [min: number, max: number, step: number] {
  const known: Record<string, [number, number]> = {
    rate: [0.1, Math.max(40, was * 3)],
    life: [0.02, Math.max(3, was)],
    speed: [0, Math.max(1, was * 4)],
    spin: [-10, 10],
    gravity: [-Math.max(1, Math.abs(was) * 3), Math.max(1, Math.abs(was) * 3)],
    drag: [0, 10],
    size: [0, Math.max(was * 4, 0.02)],
    brightness: [0, was > 8 ? 16 : 8],
    cone: [0, 180],
    radius: [0, 0.5],
    nearer: [-0.2, 0.3],
    offset: [-1, 1],
    noise_scale: [0.05, 16],
    uv_metres: [0.05, 5],
    streaks: [0.25, 4],
    stretch: [0, 0.1],
    edge: [0, 8],
  };
  const [min, max] = known[key.replace(/\.\d$/, "")] ?? [0, 1];
  return [min, max, (max - min) / 400];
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
