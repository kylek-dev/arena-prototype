// The flicker of the sparks on the bars' ends (unit frames, cast bars,
// nameplates). As a CSS animation each spark was restyled at every frame of
// the screen; ten steps a second look the same on a light this small, and
// cost a fraction (ADR 0204).

/** One flicker, dim at its middle (ms), and how dim. */
const PERIOD_MS = 1800;
const DIM = 0.7;
const STEP_MS = 100;

/** How bright a spark is `age` ms after it appeared, 1 at its brightest. */
export function sparkBrightness(age: number): number {
  const turn = (age % PERIOD_MS) / PERIOD_MS;
  return 1 - ((1 - DIM) * (1 - Math.cos(turn * 2 * Math.PI))) / 2;
}

const since = new Map<HTMLElement, number>();
let timer: ReturnType<typeof setInterval> | null = null;

function step() {
  const now = performance.now();
  // Players who ask for less motion get a steady light.
  const still = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
  for (const [spark, start] of since)
    spark.style.opacity = still ? "" : sparkBrightness(now - start).toFixed(2);
}

/** A ref for a spark: it flickers from when it appears until it goes. */
export function flickers(spark: HTMLElement | null) {
  if (!spark) return;
  since.set(spark, performance.now());
  timer ??= setInterval(step, STEP_MS);
  return () => {
    since.delete(spark);
    if (since.size || timer === null) return;
    clearInterval(timer);
    timer = null;
  };
}
