import { Button } from "../../ui/Button";
import { useEffect, useMemo, useRef, useState, type ReactElement, type ReactNode } from "react";
import {
  friendErrorText,
  groupFriends,
  invitable,
  normalizeHandle,
  presenceLabel,
  type Friend,
} from "../../domain/friends";
import { IDLE_QUEUE, noticeText } from "../../domain/matchmaking";
import { LOADING_ACCOUNT } from "../../runtime/account";
import { NO_FRIENDS, type Friends as FriendsService } from "../../runtime/friends";
import type { Queue } from "../../runtime/matchmaking";
import { accountService, friendsService } from "../../state/account";
import { matchQueue } from "../../state/network";
import { requestChat } from "../../state/chat";
import { holdPopupMenu } from "../../state/popup-menu";
import { blocksGameplay, engine } from "../../state/session";
import { createStore, useStore } from "../../state/store";
import { OUT_OF_HUB } from "../../domain/hub";
import { matches } from "../../domain/search";
import { SearchField } from "../../ui/SearchField";
import "./friends.css";

const NO_ACCOUNT = createStore(LOADING_ACCOUNT);
const NO_LIST = createStore(NO_FRIENDS);
const NO_QUEUE = createStore(IDLE_QUEUE);
const NO_HUB = createStore(OUT_OF_HUB);
const NOBODY: ReadonlySet<string> = new Set();
/** Refusals of an invitation sent from this list. */
const INVITE_REFUSALS = new Set(["no_such_friend", "offline", "unavailable", "not_logged_in"]);
/** How often the shown list is read again for presence. */
export const PRESENCE_POLL_MS = 30_000;
/** The example a player types against. */
const HANDLE_EXAMPLE = "Name#0000";

export type Action = { label: string; run: () => void; danger?: boolean; confirm?: string };

/** The ⋮ menu of a row: its actions, asking once more before a dangerous one. */
export function RowMenu({ handle, actions }: { handle: string; actions: Action[] }) {
  const [open, setOpen] = useState(false);
  const [asking, setAsking] = useState<Action | null>(null);
  /** Where the menu shows: fixed, under the button, so the scrolling window
   * never clips it. */
  const [at, setAt] = useState<{ top?: number; bottom?: number; right: number } | null>(null);
  const root = useRef<HTMLSpanElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLSpanElement>(null);
  const close = (refocus = false) => {
    setOpen(false);
    setAsking(null);
    if (refocus) trigger.current?.focus();
  };
  // The menu leaves the keyboard with the game (keys keep moving and
  // casting; its items are clicked): Escape (through the input router) or a
  // click elsewhere closes it.
  useEffect(() => {
    if (!open) return;
    // A player who reached the menu with Tab gets focus back on its button.
    const release = holdPopupMenu(() => close(!!root.current?.contains(document.activeElement)));
    const away = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) close();
    };
    document.addEventListener("pointerdown", away);
    return () => {
      release();
      document.removeEventListener("pointerdown", away);
    };
  }, [open]);
  return (
    <span
      className="friend-menu"
      ref={root}
      // While open, Escape closes the menu only, not the window (for a
      // player who reached it with Tab).
      data-escape-owner={open ? "true" : undefined}
      onKeyDown={(event) => {
        if (event.key === "Escape" && open) {
          event.stopPropagation();
          close(true);
        }
      }}
    >
      <button
        ref={trigger}
        type="button"
        className="friend-menu-button kit-pick"
        aria-label={`Actions for ${handle}`}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={(event) => {
          if (open) {
            close();
            return;
          }
          const rect = event.currentTarget.getBoundingClientRect();
          const right = Math.max(8, innerWidth - rect.right);
          // Below the button, or above it when the menu would leave the screen.
          const height = actions.length * 32 + 12;
          setAt(
            rect.bottom + 4 + height > innerHeight
              ? { bottom: innerHeight - rect.top + 4, right }
              : { top: rect.bottom + 4, right },
          );
          setOpen(true);
        }}
      >
        ⋮
      </button>
      {open && (
        <span
          ref={list}
          className="friend-menu-list kit-tooltip kit-menu"
          role="menu"
          aria-label={`Actions for ${handle}`}
          style={at ?? undefined}
        >
          {asking ? (
            <>
              <button
                type="button"
                role="menuitem"
                className="danger"
                onClick={() => {
                  asking.run();
                  close();
                }}
              >
                {asking.confirm}
              </button>
              <button type="button" role="menuitem" onClick={() => setAsking(null)}>
                Cancel
              </button>
            </>
          ) : (
            actions.map((action) => (
              <button
                key={action.label}
                type="button"
                role="menuitem"
                className={action.danger ? "danger" : undefined}
                onClick={() => {
                  if (action.confirm) setAsking(action);
                  else {
                    action.run();
                    close();
                  }
                }}
              >
                {action.label}
              </button>
            ))
          )}
        </span>
      )}
    </span>
  );
}

export function Row({
  handle,
  name,
  status,
  presence,
  children,
}: {
  handle: string;
  /** A display name to show first (ADR 0151, the hub's roster); the
   * handle then leads the status line, since display names repeat. */
  name?: string;
  /** Left out where the heading over the row says it. */
  status?: string;
  presence?: string;
  children: ReactNode;
}) {
  const number = handle.lastIndexOf("#");
  // A name that is the handle's own needs saying once.
  const shown = name === handle.slice(0, number) ? undefined : name;
  return (
    <li className="friend">
      <span className={`friend-presence ${presence ?? "none"}`} aria-hidden="true" />
      <span className="friend-name">
        <span className="friend-handle">
          {shown ?? (
            <>
              {handle.slice(0, number)}
              <span className="friend-number">{handle.slice(number)}</span>
            </>
          )}
        </span>
        {(shown || status) && (
          <span className="friend-status">
            {shown ? (status ? `${handle} · ${status}` : handle) : status}
          </span>
        )}
      </span>
      <span className="friend-actions">{children}</span>
    </li>
  );
}

/** A part of the list under its name, with how many are in it; none, no
 * heading either. One list to assistive technology. */
function Part({ title, children }: { title: string; children: ReactElement[] }) {
  if (children.length === 0) return null;
  return (
    <>
      <li role="presentation" className="friend-part">
        <h3>{title}</h3>
        <span>{children.length}</span>
      </li>
      {children}
    </>
  );
}

/** The Add prompt: a player's name and number. */
function AddFriend({ friends, close }: { friends: FriendsService; close: () => void }) {
  const [text, setText] = useState("");
  const [tried, setTried] = useState(false);
  const handle = normalizeHandle(text);
  const run = async (action: "request" | "block") => {
    setTried(true);
    if (!handle) return;
    if (await friends.act(action, handle)) close();
  };
  return (
    <form
      className="friend-add"
      aria-label="Add or block a player"
      onSubmit={(event) => {
        event.preventDefault();
        void run("request");
      }}
    >
      <label className="friend-add-field">
        <span>Player name and number</span>
        <input
          value={text}
          maxLength={21}
          placeholder={HANDLE_EXAMPLE}
          autoComplete="off"
          spellCheck={false}
          // Never from the game (ADR 0166): there the player clicks the field.
          autoFocus={blocksGameplay()}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.stopPropagation();
              close();
            }
          }}
        />
      </label>
      {tried && !handle && (
        <p className="friends-notice" role="alert">
          Enter the player's name and number, for example {HANDLE_EXAMPLE}.
        </p>
      )}
      <div className="friend-add-actions">
        <Button type="button" size="1" variant="soft" color="gray" onClick={close}>
          Cancel
        </Button>
        <Button type="button" size="1" variant="soft" color="red" onClick={() => void run("block")}>
          Block player
        </Button>
        <Button type="submit" size="1">
          Send request
        </Button>
      </div>
    </form>
  );
}

function friendActions(
  friend: Friend,
  friends: FriendsService,
  queue: Queue | null,
  inviting: boolean,
  /** Whether this friend may be challenged now: in this player's hub world
   * and neither of them busy (ADR 0060). */
  challengeable: boolean,
): Action[] {
  const act = (action: Parameters<FriendsService["act"]>[0]) => () =>
    void friends.act(action, friend.handle);
  return [
    ...(queue && invitable(friend) && !inviting
      ? [{ label: "Invite to group", run: () => queue.invite(friend.handle) }]
      : []),
    ...(queue && friend.presence !== "offline"
      ? [
          {
            label: "Whisper",
            // Starts a whisper in the chat field: `/w Name#0000 `.
            run: () => requestChat(`/w ${friend.handle} `),
          },
        ]
      : []),
    ...(queue && challengeable
      ? [{ label: "Challenge to a 1v1", run: () => queue.challenge(friend.handle) }]
      : []),
    { label: "Remove friend", run: act("remove"), danger: true, confirm: "Confirm removal" },
    { label: "Block", run: act("block"), danger: true, confirm: "Confirm block" },
  ];
}

/** The friends list (the F window; social-identity step 4): requests to
 * answer, friends with presence (Invite to group, Whisper, Challenge to a
 * 1v1 for one in this hub world, Remove, Block),
 * requests sent and blocked players, each with its actions in a ⋮ menu, and
 * Add at the bottom. Logged-in players only. */
export function Friends() {
  const account = useStore(accountService, (a) => a);
  const me = useStore(account?.state ?? NO_ACCOUNT, (s) => s.me);
  const friends = useStore(friendsService, (f) => f);
  const state = useStore(friends?.state ?? NO_LIST, (s) => s);
  const queue = useStore(matchQueue, (q) => q);
  const queueState = useStore(queue?.state ?? NO_QUEUE, (s) => s);
  const placed = useStore(queue?.hub ?? NO_HUB, (h) => h.status === "in");
  // Who is in this player's hub world (connected), as one string of
  // lowercase handles: it changes only when they do, not every snapshot.
  const here = useStore(engine, (e) =>
    e?.hub && e.roster
      ? e.roster
          .filter((unit) => unit.tag !== "Player" && !!unit.handle && !unit.disconnected)
          .map((unit) => (unit.handle as string).toLowerCase())
          .join("\n")
      : "",
  );
  const inWorld = useMemo<ReadonlySet<string>>(
    () => (placed && here ? new Set(here.split("\n")) : NOBODY),
    [placed, here],
  );
  const [adding, setAdding] = useState(false);
  const [search, setSearch] = useState("");
  const loggedIn = !!me?.account;
  // Presence changes are not pushed: read the list when it shows and every
  // 30 s while it does (well inside the door's read limit).
  useEffect(() => {
    if (!loggedIn || !friends) return;
    void friends.refresh();
    const timer = window.setInterval(() => void friends.refresh(), PRESENCE_POLL_MS);
    return () => window.clearInterval(timer);
  }, [loggedIn, friends]);
  if (!friends || !me?.account) return null;
  if (!me.handle)
    return (
      <div className="friends" role="group" aria-label="Friends">
        <p className="friends-empty">Choose a player name before adding friends.</p>
      </div>
    );
  const busy = !!state.busy;
  // As the unit menu: not while searching, in a lobby, or already waiting
  // on that friend.
  const free = queueState.phase === "idle" && !queueState.lobby;
  const challengeable = (handle: string) =>
    free &&
    inWorld.has(handle.toLowerCase()) &&
    queueState.challenging?.to.toLowerCase() !== handle.toLowerCase();
  const query = search.trim();
  const found = ({ handle }: { handle: string }) => matches(query, handle);
  const all = state.list ? groupFriends(state.list) : null;
  const groups = all && {
    incoming: all.incoming.filter(found),
    on: all.friends.filter((f) => f.presence !== "offline" && found(f)),
    off: all.friends.filter((f) => f.presence === "offline" && found(f)),
    outgoing: all.outgoing.filter(found),
    blocked: (state.list?.blocked ?? []).filter((handle) => matches(query, handle)),
  };
  // A refused invitation is answered in either list (sent only from the
  // launcher page's; the in-game window may show its answer after entering).
  const inviteRefused =
    queueState.notice && INVITE_REFUSALS.has(queueState.notice)
      ? noticeText(queueState.notice)
      : null;
  const notice = state.error
    ? friendErrorText(state.error)
    : (state.done ??
      inviteRefused ??
      (queueState.inviteSent ? `Invitation sent to ${queueState.inviteSent}.` : null));
  const empty = !!state.list && !state.list.friends.length && !state.list.blocked.length;
  const none = !!groups && !empty && Object.values(groups).every((group) => group.length === 0);
  const friendRow = (friend: Friend) => (
    <Row
      key={friend.handle}
      handle={friend.handle}
      status={
        friend.presence === "online" || friend.presence === "offline"
          ? undefined
          : presenceLabel(friend.presence ?? "offline")
      }
      presence={friend.presence ?? "offline"}
    >
      <RowMenu
        handle={friend.handle}
        actions={friendActions(
          friend,
          friends,
          queue,
          !!queueState.inviting,
          challengeable(friend.handle),
        )}
      />
    </Row>
  );
  const block = (handle: string): Action => ({
    label: "Block",
    run: () => void friends.act("block", handle),
    danger: true,
    confirm: "Confirm block",
  });
  return (
    <div className="friends" role="group" aria-label="Friends">
      {groups && !empty && (
        <SearchField
          className="friends-search"
          label="Search friends"
          value={search}
          onChange={setSearch}
        />
      )}
      <div className="friends-scroll kit-above-divider">
        {state.status === "loading" && !groups && <p className="friends-empty">Loading friends.</p>}
        {state.status === "unavailable" && (
          <p className="friends-empty">The friends list could not be loaded.</p>
        )}
        {empty && <p className="friends-empty">Your friends list is empty.</p>}
        {none && (
          <p className="search-nothing" role="status">
            No player matches “{query}”.
          </p>
        )}
        {groups && !empty && !none && (
          <ul className="friend-list" aria-label="Friends list">
            <Part title="Friend requests">
              {groups.incoming.map((friend) => (
                <Row key={friend.handle} handle={friend.handle}>
                  <Button
                    size="1"
                    className="action-button"
                    disabled={busy}
                    aria-label={`Accept ${friend.handle}`}
                    onClick={() => void friends.act("accept", friend.handle)}
                  >
                    Accept
                  </Button>
                  <Button
                    size="1"
                    variant="surface"
                    color="gray"
                    className="action-button"
                    disabled={busy}
                    aria-label={`Decline ${friend.handle}`}
                    onClick={() => void friends.act("decline", friend.handle)}
                  >
                    Decline
                  </Button>
                  <RowMenu handle={friend.handle} actions={[block(friend.handle)]} />
                </Row>
              ))}
            </Part>
            <Part title="Online">{groups.on.map(friendRow)}</Part>
            <Part title="Offline">{groups.off.map(friendRow)}</Part>
            <Part title="Requests sent">
              {groups.outgoing.map((friend) => (
                <Row key={friend.handle} handle={friend.handle}>
                  <RowMenu
                    handle={friend.handle}
                    actions={[
                      {
                        label: "Withdraw request",
                        run: () => void friends.act("remove", friend.handle),
                      },
                      block(friend.handle),
                    ]}
                  />
                </Row>
              ))}
            </Part>
            <Part title="Blocked">
              {groups.blocked.map((handle) => (
                <Row key={handle} handle={handle}>
                  <RowMenu
                    handle={handle}
                    actions={[{ label: "Unblock", run: () => void friends.act("unblock", handle) }]}
                  />
                </Row>
              ))}
            </Part>
          </ul>
        )}
      </div>
      <div className="friends-foot kit-divided">
        {notice && (
          <div className="friends-notice" role={state.error || inviteRefused ? "alert" : "status"}>
            <span>{notice}</span>
            <button
              type="button"
              className="friends-dismiss"
              aria-label="Dismiss"
              onClick={() => {
                if (state.error || state.done) friends.dismiss();
                else if (inviteRefused) queue?.dismiss();
                else queue?.dismissInviteSent();
              }}
            >
              ×
            </button>
          </div>
        )}
        {adding ? (
          <AddFriend friends={friends} close={() => setAdding(false)} />
        ) : (
          <Button size="2" disabled={busy} onClick={() => setAdding(true)}>
            Add a player
          </Button>
        )}
      </div>
    </div>
  );
}
