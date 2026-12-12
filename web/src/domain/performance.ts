// The FPS and latency display (the user's request of 2026-12-12): how a
// reading is graded and coloured. Pure, so it is unit tested.

export type Grade = "good" | "fair" | "poor" | "none";

/** Frames a second: smooth at 55 and up, playable from 30. */
export function fpsGrade(fps: number | null): Grade {
  if (fps === null || !Number.isFinite(fps)) return "none";
  return fps >= 55 ? "good" : fps >= 30 ? "fair" : "poor";
}

/** Round trip to the server: fine to 80 ms, noticeable to 150 ms. */
export function latencyGrade(ms: number | null): Grade {
  if (ms === null || !Number.isFinite(ms)) return "none";
  return ms <= 80 ? "good" : ms <= 150 ? "fair" : "poor";
}

/** Frames a second from the engine's frame counter between two readings;
 * null when there is no earlier reading, time has not passed or the
 * counter restarted (a new engine). */
export function framesPerSecond(
  before: { frames: number; at: number } | null,
  now: { frames: number; at: number },
): number | null {
  if (!before || now.at <= before.at || now.frames < before.frames) return null;
  return ((now.frames - before.frames) * 1000) / (now.at - before.at);
}
