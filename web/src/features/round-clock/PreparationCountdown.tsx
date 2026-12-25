import type { LinkState } from "../../domain/network";
import { preparationSecondsLeft } from "../../domain/round-clock";
import { networkLink } from "../../state/network";
import { engine, error, interaction, scoreboardVisible } from "../../state/session";
import { createStore, useStore } from "../../state/store";
import { useQueueBarVisible } from "../queue/QueueBar";
import { useCountdownSound } from "./useCountdownSound";

const NO_LINK = createStore<LinkState>({ phase: "idle", attempt: 0, ended: null, status: null });

/** The preparation phase's countdown (ADR 0119): while the teams wait
 * behind their closed gates before the round, the seconds until the gates
 * open, from the engine's authoritative tick and the match's phase length
 * (never a wall clock), with a reminder that only friendly spells may be
 * cast. Below the round clock, in the tier the round's result takes once
 * there is one; hidden, as the round clock is, while editing the layout,
 * binding, in the menu or settings, over the scoreboard or a fatal error,
 * and unless the match link is open (no stale seconds while it
 * reconnects: the phase comes only from a server's `Welcome`). Never takes
 * the pointer. */
export function PreparationCountdown() {
  const link = useStore(networkLink, (l) => l);
  const open = useStore(link?.state ?? NO_LINK, (s) => s.phase === "open");
  const seconds = useStore(engine, preparationSecondsLeft);
  const suppressed = useStore(interaction, (m) => m.layout || m.quick || !!m.capture);
  const scoreboardOpen = useStore(scoreboardVisible, (v) => v);
  const failed = useStore(error, Boolean);
  const queueVisible = useQueueBarVisible();
  const shown = !open || suppressed || scoreboardOpen || failed ? null : seconds;
  useCountdownSound(shown);
  if (shown === null) return null;
  return (
    <div
      className={`preparation-countdown${queueVisible ? " below-queue" : ""}`}
      role="timer"
      aria-live="off"
      aria-label="The gates open in"
    >
      <span className="preparation-countdown-label">Preparation</span>
      <span key={shown} className="preparation-countdown-seconds">
        {shown}
      </span>
      <span className="preparation-countdown-detail">
        Friendly spells only until the gates open
      </span>
    </div>
  );
}
