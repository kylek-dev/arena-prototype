import { useEffect, useState } from "react";
import { countdownDeadline, countdownSeconds, type LinkState } from "../../domain/network";
import { networkLink } from "../../state/network";
import { error, interaction, scoreboardVisible } from "../../state/session";
import { createStore, useStore } from "../../state/store";
import { useCountdownSound } from "./useCountdownSound";

const NO_LINK = createStore<LinkState>({ phase: "idle", attempt: 0, ended: null, status: null });

/** The pre-round countdown (ADR 0061): large seconds in the middle of the
 * screen while a full match waits to begin, counted down locally between
 * the client's reports. Shown to players and spectators alike; never takes
 * the pointer; hidden, as the round clock is, while editing the layout,
 * binding, in the menu or settings, over the scoreboard or a fatal error. */
export function MatchCountdown() {
  const link = useStore(networkLink, (l) => l);
  const countdownMs = useStore(link?.state ?? NO_LINK, (s) =>
    s.phase === "open" && !s.world && s.status?.phase === "waiting"
      ? (s.status.countdownMs ?? null)
      : null,
  );
  const suppressed = useStore(interaction, (m) => m.layout || m.quick || !!m.capture);
  const scoreboardOpen = useStore(scoreboardVisible, (v) => v);
  const failed = useStore(error, Boolean);
  const [deadline, setDeadline] = useState<number | null>(null);
  const [now, setNow] = useState(() => performance.now());
  useEffect(() => {
    setDeadline((previous) => countdownDeadline(previous, countdownMs, performance.now()));
  }, [countdownMs]);
  // Ticks locally until the deadline, then stops (the client may report 0
  // until the first moving snapshot arrives).
  useEffect(() => {
    if (deadline === null) return;
    setNow(performance.now());
    const timer = window.setInterval(() => {
      const at = performance.now();
      setNow(at);
      if (at >= deadline) window.clearInterval(timer);
    }, 100);
    return () => window.clearInterval(timer);
  }, [deadline]);
  // A countdown that ended (or none) shows nothing at once, before the
  // deadline effect catches up.
  const seconds = countdownMs === null ? null : countdownSeconds(deadline, now);
  const shown = seconds === null || suppressed || scoreboardOpen || failed ? null : seconds;
  useCountdownSound(shown);
  if (shown === null) return null;
  return (
    <div className="match-countdown" role="timer" aria-live="off" aria-label="The match begins in">
      <span key={shown} className="match-countdown-number">
        {shown}
      </span>
    </div>
  );
}
