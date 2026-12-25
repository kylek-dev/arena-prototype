import { useLayoutEffect } from "react";
import { playUi } from "../runtime/ui-sounds";

/** A window's sounds as it opens and closes (ADR 0197). Every window kind in
 * ui/ calls it, so a window built on one of them has them. */
export function useWindowSound() {
  useLayoutEffect(() => {
    playUi("window_open");
    return () => playUi("window_close");
  }, []);
}
