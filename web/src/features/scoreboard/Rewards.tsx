import {
  dropText,
  duplicateText,
  isBigDrop,
  levelShare,
  levelText,
  type Reward,
  rewardLines,
} from "../../domain/rewards";
import "../rewards/rewards.css";

/** What the match paid (ADR 0090): experience toward the next level, the
 * currencies and bonuses, and the drop, with a bigger moment for an epic
 * or legendary one. */
export function Rewards({ reward }: { reward: Reward }) {
  const { drop } = reward;
  const big = drop !== null && isBigDrop(drop.rarity);
  return (
    <section className="scoreboard-rewards" aria-label="Rewards">
      <div className="rewards-progress">
        <div
          className="rewards-bar"
          role="meter"
          aria-label="Experience"
          aria-valuemin={0}
          aria-valuemax={reward.after.needed}
          aria-valuenow={reward.after.into}
          aria-valuetext={levelText(reward.after)}
        >
          <span style={{ width: `${Math.round(levelShare(reward.after) * 100)}%` }} />
        </div>
        <span className="rewards-level">{levelText(reward.after)}</span>
      </div>
      <ul className="rewards-lines">
        {rewardLines(reward).map((line) => (
          <li key={line}>{line}</li>
        ))}
      </ul>
      {drop && (
        <div
          className={`rewards-drop rarity-${drop.rarity}${big ? " big" : ""}`}
          role="status"
          aria-label="Drop"
        >
          {big && <span className="rewards-drop-burst" aria-hidden="true" />}
          <span className="rewards-drop-label">
            {big ? `${drop.rarity === "legendary" ? "Legendary" : "Epic"} drop!` : "Drop"}
          </span>
          <strong className="rewards-drop-name">{dropText(drop)}</strong>
          {duplicateText(drop, reward.materials) && (
            <span className="rewards-drop-duplicate">{duplicateText(drop, reward.materials)}</span>
          )}
        </div>
      )}
    </section>
  );
}
