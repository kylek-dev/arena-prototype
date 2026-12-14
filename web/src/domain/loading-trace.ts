// How the page's loading went, for `?debug` and the telemetry startup
// report: when each stage was first seen, and how much of the page's main
// thread long tasks (50 ms or more, from the browser's `longtask` entries)
// held before the arena was ready. The user's report of 2026-12-14: their
// PC's audio crackled while the loading screen was up, so loading is now
// spread out, and these numbers show whether it stays spread without
// anyone listening. Pure, so it is unit tested.

/** What the page and the engine report, in order: the engine downloaded,
 * compiled and started, its first state, then the engine's own startup
 * phases (`assets`, `render`, `warming`) and `ready`. */
export type LoadingPhase = string;

export type LoadingSummary = {
  /** When each phase was first seen, ms since navigation. */
  phases: Record<LoadingPhase, number>;
  /** When the arena became ready, ms since navigation; null until then. */
  readyMs: number | null;
  longTasks: {
    /** Long tasks that began before ready (or until now). */
    count: number;
    longestMs: number;
    /** The share of the time before ready they held the thread, 0–100. */
    blockedPct: number;
  };
};

const round = (ms: number) => Math.max(0, Math.round(ms));

export class LoadingTrace {
  private readonly seen = new Map<LoadingPhase, number>();
  private readyAt: number | null = null;
  private count = 0;
  private longest = 0;
  private blocked = 0;

  /** A phase seen at `at` (ms since navigation); only the first sight counts. */
  phase(name: LoadingPhase, at: number) {
    if (this.seen.has(name)) return;
    this.seen.set(name, at);
    if (name === "ready") this.readyAt = at;
  }

  /** A long task; those that began after ready are not loading's. Their
   * entries can arrive late, so the start decides, not the arrival. */
  task(start: number, duration: number) {
    if (!(duration > 0) || (this.readyAt !== null && start >= this.readyAt)) return;
    this.count += 1;
    this.longest = Math.max(this.longest, duration);
    this.blocked += duration;
  }

  get ready(): boolean {
    return this.readyAt !== null;
  }

  summary(now: number): LoadingSummary {
    const span = this.readyAt ?? now;
    return {
      phases: Object.fromEntries([...this.seen].map(([name, at]) => [name, round(at)])),
      readyMs: this.readyAt === null ? null : round(this.readyAt),
      longTasks: {
        count: this.count,
        longestMs: round(this.longest),
        blockedPct: span > 0 ? Math.round((1000 * Math.min(this.blocked, span)) / span) / 10 : 0,
      },
    };
  }
}
