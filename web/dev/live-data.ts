// The game page's side of data files taken as they are saved (ADR 0210): it
// gives the engine (crates/arena-client/src/live.rs) each file as it is now
// and as it is saved, and says in a corner what became of it. Only Vite's
// dev server has this module; `?live=0` leaves it off.
import { type LightingValues, lightingControls } from "../src/domain/lighting";
import { lighting } from "../src/state/lighting";
import { hearShaderFaults } from "./shader-faults";

const LIGHTING = "assets/lighting.json";
type Told = { source?: string; errors?: string[]; reload?: boolean; error?: string };

const files = new Map<string, string>();
const waiting: string[] = [];
/** When each file being taken in was saved, on this page's clock (ms). */
const saved = new Map<string, number>();
/** What is wrong, by file ("" for what is no file's). */
const wrong = new Map<string, string>();
let note = "";
let asked = false;

const box = document.createElement("pre");
box.id = "live-data";
box.style.cssText =
  "position:fixed;left:8px;bottom:8px;z-index:99999;max-width:60vw;max-height:40vh;overflow:hidden;" +
  "margin:0;padding:6px 8px;background:#000c;color:#ddd;font:12px/1.4 monospace;" +
  "white-space:pre-wrap;pointer-events:none";

function show() {
  const faults = [...wrong].map(([file, why]) =>
    file ? `${file} is not taken:\n${why}` : why,
  );
  box.textContent = [...faults, note].filter(Boolean).join("\n\n");
  box.hidden = box.textContent === "";
  box.style.color = wrong.size ? "#f99" : "#ddd";
  if (!box.isConnected) document.body.append(box);
}

let clearing = 0;
export function say(text: string, stay = false) {
  note = text;
  clearTimeout(clearing);
  if (!stay) clearing = window.setTimeout(() => say("", true), 4000);
  show();
}

/** Something wrong that stays until it is put right (`why` undefined). */
export function fault(what: string, why?: string) {
  if (why === undefined) wrong.delete(what);
  else wrong.set(what, why);
  if (why !== undefined) note = "";
  show();
}

function send(path: string, text: string) {
  files.set(path, text);
  waiting.push(JSON.stringify({ source: { path, text } }));
}

function told({ source, errors = [], reload, error }: Told) {
  if (error) {
    wrong.set("", error);
    setTimeout(() => {
      wrong.delete("");
      show();
    }, 10000);
    return show();
  }
  if (!source) return;
  const at = saved.get(source);
  if (errors.length) {
    wrong.set(source, errors.join("\n"));
    note = "";
    console.warn(`Live data: ${source} is not taken: ${errors.join("\n")}`);
    return show();
  }
  wrong.delete(source);
  if (at === undefined) return show();
  saved.delete(source);
  if (reload) return say(`${source}: reload the page to see it`, true);
  if (source === LIGHTING) {
    const preset = JSON.parse(files.get(source) ?? "{}");
    lighting.set(
      Object.fromEntries(lightingControls.map(({ key }) => [key, preset[key]])) as LightingValues,
    );
  }
  // In the next picture but one it is on the screen.
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      // WebGPU may have refused a shader since.
      if (wrong.has(source)) return;
      const seconds = (performance.now() - at) / 1000;
      console.info(`Live data: ${source} after ${seconds.toFixed(2)} s`);
      say(`${source}: shown ${seconds.toFixed(2)} s after it was saved`);
    }),
  );
}

/** Before the engine starts: it reads its data as it does. */
export async function begin() {
  if (new URLSearchParams(location.search).get("live") === "0") return;
  const now: Record<string, string> = await (await fetch("/__live-data/files")).json();
  for (const [path, text] of Object.entries(now)) {
    files.set(path, text);
    // Shaders are taken in once the engine has its own; it knows which differ.
    if (path.endsWith(".wesl")) send(path, text);
  }
  Object.assign(globalThis, {
    liveData: {
      file: (path: string) => {
        asked = true;
        return files.get(path);
      },
      take: () => waiting.shift(),
      tell: (json: string) => told(JSON.parse(json)),
    },
  });
  hearShaderFaults((fault) => told({ error: fault }));
  import.meta.hot?.on(
    "live-data:saved",
    (what: { source?: string; needs?: string; build?: string; text?: string; ago: number }) => {
      if (what.needs) return say(`${what.needs} needs a build of ${what.build}`, true);
      if (what.source === undefined || what.text === undefined) return;
      if (!asked) return say("This engine was built without `live-data`: build it to see the change", true);
      saved.set(what.source, performance.now() - what.ago);
      send(what.source, what.text);
    },
  );
}
