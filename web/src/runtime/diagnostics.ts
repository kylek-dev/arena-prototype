import { createStore } from "../state/store";
import { FrameTiming } from "../domain/frame-timing";
import { LoadingTrace } from "../domain/loading-trace";
import type { GpuLoad } from "../bridge/snapshot";
export const debugEnabled = new URLSearchParams(location.search).has("debug");
export const diagnosticsVisible = createStore(debugEnabled);
const started = performance.now();
const timing = new FrameTiming();
const engineTiming = new FrameTiming();
const summary = (now: number) => ({ ...timing.summary(now), engine: engineTiming.summary(now) });
export const frameTiming = createStore(summary(0));
let lastEngineTime: number | null = null;
let lastEngineFrame: number | null = null;
let firstStateMs: number | null = null;
/** When the first state arrived, in ms since navigation started. */
let firstStateAt: number | null = null;
const errors: string[] = [];
/** Loading's stages and long tasks, until the arena is ready. */
const loading = new LoadingTrace();
/** Stops watching long tasks, taking in those still queued: at ready. */
let stopLongTasks = () => {};
try {
  if (PerformanceObserver.supportedEntryTypes?.includes("longtask")) {
    const take = (entries: PerformanceEntryList) => {
      for (const entry of entries) loading.task(entry.startTime, entry.duration);
    };
    const observer = new PerformanceObserver((list) => take(list.getEntries()));
    // Buffered: the tasks before this module ran (the page's own scripts).
    observer.observe({ type: "longtask", buffered: true });
    stopLongTasks = () => {
      take(observer.takeRecords());
      observer.disconnect();
      stopLongTasks = () => {};
    };
  }
} catch {
  // No long-task timing in this browser: the phases are still recorded.
}
/** A loading stage reached now (the first time only counts); at ready the
 * long-task watch ends. */
export function recordPhase(name: string) {
  loading.phase(name, performance.now());
  if (loading.ready) stopLongTasks();
}
/** What the engine last said loading sent to the GPU (the user's report of
 * 2026-12-17: bursts of uploads kept the GPU driver busy and their audio
 * crackled); null from older engines. */
let gpu: GpuLoad | null = null;
/** The engine's startup report from a state: its phase, or ready. */
export function recordStartup(
  startup: { phase: string; ready: boolean; gpu?: GpuLoad } | undefined,
) {
  if (!startup) return;
  recordPhase(startup.ready ? "ready" : startup.phase);
  if (startup.gpu) gpu = startup.gpu;
}
/** How loading went so far (final once `ready` is among its phases), and
 * what it sent to the GPU, the hub's loading included. */
export function loadingSummary() {
  return { ...loading.summary(performance.now()), gpu };
}
export function recordState(frame?: number) {
  const now = performance.now();
  firstStateMs ??= now - started;
  firstStateAt ??= now;
  recordPhase("firstState");
  if (frame === undefined || !Number.isSafeInteger(frame) || frame <= 30 || document.hidden) {
    lastEngineTime = lastEngineFrame = null;
    return;
  }
  if (frame === lastEngineFrame) return;
  if (lastEngineTime !== null && lastEngineFrame !== null && frame > lastEngineFrame)
    engineTiming.add(now, now - lastEngineTime);
  lastEngineTime = now;
  lastEngineFrame = frame;
}
/** When the engine's first state arrived, in ms since navigation started. */
export function firstStateSinceNavigation() {
  return firstStateAt;
}
export function recordError(message: string) {
  errors.push(message);
}
export function metrics() {
  const { graph: _graph, engine, ...browser } = summary(performance.now());
  const { graph: _engineGraph, ...engineStats } = engine;
  return {
    firstStateMs,
    loading: loadingSummary(),
    ...browser,
    engine: engineStats,
    errors: [...errors],
    renderer: window.arenaShell?.renderer === "webgpu" ? "Bevy / WebGPU" : "Bevy / WebGL2",
  };
}
export function resetFrameTiming() {
  timing.reset();
  engineTiming.reset();
  lastEngineTime = lastEngineFrame = null;
  frameTiming.set(summary(performance.now()));
}
export function measureFrames(ready: () => boolean) {
  let last: number | null = null;
  let published = 0;
  let request = 0;
  const resetBaseline = () => {
    last = null;
    lastEngineTime = lastEngineFrame = null;
  };
  document.addEventListener("visibilitychange", resetBaseline);
  function frame(now: number) {
    const active = ready() && !document.hidden;
    if (active && last !== null) timing.add(now, now - last);
    last = active ? now : null;
    if (debugEnabled && diagnosticsVisible.get() && now - published >= 250) {
      frameTiming.set(summary(now));
      published = now;
    }
    request = requestAnimationFrame(frame);
  }
  request = requestAnimationFrame(frame);
  return () => {
    cancelAnimationFrame(request);
    document.removeEventListener("visibilitychange", resetBaseline);
  };
}
