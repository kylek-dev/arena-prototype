import { useEffect } from "react";
import { QUEUE_MODES } from "../../domain/matchmaking";
import { bracketStanding, PLACEMENTS } from "../../domain/ranked";
import { LOADING_ACCOUNT } from "../../runtime/account";
import { accountService } from "../../state/account";
import { inventoryUnseen } from "../../state/progress";
import { loadRanked, ranked } from "../../state/ranked";
import { createStore, useStore } from "../../state/store";
import { inventoryWindowVisible } from "../../state/windows";
import { DockWindow } from "../../ui/DockWindow";
import { Inventory } from "./Inventory";

const NO_ACCOUNT = createStore(LOADING_ACCOUNT);

/** Each bracket's tier and points, or how far its placements are. */
function RankedStandings() {
  const standings = useStore(ranked, (r) => r.standings);
  useEffect(() => {
    void loadRanked();
  }, []);
  if (!standings) return null;
  return (
    <section className="inventory-ranked" aria-label="Ranked">
      <h3>Ranked · {standings.season.name}</h3>
      {QUEUE_MODES.map((mode) => {
        const standing = standings.brackets.find((bracket) => bracket.mode === mode.id);
        const view = standing
          ? bracketStanding(standing)
          : { kind: "placing" as const, done: 0, total: PLACEMENTS };
        const record = standing
          ? `${standing.wins} won · ${standing.losses} lost${standing.draws ? ` · ${standing.draws} drawn` : ""}`
          : "No matches yet";
        return (
          <div key={mode.id} className="inventory-ranked-row">
            <span className="inventory-ranked-mode">{mode.label}</span>
            <span>
              {view.kind === "placed" ? (
                <span className="inventory-ranked-tier">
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
            <span className="inventory-ranked-detail">{record}</span>
          </div>
        );
      })}
    </section>
  );
}

/** I: the account's ranked standings, level, currencies and cosmetics,
 * in game (ADRs 0089, 0090). Opening it clears the new-item marker. */
export function InventoryWindow() {
  const account = useStore(accountService, (a) => a);
  const me = useStore(account?.state ?? NO_ACCOUNT, (s) => s.me);
  useEffect(() => {
    inventoryUnseen.set(false);
  }, []);
  return (
    <DockWindow
      title="Inventory"
      keyboardOwner={false}
      close={() => inventoryWindowVisible.set(false)}
      className="inventory-window"
    >
      {me && !me.account ? (
        <p className="play-status">
          Log in on the launcher page to keep rewards, items and a ranked standing.
        </p>
      ) : (
        <>
          <RankedStandings />
          <Inventory />
        </>
      )}
    </DockWindow>
  );
}
