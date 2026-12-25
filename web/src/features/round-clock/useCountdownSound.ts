import { useEffect, useRef } from "react";
import { playUi } from "../../runtime/ui-sounds";

/** The seconds before a start that are heard. */
const HEARD_SECONDS = 5;

/** A beat for each of the last seconds of a countdown as it is shown; none
 * for the number it is first seen at (a reload, a closed menu). */
export function useCountdownSound(seconds: number | null) {
  const before = useRef(seconds);
  useEffect(() => {
    const last = before.current;
    before.current = seconds;
    if (seconds !== null && last !== null && seconds < last)
      if (seconds > 0 && seconds <= HEARD_SECONDS) playUi("countdown");
  }, [seconds]);
}
