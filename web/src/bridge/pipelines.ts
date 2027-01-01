/**
 * A render pipeline the browser has to compile holds up everything after it:
 * the graphics process does nothing else meanwhile, so no frame is drawn and
 * the page stands still, a loading screen's worth of it (ADR 0234). WebGPU can
 * also compile beside the frames (`createRenderPipelineAsync`), but the
 * engine's graphics library does not offer it in the browser.
 *
 * So while a loading screen is up the engine gets a stand-in at once, and the
 * pipeline is compiled beside the frames, a few at a time
 * (`pipelines_at_once` in `assets/data/loading.toml`). What would be drawn
 * with one that is not finished is left out of that frame, behind the cover;
 * the cover waits for all of them (`arenaPipelines.waiting`).
 *
 * Compute pipelines fill buffers that later work relies on, so none may be
 * left out: those are compiled when first used, as the browser always did it.
 * Several of Bevy's are never used and so never compiled.
 */
export interface Pipelines {
  /** How many to compile beside the frames at once; 0: at once, in turn. */
  ahead(atOnce: number): void;
  /** Render pipelines asked for and not finished. */
  waiting(): number;
}

interface Device {
  createRenderPipeline(descriptor: object): Pipeline;
  createRenderPipelineAsync(descriptor: object): Promise<Pipeline>;
  createComputePipeline(descriptor: object): Pipeline;
}
interface Pipeline {
  getBindGroupLayout(index: number): object;
}
interface Pass {
  setPipeline(pipeline: Pipeline): void;
}
type Class<T> = { prototype: T };

const DRAWS = ["draw", "drawIndexed", "drawIndirect", "drawIndexedIndirect"] as const;
const nothing = () => {};

/** What the engine holds in a pipeline's place. */
class StandIn implements Pipeline {
  real: Pipeline | undefined;
  constructor(
    private readonly now: () => Pipeline,
    readonly later?: () => Promise<Pipeline>,
  ) {}
  /** The pipeline, compiled here and now if it is not yet. */
  build(): Pipeline {
    this.real ??= this.now();
    return this.real;
  }
  getBindGroupLayout(index: number): object {
    return this.build().getBindGroupLayout(index);
  }
}

/** Call before the engine starts. Without WebGPU there is nothing to do. */
export function pipelinesBesideFrames(
  classes: {
    GPUDevice?: Class<object>;
    GPURenderPassEncoder?: Class<object>;
    GPUComputePassEncoder?: Class<object>;
  } = globalThis as object,
): Pipelines {
  const device = classes.GPUDevice?.prototype as Device | undefined;
  const render = classes.GPURenderPassEncoder?.prototype as Pass | undefined;
  const compute = classes.GPUComputePassEncoder?.prototype as Pass | undefined;
  if (!device?.createRenderPipelineAsync || !render || !compute)
    return { ahead: nothing, waiting: () => 0 };

  let atOnce = 0;
  let running = 0;
  const queue: StandIn[] = [];

  const next = () => {
    // Switched off with some left: they may not wait for a turn that never
    // comes.
    while (queue.length > 0 && running < Math.max(atOnce, 1)) {
      const standIn = queue.shift()!;
      if (standIn.real) continue;
      running++;
      standIn.later!()
        .then((pipeline) => {
          standIn.real ??= pipeline;
        })
        // The plain way reports what is wrong to the engine.
        .catch(() => void standIn.build())
        .finally(() => {
          running--;
          next();
        });
    }
  };

  const { createRenderPipeline, createRenderPipelineAsync, createComputePipeline } = device;
  device.createRenderPipeline = function (descriptor) {
    if (atOnce === 0) return createRenderPipeline.call(this, descriptor);
    const standIn = new StandIn(
      () => createRenderPipeline.call(this, descriptor),
      () => createRenderPipelineAsync.call(this, descriptor),
    );
    queue.push(standIn);
    next();
    return standIn;
  };
  device.createComputePipeline = function (descriptor) {
    if (atOnce === 0) return createComputePipeline.call(this, descriptor);
    return new StandIn(() => createComputePipeline.call(this, descriptor));
  };

  const setCompute = compute.setPipeline;
  compute.setPipeline = function (pipeline) {
    setCompute.call(this, pipeline instanceof StandIn ? pipeline.build() : pipeline);
  };
  const setRender = render.setPipeline;
  const muted = new WeakSet<Pass>();
  render.setPipeline = function (pipeline) {
    const real = pipeline instanceof StandIn ? pipeline.real : pipeline;
    const own = this as unknown as Record<string, unknown>;
    if (!real) {
      // Nothing is drawn until the pass is given one that is finished.
      muted.add(this);
      for (const draw of DRAWS) own[draw] = nothing;
      return;
    }
    if (muted.delete(this)) for (const draw of DRAWS) delete own[draw];
    setRender.call(this, real);
  };

  return {
    ahead(count) {
      atOnce = count;
      next();
    },
    waiting: () => queue.length + running,
  };
}
