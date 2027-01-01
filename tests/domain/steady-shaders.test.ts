import { describe, expect, it } from "vitest";
import { inFixedOrder, steadyShaders } from "../../web/src/bridge/steady-shaders";

const PARTS = [
  "const SIZE = 4u;",
  "struct View {\n    size: vec4<f32>,\n    flags: array<u32, 3>,\n}",
  "@group(0) @binding(0)\nvar<uniform> view: View;",
  "fn half(x: f32) -> f32 {\n    if (x > 1.0) { return x / 2.0; }\n    return x;\n}",
  "@fragment\nfn fragment(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {\n    return vec4(half(uv.x));\n}",
];

describe("shader modules in a fixed order (ADR 0234)", () => {
  it("gives one text for every order the linker writes", () => {
    const fixed = inFixedOrder(PARTS.join("\n\n"));
    expect(inFixedOrder([...PARTS].reverse().join("\n"))).toBe(fixed);
    for (const part of PARTS) expect(fixed).toContain(part);
    expect(fixed.length).toBe(PARTS.join("\n").length);
  });

  it("keeps directives in front", () => {
    const directives = "enable f16;\ndiagnostic(off, derivative_uniformity);\n";
    const fixed = inFixedOrder(`${directives}${PARTS[3]}\nalias A = f32;`);
    expect(fixed.startsWith(directives)).toBe(true);
  });

  it("leaves alone what it cannot read", () => {
    const texts = [
      "fn a() {} // }",
      "/* { */ fn a() {}",
      "fn a() { }}",
      "fn a() {",
      "fn a() {} oops",
    ];
    for (const text of texts) expect(inFixedOrder(text)).toBe(text);
  });

  it("stands between the engine and the browser", () => {
    class Device {
      createShaderModule(descriptor: { label: string; code: string }) {
        return descriptor;
      }
    }
    steadyShaders(Device);
    const device = new Device();
    const first = device.createShaderModule({ label: "a", code: PARTS.join("\n") });
    const again = device.createShaderModule({ label: "a", code: [...PARTS].reverse().join("\n") });
    expect(first).toEqual(again);
    expect(first.label).toBe("a");
    expect(() => steadyShaders(undefined)).not.toThrow();
  });
});
