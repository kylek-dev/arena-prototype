import { expect, it } from "vitest";
import { chooseRenderer, requestedRenderer } from "../../web/src/domain/renderer";

const gpu = (adapter: unknown) => ({ requestAdapter: async () => adapter });

it("uses WebGPU when the browser hands out an adapter", async () => {
  expect(await chooseRenderer("", gpu({}))).toBe("webgpu");
});

it("falls back to WebGL2 without navigator.gpu, an adapter, or on error", async () => {
  expect(await chooseRenderer("", undefined)).toBe("webgl2");
  expect(await chooseRenderer("", gpu(null))).toBe("webgl2");
  const failing = {
    requestAdapter: async () => {
      throw new Error("blocked");
    },
  };
  expect(await chooseRenderer("", failing)).toBe("webgl2");
});

it("honours ?renderer= over detection and ignores other values", async () => {
  expect(await chooseRenderer("?renderer=webgl2", gpu({}))).toBe("webgl2");
  expect(await chooseRenderer("?renderer=webgpu", undefined)).toBe("webgpu");
  expect(requestedRenderer("?renderer=vulkan")).toBeUndefined();
  expect(requestedRenderer("?x=1&renderer=webgpu")).toBe("webgpu");
});
