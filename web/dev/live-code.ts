// The page's side of Rust code taken while the game runs (ADR 0216): loads the
// engine scripts/live-code.sh builds, hands it each patch between two frames,
// and says in live data's corner what became of a saved change. Only Vite's
// dev server has this module; `?live=0` leaves it off.
import { fault, say } from "./live-data";

type Reason = { file: string; line: number; what: string; why: string };
type Fault = { file?: string; line?: number; message: string };
type State = {
  engine: string;
  status: "building" | "ready" | "failed";
  base: string;
  seq: number;
  version: number;
  table?: Table;
};
/** The new place of each function, by the one it has in the engine as built. */
type Table = { lib: string; map: Record<string, number> };
type Patch = {
  kind: "patch";
  base: string;
  version: number;
  table: Table;
  files: string[];
  reasons: Reason[];
  stale: boolean;
  rules: boolean;
  ago: number;
};
type Event =
  | Patch
  | { kind: "compiling"; files: string[]; ago: number }
  | { kind: "same"; files: string[] }
  | { kind: "failed"; errors: Fault[]; whole?: boolean }
  | { kind: "building"; why?: string }
  | { kind: "built"; base: string };
type Engine = {
  live_code_ready(): void;
  live_code_patch(table: string): void;
  live_code_run(): void;
};

const at = (path: string) => new URL(`__live-code/${path}`, document.baseURI);
const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
const short = (files: string[]) => {
  const names = files.map((file) => file.replace(/^crates\/(?:arena-client\/src\/)?/, ""));
  return names.length > 3 ? `${names.slice(0, 2).join(", ")} and ${names.length - 2} more` : names.join(", ");
};

/** The patch in place: "" is the engine as it was built. */
let running = "";
/** The patches taken so far, and where in the table of functions each lies. */
const older: { version: number; at: number }[] = [];
let placed = 0;
let lastTaken = "";
let stopped = false;
let taken = () => {};

/** What a patch imports and the running game no longer has: code of
 * wasm-bindgen that the game calls in other ways. */
function standIns() {
  const real = WebAssembly.instantiate as (...all: unknown[]) => Promise<unknown>;
  const mine = (source: unknown, imports?: Record<string, Record<string, unknown>>) => {
    if (source instanceof WebAssembly.Module && imports?.env) {
      const { __table_base: base } = imports.env;
      if (base instanceof WebAssembly.Global) placed = base.value;
      for (const { module, name, kind } of WebAssembly.Module.imports(source)) {
        const from = (imports[module] ??= {});
        if (kind === "function" && !(name in from)) {
          from[name] = () => {
            throw new Error(`The running game has no ${name}`);
          };
        }
      }
    }
    return real(source, imports);
  };
  WebAssembly.instantiate = mine as typeof WebAssembly.instantiate;
}

async function put(engine: Engine, version: number, table: Table) {
  const lib = at(table.lib.slice(1)).href;
  // The engine stops for good if it cannot fetch it.
  const response = await fetch(lib);
  if (!response.ok) throw new Error(`the patch is gone (${response.status})`);
  await response.arrayBuffer();
  const map = { ...table.map };
  if (older.length) {
    // What a patch made (a system, since the page was loaded) knows its
    // functions by their places in that patch.
    const query = new URLSearchParams({ version: `${version}`, of: `${older.map((each) => each.version)}` });
    const places: Record<string, [number, number][]> = await (await fetch(`${at("older")}?${query}`)).json();
    for (const each of older) for (const [was, is] of places[each.version] ?? []) map[each.at + was] = is;
  }
  await new Promise<void>((resolve, reject) => {
    const late = setTimeout(() => reject(new Error("the patch was not taken")), 20000);
    taken = () => {
      clearTimeout(late);
      resolve();
    };
    engine.live_code_patch(JSON.stringify({ ...table, map, lib }));
  });
  running = table.lib;
  older.push({ version, at: placed });
}

/** The newest patch not yet taken; those before it are in it. */
let next: { patch: Patch; since: number } | undefined;
let busy = false;

async function take(engine: Engine) {
  if (busy) return;
  busy = true;
  while (next) {
    // One a frame at most: Bevy hears of a patch at the frame's end, and has
    // room for one. A hidden page has no frames, and takes the last on return.
    await frame();
    await frame();
    const { patch, since } = next;
    next = undefined;
    if (patch.table.lib === running) continue;
    const what = short(patch.files);
    try {
      await put(engine, patch.version, patch.table);
    } catch (error) {
      fault("code", `${what}: ${error instanceof Error ? error.message : error}. Reload the page.`);
      continue;
    }
    lastTaken = what;
    for (let k = 0; k < 3; k++) await frame();
    if (stopped) break;
    const seconds = ((performance.now() - since) / 1000).toFixed(1);
    console.info(`Live code: ${what} after ${seconds} s`);
    const rules = patch.rules ? "\nIt is part of the rules: the world server needs a build" : "";
    say(`${what}: running ${seconds} s after it was saved${rules}`, patch.rules);
  }
  busy = false;
}

function heard(event: Event, engine?: Engine) {
  const reload = engine ? "reload the page to take it" : "reload the page to use it";
  if (event.kind === "compiling") {
    fault("code");
    say(`${short(event.files)}: compiling`, true);
  } else if (event.kind === "same") say(`${short(event.files)}: nothing in it changes the game`);
  else if (event.kind === "failed") {
    const [{ file, line, message }] = event.errors;
    const more = event.errors.length > 1 ? `\nand ${event.errors.length - 1} more` : "";
    const where = file ? `${file}:${line}\n` : "";
    console.warn(`Live code: ${where}${message}`);
    fault("code", `${where}${message}${more}`);
  } else if (event.kind === "building") {
    fault("code");
    say(`Live code: building the game${event.why ? ` anew, because ${event.why}` : ""}`, true);
  } else if (event.kind === "built") say(`Live code: the game is built, ${reload}`, true);
  else if (engine && (event.stale || stopped)) say(`${short(event.files)}: ${reload}`, true);
  else if (engine && event.reasons.length) {
    next = undefined;
    const [{ file, line, what, why }] = event.reasons;
    const more = event.reasons.length > 1 ? `\nand ${event.reasons.length - 1} more` : "";
    console.info(`Live code: ${file}:${line} needs a reload: ${what}, ${why}`);
    say(`${short(event.files)}: ${reload}\n${file}:${line} \`${what}\`: ${why}${more}`, true);
  } else if (engine) {
    next = { patch: event, since: performance.now() - event.ago };
    void take(engine);
  }
}

/** Hears from the daemon for as long as the page is open. */
async function listen(state: State, engine?: Engine) {
  let { seq } = state;
  for (;;) {
    try {
      const query = new URLSearchParams({ after: `${seq}`, base: state.base, from: `${state.version}` });
      const answer = await fetch(`${at("next")}?${query}`);
      if (!answer.ok) throw new Error(`${answer.status}`);
      const news: { seq: number; events: Event[] } = await answer.json();
      seq = news.seq;
      for (const event of news.events) heard(event, engine);
    } catch {
      // Stopped, or started anew.
      await new Promise((resolve) => setTimeout(resolve, 2000));
    }
  }
}

/** The engine that takes patches, if one is there for this renderer. */
export async function engine(renderer: string) {
  if (new URLSearchParams(location.search).get("live") === "0") return;
  const answer = await fetch(at("state")).catch(() => undefined);
  if (!answer?.ok) return;
  const state: State = await answer.json();
  if (state.engine !== renderer) {
    return say(`Live code has the ${state.engine} engine; this page uses ${renderer}`, true);
  }
  if (state.status !== "ready") {
    void listen({ ...state, seq: state.seq - 1 });
    return;
  }
  return {
    module: at("wasm/arena-live-code.js").href,
    wasm: at("wasm/arena-live-code_bg.wasm"),
    async start(game: Engine) {
      standIns();
      Object.assign(globalThis, { liveCode: { taken: () => taken() } });
      addEventListener("error", ({ error }) => {
        if (!(error instanceof WebAssembly.RuntimeError)) return;
        stopped = true;
        fault("", `The game stopped${lastTaken ? `. Last change: ${lastTaken}` : ""}. Reload the page.`);
      });
      game.live_code_ready();
      // Before the game starts anything can change: nothing is in memory yet.
      if (state.table) await put(game, state.version, state.table);
      game.live_code_run();
      void listen(state, game);
    },
  };
}
