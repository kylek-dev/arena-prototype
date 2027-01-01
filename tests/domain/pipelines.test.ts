import { beforeEach, describe, expect, it } from "vitest";
import { type Pipelines, pipelinesBesideFrames } from "../../web/src/bridge/pipelines";

/** The browser's classes, as far as pipelines go; what they did in `log`. */
function fakeBrowser() {
  const log: string[] = [];
  const finish: Record<string, (ok?: boolean) => Promise<void>> = {};
  const made = (name: string) => ({ name, getBindGroupLayout: (at: number) => ({ name, at }) });
  type Named = { name: string };
  class GPUDevice {
    createRenderPipeline({ name }: Named) {
      log.push(`build ${name}`);
      return made(name);
    }
    createRenderPipelineAsync({ name }: Named) {
      log.push(`start ${name}`);
      return new Promise<ReturnType<typeof made>>((resolve, reject) => {
        finish[name] = async (ok = true) => {
          if (ok) resolve(made(name));
          else reject(new Error(name));
          await new Promise((done) => setTimeout(done));
        };
      });
    }
    createComputePipeline({ name }: Named) {
      log.push(`compute ${name}`);
      return made(name);
    }
  }
  class GPURenderPassEncoder {
    setPipeline(pipeline: Named) {
      log.push(`set ${pipeline.name}`);
    }
    draw() {
      log.push("draw");
    }
    drawIndexed() {
      log.push("drawIndexed");
    }
    drawIndirect() {}
    drawIndexedIndirect() {}
  }
  class GPUComputePassEncoder {
    setPipeline(pipeline: Named) {
      log.push(`set ${pipeline.name}`);
    }
  }
  return { classes: { GPUDevice, GPURenderPassEncoder, GPUComputePassEncoder }, log, finish };
}

describe("pipelines compiled beside the frames (ADR 0234)", () => {
  let browser: ReturnType<typeof fakeBrowser>;
  let pipelines: Pipelines;
  let device: InstanceType<ReturnType<typeof fakeBrowser>["classes"]["GPUDevice"]>;
  beforeEach(() => {
    browser = fakeBrowser();
    pipelines = pipelinesBesideFrames(browser.classes);
    device = new browser.classes.GPUDevice();
  });
  const pass = () => new browser.classes.GPURenderPassEncoder();

  it("changes nothing until it is switched on", () => {
    const pipeline = device.createRenderPipeline({ name: "a" });
    pass().setPipeline(pipeline);
    device.createComputePipeline({ name: "c" });
    expect(browser.log).toEqual(["build a", "set a", "compute c"]);
    expect(pipelines.waiting()).toBe(0);
  });

  it("compiles a few at a time and counts the rest", async () => {
    pipelines.ahead(2);
    for (const name of ["a", "b", "c"]) device.createRenderPipeline({ name });
    expect(browser.log).toEqual(["start a", "start b"]);
    expect(pipelines.waiting()).toBe(3);
    await browser.finish.a!();
    expect(browser.log.at(-1)).toBe("start c");
    await browser.finish.b!();
    await browser.finish.c!();
    expect(pipelines.waiting()).toBe(0);
  });

  it("leaves out only the draws of one that is not finished", async () => {
    pipelines.ahead(1);
    const a = device.createRenderPipeline({ name: "a" });
    const b = device.createRenderPipeline({ name: "b" });
    await browser.finish.a!();
    browser.log.length = 0;
    const frame = () => {
      const one = pass();
      one.setPipeline(b);
      one.draw();
      one.setPipeline(a);
      one.drawIndexed();
      one.setPipeline(b);
      one.drawIndexed();
      pass().draw();
    };
    frame();
    expect(browser.log).toEqual(["set a", "drawIndexed", "draw"]);
    await browser.finish.b!();
    browser.log.length = 0;
    frame();
    expect(browser.log).toEqual([
      "set b",
      "draw",
      "set a",
      "drawIndexed",
      "set b",
      "drawIndexed",
      "draw",
    ]);
  });

  it("compiles a compute pipeline when it is first used, and never one that is not", () => {
    pipelines.ahead(4);
    const used = device.createComputePipeline({ name: "used" });
    device.createComputePipeline({ name: "unused" });
    expect(browser.log).toEqual([]);
    for (let i = 0; i < 2; i++) new browser.classes.GPUComputePassEncoder().setPipeline(used);
    expect(browser.log).toEqual(["compute used", "set used", "set used"]);
  });

  it("finishes what has begun after it is switched off", async () => {
    pipelines.ahead(1);
    device.createRenderPipeline({ name: "a" });
    device.createRenderPipeline({ name: "b" });
    pipelines.ahead(0);
    await browser.finish.a!();
    await browser.finish.b!();
    expect(pipelines.waiting()).toBe(0);
    device.createRenderPipeline({ name: "c" });
    expect(browser.log.at(-1)).toBe("build c");
  });

  it("builds a refused one the plain way, which tells the engine why", async () => {
    pipelines.ahead(1);
    const a = device.createRenderPipeline({ name: "a" });
    await browser.finish.a!(false);
    expect(browser.log).toEqual(["start a", "build a"]);
    expect(pipelines.waiting()).toBe(0);
    pass().setPipeline(a);
    expect(browser.log.at(-1)).toBe("set a");
  });

  it("does nothing without WebGPU", () => {
    const none = pipelinesBesideFrames({});
    none.ahead(4);
    expect(none.waiting()).toBe(0);
  });
});
