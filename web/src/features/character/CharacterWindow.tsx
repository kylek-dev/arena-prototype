import { useEffect } from "react";
import { shownName } from "../../domain/account";
import { QUEUE_MODES } from "../../domain/matchmaking";
import { bracketStanding, PLACEMENTS } from "../../domain/ranked";
import { levelShare, levelText, ownedTitles } from "../../domain/rewards";
import { LOADING_ACCOUNT } from "../../runtime/account";
import { accountService } from "../../state/account";
import { inventory, loadInventory } from "../../state/inventory";
import { loadRanked, ranked } from "../../state/ranked";
import { createStore, useStore } from "../../state/store";
import { characterWindowVisible } from "../../state/windows";
import { DockWindow } from "../../ui/DockWindow";
import { StatPoints } from "./StatPoints";
import { TitledName } from "../rewards/TitledName";
import "../rewards/rewards.css";
import "./character.css";

const NO_ACCOUNT = createStore(LOADING_ACCOUNT);

/** Each bracket's tier and points, or how far its placements are. */
export function RankedStandings() {
  const standings = useStore(ranked, (r) => r.standings);
  useEffect(() => {
    void loadRanked();
  }, []);
  if (!standings) return null;
  return (
    <section className="character-ranked" aria-label="Ranked">
      <h3 className="inventory-section-title">Ranked · {standings.season.name}</h3>
      {QUEUE_MODES.map((mode) => {
        const standing = standings.brackets.find((bracket) => bracket.mode === mode.id);
        const view = standing
          ? bracketStanding(standing)
          : { kind: "placing" as const, done: 0, total: PLACEMENTS };
        const record = standing
          ? `${standing.wins} won · ${standing.losses} lost${standing.draws ? ` · ${standing.draws} drawn` : ""}`
          : "No matches yet";
        return (
          <div key={mode.id} className="character-ranked-row kit-well">
            <span className="character-ranked-mode">{mode.label}</span>
            <span>
              {view.kind === "placed" ? (
                <span className="character-ranked-tier">
                  {view.tier} · {view.points} points
                </span>
              ) : (
                <span>
                  {view.done === 0
                    ? "Unrated"
                    : `Placements · ${view.done} of ${view.total} played`}
                </span>
              )}
            </span>
            <span className="character-ranked-detail">{record}</span>
          </div>
        );
      })}
    </section>
  );
}

/** The character's name as the world shows it, with its title. */
function CharacterName() {
  const account = useStore(accountService, (a) => a);
  const me = useStore(account?.state ?? NO_ACCOUNT, (s) => s.me);
  const read = useStore(inventory, (i) => i.inventory);
  const name = shownName(me);
  const title = read
    ? (ownedTitles(read.items).find((t) => t.id === read.equippedTitle) ?? null)
    : null;
  if (!name) return null;
  return (
    <h3 className="character-name">
      <TitledName name={name} title={title} />
    </h3>
  );
}

/** The level, from the inventory, under what scrolls. */
function Level() {
  const read = useStore(inventory, (i) => i.inventory);
  useEffect(() => {
    void loadInventory();
  }, []);
  if (!read) return null;
  return (
    <section className="inventory-level" aria-label="Level">
      <div
        className="rewards-bar kit-bar"
        role="meter"
        aria-label="Experience"
        aria-valuemin={0}
        aria-valuemax={read.level.needed}
        aria-valuenow={read.level.into}
        aria-valuetext={levelText(read.level)}
      >
        <span style={{ width: `${Math.round(levelShare(read.level) * 100)}%` }} />
      </div>
      <span className="inventory-level-text">{levelText(read.level)}</span>
    </section>
  );
}

/** U: the character (ADR 0153): its name and title, the stat points of the
 * class it plays (ADR 0168), which guests spend too, and its ranked
 * standing in each bracket (ADR 0089), over a footer with its level. */
export function CharacterWindow() {
  const account = useStore(accountService, (a) => a);
  const me = useStore(account?.state ?? NO_ACCOUNT, (s) => s.me);
  const guest = me !== null && !me.account;
  return (
    <DockWindow
      title="Character"
      keyboardOwner={false}
      close={() => characterWindowVisible.set(false)}
      className="character-window kit-panel"
    >
      <div className="character kit-above-divider">
        {!guest && <CharacterName />}
        <StatPoints />
        {!guest && <RankedStandings />}
      </div>
      <div className="character-foot kit-divided">
        {guest ? (
          <p className="play-status">
            Log in on the launcher page to keep a level and a ranked standing.
          </p>
        ) : (
          <Level />
        )}
      </div>
    </DockWindow>
  );
}
