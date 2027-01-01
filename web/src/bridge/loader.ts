import { parseKits } from "../domain/appearance";
import { ENGINE_MODULE, ENGINE_WASM, type GpuProbe, chooseRenderer } from "../domain/renderer";
import { characterKits } from "../state/appearance";
import { engineDownload } from "../state/session";
import { recordPhase } from "../runtime/diagnostics";
import { rememberDeviceFacts } from "./device-facts";
import { pipelinesBesideFrames } from "./pipelines";
import { steadyShaders } from "./steady-shaders";
export async function loadEngine() {
  if (!("WebAssembly" in window)) throw new Error("This browser cannot run the game.");
  const assetResponse = await fetch(new URL("assets/character.json", document.baseURI));
  if (!assetResponse.ok) throw new Error("The game files are incomplete.");
  const assetConfig = await assetResponse.json();
  // Builds before BaseFemale only recorded availability; those were BaseMale.
  window.arenaShell.characterModel =
    assetConfig.available === true
      ? typeof assetConfig.model === "string"
        ? assetConfig.model
        : "base-male"
      : undefined;
  // Customizable kits must be known before the engine starts so the first
  // model it loads already wears the saved look.
  const kits = parseKits(assetConfig.kits);
  characterKits.set(kits);
  const gpu = (navigator as Navigator & { gpu?: GpuProbe }).gpu;
  const renderer = await chooseRenderer(location.search, gpu);
  window.arenaShell.renderer = renderer;
  console.info(`Pitborn renderer: ${renderer}`);
  if (renderer === "webgpu") {
    rememberDeviceFacts();
    steadyShaders();
    // Asked by the engine (`platform/browser.rs`).
    (globalThis as { arenaPipelines?: object }).arenaPipelines = pipelinesBesideFrames();
  }
  // The engine that takes changed Rust code while it runs (ADR 0216), where
  // scripts/live-code.sh has one; like live data only on Vite's dev server.
  const live = import.meta.env.DEV
    ? await (await import("../../dev/live-code")).engine(renderer)
    : undefined;
  const url = live?.module ?? new URL(ENGINE_MODULE[renderer], document.baseURI).href;
  const engine = await import(/* @vite-ignore */ url);
  // Data files as they are saved, without a build (ADR 0210): only on Vite's
  // dev server; the build leaves this line and the module out.
  if (import.meta.env.DEV) await (await import("../../dev/live-data")).begin();
  const wasm = live?.wasm ?? new URL(ENGINE_WASM[renderer], document.baseURI);
  const [response, total] = await Promise.all([fetch(wasm), engineSize(wasm)]);
  if (!response.ok) throw new Error(`The game could not be downloaded (${response.status}).`);
  // Streamed: the browser compiles the engine while it downloads, and
  // `init` returns once it is compiled and its start function has run.
  await engine.default({ module_or_path: counted(response, total) });
  await live?.start(engine);
  recordPhase("engine");
}

/** The engine's size in bytes as served before compression, from the
 * build's `pkg/sizes.json` (a compressed response has no usable length). */
async function engineSize(wasm: URL): Promise<number> {
  try {
    const sizes = await (await fetch(new URL("sizes.json", wasm))).json();
    const size = sizes?.[wasm.pathname.split("/").pop() ?? ""];
    return Number.isInteger(size) && size > 0 ? size : 0;
  } catch {
    return 0;
  }
}

/** The response, its bytes counted into `engineDownload` as they arrive. */
function counted(response: Response, total: number): Response {
  if (!response.body || total <= 0) return response;
  let loaded = 0;
  let shown = 0;
  engineDownload.set({ loaded, total });
  const reader = response.body.getReader();
  const body = new ReadableStream<Uint8Array>({
    async pull(controller) {
      const { done, value } = await reader.read();
      if (done) {
        recordPhase("download");
        engineDownload.set({ loaded: total, total });
        controller.close();
        return;
      }
      loaded += value.byteLength;
      // A tenth of a percent at a time is plenty for the bar.
      if (loaded - shown > total / 1000) {
        shown = loaded;
        engineDownload.set({ loaded: Math.min(loaded, total), total });
      }
      controller.enqueue(value);
    },
    cancel(reason) {
      return reader.cancel(reason);
    },
  });
  return new Response(body, {
    status: response.status,
    statusText: response.statusText,
    headers: response.headers,
  });
}
