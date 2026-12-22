import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";
import { frameLadder, pickFrameArt } from "../../domain/units/frame-art";

/** The prepared, pre-shrunk unit frame art (`assets/ui/frame/`). */
const FILES = import.meta.glob("../../../../assets/ui/frame/unit-frame*.webp", {
  eager: true,
  query: "?url",
  import: "default",
}) as Record<string, string>;

/** How often a frame measures itself while it renders (its size changes
 * only with the interface scale, its layout scale or the window). */
const MEASURE_EVERY_MS = 500;

/** The art size for the frame `ref` points at: the narrowest pre-shrunk
 * file at least as wide as the frame is drawn, in device pixels (its
 * transforms included), so the browser barely shrinks it. `null` before
 * the first measurement (the stylesheet's default art shows). */
export function useFrameArt(
  ref: RefObject<HTMLElement | null>,
  bare: boolean,
  two = false,
): string | null {
  const [url, setUrl] = useState<string | null>(null);
  const measured = useRef(Number.NEGATIVE_INFINITY);
  const measure = useRef(() => {});
  measure.current = () => {
    const element = ref.current;
    if (!element) return;
    measured.current = performance.now();
    const width = element.getBoundingClientRect().width * (window.devicePixelRatio || 1);
    const share = Number(getComputedStyle(element).getPropertyValue("--art-share")) || 1;
    setUrl(pickFrameArt(frameLadder(FILES, bare, share, two), width));
  };
  // Frames render often (each HUD snapshot): measure at most twice a second,
  // and once more at the end of a skipped window, so a scale change that
  // lands just after a measurement is still seen.
  const trailing = useRef<number | null>(null);
  useLayoutEffect(() => {
    const since = performance.now() - measured.current;
    if (since >= MEASURE_EVERY_MS) {
      measure.current();
    } else if (trailing.current === null) {
      trailing.current = window.setTimeout(() => {
        trailing.current = null;
        measure.current();
      }, MEASURE_EVERY_MS - since);
    }
  });
  // A new bare setting, or a second resource gained or lost, measures at
  // once.
  useLayoutEffect(() => measure.current(), [bare, two]);
  // The window's size, or the screen density (a move to another monitor,
  // which does not always fire `resize`).
  useEffect(() => {
    const again = () => measure.current();
    window.addEventListener("resize", again);
    let density: MediaQueryList | null = null;
    const watchDensity = () => {
      density?.removeEventListener("change", onDensity);
      density = window.matchMedia?.(`(resolution: ${window.devicePixelRatio || 1}dppx)`) ?? null;
      density?.addEventListener("change", onDensity);
    };
    const onDensity = () => {
      again();
      watchDensity();
    };
    watchDensity();
    return () => {
      window.removeEventListener("resize", again);
      density?.removeEventListener("change", onDensity);
      if (trailing.current !== null) window.clearTimeout(trailing.current);
    };
  }, []);
  return url;
}
