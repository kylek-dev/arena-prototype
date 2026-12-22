// Which engine build the page loads. Bevy 0.20 compiles WebGPU and WebGL2 into
// separate binaries (ADR 0067), so the choice is made before the WASM loads.

export type Renderer = "webgpu" | "webgl2";

/** The engine module for each renderer, relative to the page. */
export const ENGINE_MODULE: Record<Renderer, string> = {
  webgpu: "pkg/arena_client_webgpu.js",
  webgl2: "pkg/arena_client.js",
};

/** Each engine module's WebAssembly, fetched by the loader so the loading
 * bar can count its bytes. */
export const ENGINE_WASM: Record<Renderer, string> = {
  webgpu: "pkg/arena_client_webgpu_bg.wasm",
  webgl2: "pkg/arena_client_bg.wasm",
};

/** `?renderer=webgpu` or `?renderer=webgl2` forces a build, for comparison. */
export function requestedRenderer(search: string): Renderer | undefined {
  const value = new URLSearchParams(search).get("renderer");
  return value === "webgpu" || value === "webgl2" ? value : undefined;
}

/** The minimal slice of `navigator.gpu` this check needs. */
export interface GpuProbe {
  requestAdapter(options?: {
    powerPreference?: "high-performance" | "low-power";
  }): Promise<unknown>;
}

/**
 * WebGPU when the browser exposes it *and* hands out an adapter (it can expose
 * `navigator.gpu` yet have no usable GPU, e.g. a blocklisted driver);
 * otherwise WebGL2. A forced choice wins, even if it then fails to start.
 */
export async function chooseRenderer(search: string, gpu: GpuProbe | undefined): Promise<Renderer> {
  const forced = requestedRenderer(search);
  if (forced) return forced;
  if (!gpu) return "webgl2";
  try {
    const adapter = await gpu.requestAdapter({ powerPreference: "high-performance" });
    return adapter ? "webgpu" : "webgl2";
  } catch {
    return "webgl2";
  }
}
