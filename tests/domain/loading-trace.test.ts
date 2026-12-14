import { expect, it } from "vitest";
import { LoadingTrace } from "../../web/src/domain/loading-trace";

// Loading is spread out so the user's audio does not starve (2026-12-14);
// the trace shows whether it stays spread.

it("keeps each phase's first sighting and ends loading at ready", () => {
  const trace = new LoadingTrace();
  trace.phase("download", 1200.4);
  trace.phase("engine", 2000);
  trace.phase("assets", 2100);
  trace.phase("assets", 2500);
  expect(trace.ready).toBe(false);
  expect(trace.summary(3000).readyMs).toBeNull();
  trace.phase("ready", 10_000);
  trace.phase("ready", 12_000);
  expect(trace.ready).toBe(true);
  const summary = trace.summary(50_000);
  expect(summary.phases).toEqual({ download: 1200, engine: 2000, assets: 2100, ready: 10_000 });
  expect(summary.readyMs).toBe(10_000);
});

it("counts long tasks that began before ready, the longest and the share blocked", () => {
  const trace = new LoadingTrace();
  trace.task(100, 60);
  trace.task(500, 240);
  trace.task(900, 0);
  // Until ready, the share is of the time so far.
  expect(trace.summary(1000).longTasks).toEqual({ count: 2, longestMs: 240, blockedPct: 30 });
  trace.phase("ready", 2000);
  // A task that began before ready but arrived after still counts; later
  // ones are play, not loading.
  trace.task(1900, 100);
  trace.task(2000, 500);
  trace.task(4000, 80);
  expect(trace.summary(9000).longTasks).toEqual({ count: 3, longestMs: 240, blockedPct: 20 });
});

it("never reports more than all of the time blocked", () => {
  const trace = new LoadingTrace();
  trace.task(0, 5000);
  trace.phase("ready", 1000);
  expect(trace.summary(1000).longTasks.blockedPct).toBe(100);
  expect(new LoadingTrace().summary(0).longTasks.blockedPct).toBe(0);
});
