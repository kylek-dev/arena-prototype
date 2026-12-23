import { inMatch as inMatchOf } from "../../domain/network";
import { Tabs } from "@radix-ui/themes";
import { Button } from "../../ui/Button";
import { useEffect, useState } from "react";
import {
  IDLE_QUEUE,
  QUEUE_MODES,
  modeLabel,
  noticeText,
  normalizeCode,
  queueBlocked,
  queueId,
} from "../../domain/matchmaking";
import { bracketStanding, type RankStanding, standingText } from "../../domain/ranked";
import { LOADING_ACCOUNT } from "../../runtime/account";
import { accountService } from "../../state/account";
import { loadRanked, ranked as rankedStandings, rankedChosen } from "../../state/ranked";
import type { LinkState } from "../../domain/network";
import { dispatch, input } from "../../runtime/commands";
import type { Queue } from "../../runtime/matchmaking";
import { customizerVisible } from "../../state/appearance";
import { matchQueue, networkLink } from "../../state/network";
import { customLobbyVisible, engine, setPanel } from "../../state/session";
import { createStore, useStore } from "../../state/store";
import { playTab, playWindowVisible, type PlayTab } from "../../state/windows";
import { DockWindow } from "../../ui/DockWindow";
import { Hint } from "../../ui/Tooltip";
import { OUT_OF_HUB } from "../../domain/hub";
import { enterHub, leaveHub } from "../../runtime/hub";
import { ChosenClass, ClassPicker } from "../class-picker/ClassPicker";

const NO_LINK = createStore<LinkState>({ phase: "idle", attempt: 0, ended: null, status: null });
const NO_QUEUE = createStore(IDLE_QUEUE);
const NO_HUB = createStore(OUT_OF_HUB);
const NO_ACCOUNT = createStore(LOADING_ACCOUNT);

const TABS: readonly { id: PlayTab; label: string; hint: string }[] = [
  { id: "practice", label: "Practice", hint: "Practice against stationary opponents." },
  { id: "queue", label: "Queue", hint: "Join a public queue for 1v1, 2v2 or 3v3." },
  { id: "host", label: "Host", hint: "Host or join a private custom match." },
  { id: "class", label: "Class", hint: "Choose the class you play in queues and custom matches." },
];
/** Refusals answered in this window; the queue bar reports the rest. */
const REFUSALS = new Set([
  "not_leader",
  "party_too_big",
  "party_busy",
  "in_lobby",
  "no_such_lobby",
  "lobby_full",
  "rate_limited",
  "ranked_unavailable",
  "ranked_needs_account",
  "ranked_locked",
  "unknown_class",
  "class_unavailable",
  "class_custom_only",
  "party_class_custom_only",
]);

/** The chosen class, with a way to the Class tab (ADR 0097). */
function ClassLine() {
  return (
    <div className="play-row play-class kit-well" role="group" aria-label="Your class">
      <ChosenClass />
      <Button size="1" variant="soft" color="gray" onClick={() => playTab.set("class")}>
        Change
      </Button>
    </div>
  );
}

/** The Class tab: the picker, for the next queue, lobby or challenge. */
function ClassTab() {
  return (
    <div className="play-tab stack">
      <p className="play-status">
        Your class changes at once in the hub and in practice, so you can set up its action bars and
        keys there: each class keeps its own. Queues, custom matches and challenges play it from
        your next match.
      </p>
      <ClassPicker />
    </div>
  );
}

function Practice() {
  const size = useStore(engine, (s) => s?.teamSize ?? 1);
  const queue = useStore(matchQueue, (q) => q);
  const hub = useStore(queue?.hub ?? NO_HUB, (h) => h.status);
  if (hub !== "out")
    return (
      <div className="play-tab stack">
        <p className="play-status">
          {hub === "in" ? "You are in the hub." : "Entering the hub."} Practice takes you to the
          arena against stationary opponents.
        </p>
        <Hint className="kit-tooltip" text="Leave the hub and start a practice round in the arena.">
          <Button
            variant="soft"
            onClick={() => {
              leaveHub();
              dispatch("reset");
            }}
          >
            Practice in the arena
          </Button>
        </Hint>
      </div>
    );
  return (
    <div className="play-tab stack">
      {queue && (
        <Hint className="kit-tooltip" text="Return to the hub, where the other players are.">
          <Button onClick={() => enterHub()}>Return to the hub</Button>
        </Hint>
      )}
      <label className="play-field">
        <span>Practice mode</span>
        <select
          value={size}
          onChange={(event) => {
            const next = Number(event.target.value);
            dispatch("reset");
            input.teamSize = next;
          }}
        >
          <option value="1">1v1</option>
          <option value="2">2v2</option>
          <option value="3">3v3</option>
        </select>
      </label>
      <Hint className="kit-tooltip" text="Start a new practice round with the selected team size.">
        <Button variant="soft" color="gray" onClick={() => dispatch("reset")}>
          Reset practice
        </Button>
      </Hint>
    </div>
  );
}

/** Unranked or ranked queues (ADR 0089). */
function RankedSwitch({ ranked }: { ranked: boolean }) {
  return (
    <div className="play-ranked-switch kit-well" role="radiogroup" aria-label="Queue type">
      {[
        { id: false, label: "Unranked", hint: "Open to everyone, guests included." },
        { id: true, label: "Ranked", hint: "Rated matches with tiers. Needs an account." },
      ].map((option) => (
        <Hint className="kit-tooltip" key={option.label} text={option.hint}>
          <button
            type="button"
            role="radio"
            className="kit-pick"
            aria-checked={ranked === option.id}
            onClick={() => rankedChosen.set(option.id)}
          >
            {option.label}
          </button>
        </Hint>
      ))}
    </div>
  );
}

/** A ranked bracket's tier and points, or its placement matches as squares. */
function BracketStanding({ standing }: { standing: RankStanding | undefined }) {
  if (!standing) return <span className="play-bracket-standing" />;
  const view = bracketStanding(standing);
  if (view.kind === "placed")
    return (
      <span className="play-bracket-standing">
        <span className="play-bracket-tier">{view.tier}</span>
        <span className="play-bracket-points">{view.points} points</span>
      </span>
    );
  return (
    <span className="play-bracket-standing">
      <span className="play-bracket-tier">{view.done === 0 ? "Unrated" : "Placements"}</span>
      <span
        className="play-bracket-pips"
        role="img"
        aria-label={`${view.done} of ${view.total} placement matches played`}
      >
        {Array.from({ length: view.total }, (_, i) => (
          <span key={i} data-done={i < view.done || undefined} />
        ))}
      </span>
    </span>
  );
}

function QueueTab({ queue }: { queue: Queue }) {
  const state = useStore(queue.state, (s) => s);
  const party = state.party?.code ? state.party : null;
  const searching = state.phase !== "idle";
  const notice = REFUSALS.has(state.notice ?? "") ? noticeText(state.notice) : null;
  const ranked = useStore(rankedChosen, (r) => r);
  const account = useStore(accountService, (a) => a);
  const me = useStore(account?.state ?? NO_ACCOUNT, (s) => s.me);
  // Unknown while the account loads; ranked refuses then, and says why.
  const loggedIn = me ? !!me.account : undefined;
  const standings = useStore(rankedStandings, (r) => r.standings);
  // A queue chosen here closes the window once the search starts (the
  // queue bar shows it); a refusal keeps it open to explain.
  const [asked, setAsked] = useState(false);
  useEffect(() => {
    if (!asked) return;
    if (state.phase !== "idle") {
      setAsked(false);
      playWindowVisible.set(false);
    } else if (state.notice) setAsked(false);
  }, [asked, state.phase, state.notice]);
  // The standings are read when ranked shows, and again after each rating change.
  useEffect(() => {
    if (ranked && loggedIn) void loadRanked();
  }, [ranked, loggedIn, state.rated]);
  return (
    <div className="play-tab stack">
      {party && (
        <div className="play-row" role="group" aria-label="Party">
          <span>
            You are in a party of {party.members}.{" "}
            {party.leader ? "You lead the party." : "Another member leads the party."}
          </span>
          <Button
            size="1"
            variant="soft"
            color="gray"
            disabled={searching}
            onClick={() => queue.leaveParty()}
          >
            Leave party
          </Button>
        </div>
      )}
      {/* Every member's own class counts, so members see it too. */}
      {!state.lobby && <ClassLine />}
      {state.lobby ? (
        <p className="play-status">
          Public queues are unavailable while you are in a custom lobby.
        </p>
      ) : searching && state.mode ? (
        <>
          <p className="play-status" role="status">
            {state.phase === "ready"
              ? "A match has been found. Accept it to continue."
              : `Searching for a ${modeLabel(state.mode)} match.`}
          </p>
          {state.phase === "queued" && (
            <Button variant="soft" color="gray" onClick={() => queue.cancel()}>
              Leave queue
            </Button>
          )}
        </>
      ) : party && !party.leader ? (
        <p className="play-status">The party leader selects the queue.</p>
      ) : (
        <>
          <RankedSwitch ranked={ranked} />
          {ranked && (
            <p className="play-season">
              {loggedIn === false ? (
                "Log in on the launcher page to play ranked."
              ) : standings ? (
                <>
                  <span className="play-season-name">{standings.season.name}</span>
                  <span>Ratings never decay</span>
                </>
              ) : (
                "Rated matches, with five placement matches per bracket."
              )}
            </p>
          )}
          <div className="play-queue-modes">
            {QUEUE_MODES.map((mode) => {
              const id = queueId(mode.id, ranked);
              const blocked = queueBlocked(state, id, loggedIn);
              const standing = ranked
                ? standings?.brackets.find((bracket) => bracket.mode === mode.id)
                : undefined;
              return (
                <Hint
                  className="kit-tooltip"
                  key={id}
                  text={blocked ?? (ranked ? `Ranked: ${mode.hint}` : mode.hint)}
                >
                  <button
                    type="button"
                    className="play-bracket kit-button kit-choice"
                    aria-disabled={blocked ? true : undefined}
                    aria-label={
                      ranked
                        ? `Ranked ${mode.label}${standing ? `, ${standingText(standing)}` : ""}`
                        : mode.label
                    }
                    onClick={() => {
                      if (blocked) return;
                      setAsked(true);
                      queue.queue(id);
                    }}
                  >
                    <span className="play-bracket-size">{mode.label}</span>
                    <span className="play-bracket-body">
                      <span className="play-bracket-party">
                        {mode.maxParty === 1 ? "Solo" : `Solo or a party of ${mode.maxParty}`}
                      </span>
                    </span>
                    {ranked && <BracketStanding standing={standing} />}
                  </button>
                </Hint>
              );
            })}
          </div>
        </>
      )}
      {notice && (
        <p className="play-notice" role="status">
          {notice}
        </p>
      )}
    </div>
  );
}

function HostTab({ queue }: { queue: Queue }) {
  const state = useStore(queue.state, (s) => s);
  const [code, setCode] = useState("");
  const lobby = state.lobby;
  const searching = state.phase !== "idle";
  const notice = REFUSALS.has(state.notice ?? "") ? noticeText(state.notice) : null;
  const join = () => {
    if (normalizeCode(code) && queue.joinLobby(code)) setCode("");
  };
  return (
    <div className="play-tab stack">
      {lobby ? (
        <>
          <p className="play-status">
            Custom lobby <strong className="party-code">{lobby.code}</strong>,{" "}
            {modeLabel(lobby.mode)}, {lobby.members.length}{" "}
            {lobby.members.length === 1 ? "player" : "players"}.
          </p>
          <div className="party-actions">
            <Button
              onClick={() => {
                setPanel(null);
                customizerVisible.set(false);
                customLobbyVisible.set(true);
              }}
            >
              Open lobby
            </Button>
            <Button
              variant="soft"
              color="gray"
              onClick={() => {
                customLobbyVisible.set(false);
                queue.leaveLobby();
              }}
            >
              Leave lobby
            </Button>
          </div>
        </>
      ) : (
        <>
          <ClassLine />
          <Hint
            className="kit-tooltip"
            text="Create a private lobby. You choose the teams, team size and round limit."
          >
            <Button disabled={searching} onClick={() => queue.createLobby("1v1")}>
              Host custom match
            </Button>
          </Hint>
          <label className="play-field">
            <span>Lobby code</span>
            <span className="play-join">
              <input
                value={code}
                maxLength={12}
                placeholder="ABC123"
                aria-label="Custom lobby code"
                autoComplete="off"
                spellCheck={false}
                disabled={searching}
                onChange={(event) => setCode(event.target.value.toUpperCase())}
                onKeyDown={(event) => event.key === "Enter" && join()}
              />
              <Button variant="surface" disabled={searching || !normalizeCode(code)} onClick={join}>
                Join
              </Button>
            </span>
          </label>
        </>
      )}
      {notice && (
        <p className="play-notice" role="status">
          {notice}
        </p>
      )}
    </div>
  );
}

/** P: Play, with Practice, Queue, Host and Class tabs on its top edge. */
export function PlayWindow() {
  const tab = useStore(playTab, (t) => t);
  const queue = useStore(matchQueue, (q) => q);
  const link = useStore(networkLink, (l) => l);
  const inMatch = useStore(link?.state ?? NO_LINK, inMatchOf);
  useStore(queue?.state ?? NO_QUEUE, (s) => s.phase);

  return (
    // Clicking tabs and buttons leaves the keys with the game; only its text
    // field (the lobby code) takes them, as every text field does.
    <DockWindow
      title="Play"
      keyboardOwner={false}
      close={() => playWindowVisible.set(false)}
      className="play-window kit-tabbed"
    >
      <Tabs.Root
        className="play-tabs"
        value={tab}
        onValueChange={(value) => playTab.set(value as PlayTab)}
      >
        <Tabs.List className="play-tabs-list kit-tabs" aria-label="Play" size="1">
          {TABS.map((entry) => (
            // The tooltip sits inside the trigger: wrapping the trigger would
            // replace its data-state, which draws the active tab's style.
            <Tabs.Trigger key={entry.id} value={entry.id} className="kit-tab">
              <Hint text={entry.hint} className="kit-tooltip">
                <span className="kit-tab-label">{entry.label}</span>
              </Hint>
            </Tabs.Trigger>
          ))}
        </Tabs.List>
        <Tabs.Content value={tab} className="play-tab-panel">
          {tab === "class" ? (
            // A choice for the next match, so it may be made during one.
            <ClassTab />
          ) : inMatch ? (
            <p className="play-status">These options are available outside a match.</p>
          ) : tab === "practice" ? (
            <Practice />
          ) : !queue ? (
            <p className="play-status">Online play is unavailable.</p>
          ) : tab === "queue" ? (
            <QueueTab queue={queue} />
          ) : (
            <HostTab queue={queue} />
          )}
        </Tabs.Content>
      </Tabs.Root>
    </DockWindow>
  );
}
