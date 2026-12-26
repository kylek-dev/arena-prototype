import { useEffect } from "react";
import { modeLabel, queueModeOf } from "../../domain/matchmaking";
import { bracketStanding, ratingChangeText } from "../../domain/ranked";
import {
  dropText,
  duplicateText,
  type Drop,
  isBigDrop,
  levelShare,
  levelText,
  rewardLines,
} from "../../domain/rewards";
import { dismissNotice, type ProgressNotice, progressNotices } from "../../state/progress";
import { useStore } from "../../state/store";
import "./rewards.css";

/** How long each notice stays, in milliseconds. */
const SHOWN_MS = { reward: 9_000, big: 15_000, rating: 8_000, party_drop: 7_000 } as const;

function shownFor(notice: ProgressNotice) {
  if (notice.kind === "reward")
    return notice.reward.drop && isBigDrop(notice.reward.drop.rarity)
      ? SHOWN_MS.big
      : SHOWN_MS.reward;
  return SHOWN_MS[notice.kind];
}

function DropLine({ drop, materials, label }: { drop: Drop; materials: number; label: string }) {
  const big = isBigDrop(drop.rarity);
  return (
    <div className={`rewards-drop rarity-${drop.rarity}${big ? " big" : ""}`}>
      {big && <span className="rewards-drop-burst" aria-hidden="true" />}
      <span className="rewards-drop-label">
        {big ? `${drop.rarity === "legendary" ? "Legendary" : "Epic"} drop` : label}
      </span>
      <strong className="rewards-drop-name">{dropText(drop)}</strong>
      {duplicateText(drop, materials) && (
        <span className="rewards-drop-duplicate">{duplicateText(drop, materials)}</span>
      )}
    </div>
  );
}

function Body({ notice }: { notice: ProgressNotice }) {
  if (notice.kind === "reward") {
    const { reward } = notice;
    return (
      <>
        <div className="rewards-progress">
          <div className="rewards-bar" aria-hidden="true">
            <span style={{ width: `${Math.round(levelShare(reward.after) * 100)}%` }} />
          </div>
          <span className="rewards-level">{levelText(reward.after)}</span>
        </div>
        <p className="progress-notice-lines">{rewardLines(reward).join(" · ")}</p>
        {reward.drop && <DropLine drop={reward.drop} materials={reward.materials} label="Drop" />}
      </>
    );
  }
  if (notice.kind === "rating") {
    const view = bracketStanding(notice.after);
    return (
      <>
        <p className={`progress-notice-rating ${notice.standing}`}>
          {ratingChangeText(notice.before, notice.after)}
        </p>
        {view.kind === "placing" && (
          <span className="progress-pips" aria-hidden="true">
            {Array.from({ length: view.total }, (_, i) => (
              <span key={i} data-done={i < view.done || undefined} />
            ))}
          </span>
        )}
      </>
    );
  }
  return (
    <>
      <p className="progress-notice-lines">{notice.from} found an item.</p>
      <DropLine drop={notice.drop} materials={0} label="Party drop" />
    </>
  );
}

function title(notice: ProgressNotice) {
  if (notice.kind === "reward") return "Match rewards";
  if (notice.kind === "rating") return `Ranked ${modeLabel(queueModeOf(notice.queue))}`;
  return "Party";
}

function Notice({ notice }: { notice: ProgressNotice }) {
  useEffect(() => {
    const timer = window.setTimeout(() => dismissNotice(notice.id), shownFor(notice));
    return () => window.clearTimeout(timer);
  }, [notice]);
  return (
    <section
      className={`progress-notice kit-tooltip ${notice.kind}`}
      role="status"
      aria-label={`${title(notice)}${notice.preview ? " (preview)" : ""}`}
    >
      <header className="progress-notice-head">
        <span className="progress-notice-title">
          {title(notice)}
          {notice.preview && <span className="progress-notice-preview"> · Preview</span>}
        </span>
        <button
          type="button"
          className="progress-notice-close kit-close"
          aria-label="Dismiss"
          onClick={() => dismissNotice(notice.id)}
        >
          ×
        </button>
      </header>
      <Body notice={notice} />
    </section>
  );
}

/** What the player just earned, how their rank moved and what their party
 * found (ADRs 0089, 0090), at the top of the screen as it arrives, newest
 * last. Each goes by itself after a few seconds. */
export function ProgressNotices() {
  const notices = useStore(progressNotices, (n) => n);
  if (notices.length === 0) return null;
  return (
    <div className="progress-notices">
      {notices.map((notice) => (
        <Notice key={notice.id} notice={notice} />
      ))}
    </div>
  );
}
