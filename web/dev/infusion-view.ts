// One picture of the infusion lab: the engine alone, in a frame of
// infusions.html (ADR 0206). It passes the lab page's wishes to the engine
// (crates/arena-client/src/infusion_lab/page.rs) and what the engine tells
// back, and sends it each source and picture its own dev server sees saved.
import { ENGINE_MODULE, ENGINE_WASM, chooseRenderer, type GpuProbe } from "../src/domain/renderer";
import { LOOKS, type FromView, type ToView, isLocal } from "./infusion-looks";

const waiting: string[] = [];
const send = (message: object) => waiting.push(JSON.stringify(message));
const post = (message: FromView) => parent.postMessage(message, "*");
/** When each file being taken in was saved, on this page's clock (ms). */
const saved = new Map<string, number>();
let bloom = true;

Object.assign(globalThis, {
  infusionLab: {
    take: () => waiting.shift(),
    tell: (json: string) => {
      const what = JSON.parse(json);
      // At once: what is told of a file later must not come before it.
      post({ lab: "told", what });
      const at = saved.get(what.source);
      if (at === undefined) return;
      saved.delete(what.source);
      if (what.errors?.length) return;
      // In the next picture but one it is on the screen.
      requestAnimationFrame(() =>
        requestAnimationFrame(() =>
          post({ lab: "told", what: { seconds: (performance.now() - at) / 1000 } }),
        ),
      );
    },
  },
  // The parts of the game page's shell that the lab's engine reads: the
  // default graphics, and bloom as asked.
  arenaShell: {
    readGraphics: () => [4, 0, bloom ? 1 : 0, 1, 3, 3, 1],
    readLighting: () => [],
  },
});

addEventListener("message", (event: MessageEvent<ToView>) => {
  if (event.source !== parent || !isLocal(event.origin)) return;
  const message = event.data;
  if (message.lab === "set") {
    bloom = message.bloom;
    send({ set: message.wish });
  } else if (message.lab === "looks") {
    send({ source: { path: LOOKS, text: message.text } });
  }
});

const fail = (error: unknown) => post({ lab: "told", what: { error: String(error) } });
addEventListener("error", (event) => fail(event.message));
// The engine's own faults, a panic above all, come this way.
const { error } = console;
console.error = (...what) => {
  error(...what);
  fail(String(what[0]).slice(0, 2000));
};
addEventListener("unhandledrejection", (event) => fail(event.reason));

// WebGPU says what is wrong with a shader only when asked.
const heard = new Set<string>();
const device = typeof GPUDevice === "undefined" ? undefined : GPUDevice.prototype;
if (device) {
  const make = device.createShaderModule;
  device.createShaderModule = function (from) {
    const module = make.call(this, from);
    module.getCompilationInfo().then(({ messages }) => {
      for (const { type, message, lineNum } of messages) {
        const text = `${message}\n${from.code.split("\n")[lineNum - 1]?.trim() ?? ""}`;
        if (type !== "error" || heard.has(text)) continue;
        heard.add(text);
        setTimeout(() => heard.delete(text), 1000);
        fail(text);
      }
    });
    return module;
  };
}

import.meta.hot?.on(
  "infusion-lab:saved",
  (what: { source?: string; asset?: string; text?: string; ago: number }) => {
    const at = performance.now() - what.ago;
    if (what.source !== undefined) {
      saved.set(what.source, at);
      send({ source: { path: what.source, text: what.text } });
      if (what.source === LOOKS) post({ lab: "file", looks: what.text ?? "" });
    } else if (what.asset !== undefined) {
      saved.set(what.asset, at);
      send({ asset: what.asset });
    }
  },
);

async function start() {
  // As the files are now: they may be newer than the build.
  const sources: Record<string, string> = await (await fetch("/__infusion-lab/sources")).json();
  // Shaders only once the engine has read its own: read later, those would
  // take the edited ones' place.
  const shaders = Object.entries(sources).filter(([path]) => path !== LOOKS);
  send({ source: { path: LOOKS, text: sources[LOOKS] } });
  const renderer = await chooseRenderer(
    location.search,
    (navigator as Navigator & { gpu?: GpuProbe }).gpu,
  );
  post({ lab: "file", looks: sources[LOOKS] });
  const { default: init } = await import(/* @vite-ignore */ `/${ENGINE_MODULE[renderer]}`);
  await init({ module_or_path: fetch(`/${ENGINE_WASM[renderer]}`) });
  setTimeout(() => {
    for (const [path, text] of shaders) send({ source: { path, text } });
  }, 1500);
  post({ lab: "started", renderer });
}
start().catch(fail);
