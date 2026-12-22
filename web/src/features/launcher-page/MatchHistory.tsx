import { Text } from "@radix-ui/themes";
import { useEffect } from "react";
import {
  durationText,
  endedText,
  kindText,
  ratingText,
  record,
  sides,
  standingText,
  type HistoryMatch,
  type HistoryPlayer,
} from "../../domain/match-history";
import { loadHistory, matchHistory } from "../../state/match-history";
import { useStore } from "../../state/store";

const number = new Intl.NumberFormat();

/** One team's rows in a match's score table. */
function Team({ label, players }: { label: string; players: HistoryPlayer[] }) {
  return (
    <tbody>
      <tr className="history-team">
        <th colSpan={5} scope="colgroup">
          {label}
        </th>
      </tr>
      {players.map((player, index) => (
        <tr key={player.handle ?? `seat-${index}`} className={player.me ? "history-me" : undefined}>
          <th scope="row">
            {player.handle ?? "Unknown player"}
            {player.left && (
              <Text size="1" color="gray">
                {" "}
                (left)
              </Text>
            )}
          </th>
          <td>{number.format(player.damageDone)}</td>
          <td>{number.format(player.healingDone)}</td>
          <td>{number.format(player.damageTaken)}</td>
          <td>{player.killingBlows}</td>
        </tr>
      ))}
    </tbody>
  );
}

function Match({ match, now }: { match: HistoryMatch; now: number }) {
  const { mine, theirs } = sides(match);
  const opponents = theirs.map((p) => p.handle ?? "Unknown player").join(", ");
  return (
    <details className={`history-match history-${match.standing}`}>
      <summary>
        <span className="history-standing">{standingText(match.standing)}</span>
        <span className="history-mode">
          {match.mode} · {match.ranked ? "Ranked" : kindText(match.kind)}
          {match.rating && <span className="history-rating"> · {ratingText(match.rating)}</span>}
        </span>
        <span className="history-against">vs {opponents}</span>
        <span className="history-length">{durationText(match.seconds)}</span>
        <span className="history-when">{endedText(match.ended, now)}</span>
      </summary>
      <table className="history-scores">
        <thead>
          <tr>
            <th scope="col">Player</th>
            <th scope="col">Damage</th>
            <th scope="col">Healing</th>
            <th scope="col">Taken</th>
            <th scope="col">Kills</th>
          </tr>
        </thead>
        <Team label="Your team" players={mine} />
        <Team label="Opponents" players={theirs} />
      </table>
    </details>
  );
}

/** The logged-in player's newest matches (ADR 0087), newest first. */
export function MatchHistory() {
  const state = useStore(matchHistory, (h) => h);
  useEffect(() => {
    void loadHistory();
  }, []);
  const now = Date.now() / 1000;
  if (state.status === "unavailable")
    return (
      <Text size="2" color="gray" role="status">
        Match history cannot be loaded at the moment.
      </Text>
    );
  if (state.status !== "ready" && state.matches.length === 0)
    return (
      <Text size="2" color="gray" role="status">
        Loading your matches.
      </Text>
    );
  if (state.matches.length === 0)
    return (
      <Text size="2" color="gray" role="status">
        No matches yet. Finished matches you play while logged in appear here.
      </Text>
    );
  const tally = record(state.matches);
  return (
    <div className="history">
      <Text size="2" className="history-record">
        Last {state.matches.length} {state.matches.length === 1 ? "match" : "matches"}: {tally.won}{" "}
        won, {tally.lost} lost{tally.draw ? `, ${tally.draw} drawn` : ""}
      </Text>
      <div className="history-list" role="list" aria-label="Matches">
        {state.matches.map((match) => (
          <div role="listitem" key={match.id}>
            <Match match={match} now={now} />
          </div>
        ))}
      </div>
    </div>
  );
}
