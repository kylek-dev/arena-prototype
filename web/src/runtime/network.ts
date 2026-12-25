// The browser end of a network match (ADR 0044, Phase 5): owns the
// WebSocket, greets the server, reconnects with backoff and remembers the
// ticket so a dropped connection, reload or closed tab can rejoin.
//
// Browsers pause a background tab's animation frames, and with them the
// whole engine. So this link does not depend on the engine: it sends the
// `Hello` itself when a socket opens (keeping the seat while the tab is in
// the background or still loading) and reads the server's two-byte `Error`
// frames itself (stopping on a final error even while paused). Everything
// else is the engine's: it reads `[generation, ...frames]` each frame, sends
// inputs and pings back, and reports the match status.

import type { Appearance } from "../domain/appearance";
import {
  backoffMs,
  encodeHello,
  encodeRestyle,
  encodeSetClass,
  encodeSetLook,
  encodeSetStats,
  endsLink,
  isAppearances,
  isCosmetics,
  isMemberRelay,
  isExpired,
  isHandles,
  isTags,
  isCountdown,
  isFreeCastsSpent,
  isLoading,
  isWelcome,
  parseJoinFragment,
  parseStatus,
  parseTicket,
  serverError,
  type LinkState,
  type MatchTicket,
} from "../domain/network";
import {
  appearance,
  beforeMatch,
  customizerVisible,
  enterArena,
  ownLookLive,
  remoteAppearances,
} from "../state/appearance";
import { classById } from "../domain/classes";
import type { StatBuild } from "../domain/stats";
import { classChoice } from "../state/class-choice";
import { buildOf, statBuilds } from "../state/stat-builds";
import { remoteHandles, remoteTags } from "../state/network";
import { createStore } from "../state/store";

type SocketLike = {
  binaryType: string;
  readyState: number;
  onopen: (() => void) | null;
  onclose: (() => void) | null;
  onerror: (() => void) | null;
  onmessage: ((event: { data: unknown }) => void) | null;
  send(data: Uint8Array): void;
  close(): void;
};
type StorageLike = Pick<Storage, "getItem" | "setItem" | "removeItem">;
export type LinkDeps = {
  createSocket(url: string): SocketLike;
  now(): number;
  setTimer(run: () => void, ms: number): unknown;
  clearTimer(id: unknown): void;
  /** Per tab: survives a reload, so the tab rejoins by itself. */
  tab: StorageLike | null;
  /** Per browser: remembers the last match for an offered rejoin. */
  device: StorageLike | null;
  /** Optional saved look. A match locks it on join and sends it in each
   * `Hello`; a hub world gets the current one in each `Hello` and again
   * whenever it changes (`lookChanged`; ADR 0057 amended 2026-12-17). */
  appearance?: () => Appearance | null;
  /** Optional hook called synchronously whenever a match link ends or resets. */
  onReset?: () => void;
  /** The wire index of the class this player chose (ADR 0128): sent to a
   * hub world in each `Hello` and whenever the choice changes
   * (`classChanged`), so the player plays it there at once. `null` sends
   * nothing. */
  playClass?: () => number | null;
  /** The chosen class's stat points (ADR 0168): sent to a hub world in each
   * `Hello`, after every class change and whenever they change
   * (`statsChanged`). `null` sends nothing: the default build. */
  stats?: () => StatBuild | null;
};

const TAB_KEY = "arena.match";
const DEVICE_KEY = "arena.lastMatch";
/** Frames held while the engine is not reading (a background tab) before
 * dropping the oldest. The `Welcome` is always kept: it says which seat this is. */
const MAX_QUEUED = 512;
const OPEN = 1;

function load(storage: StorageLike | null, key: string, now: number) {
  try {
    const stored = storage?.getItem(key);
    const ticket = stored ? parseTicket(JSON.parse(stored)) : null;
    return ticket && !isExpired(ticket, now) ? ticket : null;
  } catch {
    return null;
  }
}
function store(storage: StorageLike | null, key: string, ticket: MatchTicket | null) {
  try {
    if (ticket) storage?.setItem(key, JSON.stringify(ticket));
    else storage?.removeItem(key);
  } catch {
    // Storage can be unavailable (private modes); the match still runs.
  }
}

export function createLink(deps: LinkDeps) {
  const state = createStore<LinkState>({
    phase: "idle",
    attempt: 0,
    ended: null,
    status: null,
  });
  let ticket: MatchTicket | null = null;
  let lockedLook: Appearance | null = null;
  /** The look frame this socket's server last heard (hub worlds), so an
   * unchanged look is not sent again. */
  let sentLook: string | null = null;
  let socket: SocketLike | null = null;
  let generation = 0;
  let opened = 0;
  let queue: Uint8Array[] = [];
  let timer: unknown = null;

  const update = (patch: Partial<LinkState>) => state.set({ ...state.get(), ...patch });
  const stopTimer = () => {
    if (timer !== null) deps.clearTimer(timer);
    timer = null;
  };
  const dropSocket = () => {
    if (!socket) return;
    socket.onopen = socket.onclose = socket.onerror = socket.onmessage = null;
    try {
      socket.close();
    } catch {
      // Already closed.
    }
    socket = null;
    generation = 0;
    queue = [];
  };
  const end = (reason: string | null) => {
    stopTimer();
    dropSocket();
    // The link is over: a socket that already closed may have left its
    // generation and last frames for the engine. Nobody reads them now, and
    // a later join must not hand them to the engine as the new match's
    // (its final `MatchOver` would end the new match at once).
    generation = 0;
    queue = [];
    ticket = null;
    lockedLook = null;
    sentLook = null;
    deps.onReset?.();
    store(deps.tab, TAB_KEY, null);
    // The seat is gone for good: do not offer it again later. A seat taken
    // by another tab still exists, so it stays on offer ("Play here").
    if (reason !== null && reason !== "Replaced") store(deps.device, DEVICE_KEY, null);
    update({
      phase: reason === null ? "idle" : "ended",
      ended: reason,
      attempt: 0,
      ...(reason === null ? { spectator: false } : {}),
    });
  };
  const connect = () => {
    stopTimer();
    if (!ticket) return;
    if (isExpired(ticket, deps.now())) return end("expired");
    dropSocket();
    let next: SocketLike;
    try {
      next = deps.createSocket(ticket.server);
    } catch {
      return retry();
    }
    socket = next;
    let lastError: string | null = null;
    next.binaryType = "arraybuffer";
    next.onopen = () => {
      opened += 1;
      generation = opened;
      // Frames from an older socket are stale once a new one is open.
      queue = [];
      // A hub world seats the player as the chosen class from the start
      // with its stat points (ADR 0128, ADR 0168); a match is never told:
      // it plays what its ticket names. A hub world also gets the look
      // as it is now, a match the one locked on joining.
      if (ticket) {
        const look = liveWorld() ? currentLook() : lockedLook;
        sentLook = look ? lookKey(look) : null;
        next.send(
          encodeHello(
            ticket.ticket,
            look,
            undefined,
            ticket.world ? chosenClass() : null,
            ticket.world ? chosenStats() : null,
          ),
        );
      }
      update({ phase: "open", attempt: 0 });
    };
    next.onmessage = (event) => {
      if (!(event.data instanceof ArrayBuffer)) return;
      const frame = new Uint8Array(event.data);
      lastError = serverError(frame) ?? lastError;
      // Only the newest per-seat relay of each kind matters; replace any
      // queued older copy.
      for (const relay of [isAppearances, isHandles, isTags, isCosmetics, isLoading]) {
        if (!relay(frame)) continue;
        const existing = queue.findIndex((queued) => relay(queued));
        if (existing >= 0) queue.splice(existing, 1);
      }
      queue.push(frame);
      if (queue.length > MAX_QUEUED) {
        const oldest = queue.findIndex(
          (queued) =>
            !isWelcome(queued) &&
            !isAppearances(queued) &&
            !isHandles(queued) &&
            !isTags(queued) &&
            !isCosmetics(queued) &&
            !isCountdown(queued) &&
            !isFreeCastsSpent(queued) &&
            !isLoading(queued) &&
            !isMemberRelay(queued),
        );
        // When every queued frame must be kept, none is dropped.
        if (oldest >= 0) queue.splice(oldest, 1);
      }
    };
    next.onclose = next.onerror = () => {
      if (socket !== next) return;
      next.onopen = next.onclose = next.onerror = next.onmessage = null;
      socket = null;
      // The generation stays until the engine has read this socket's last
      // frames; a new socket replaces it when it opens.
      if (endsLink(lastError)) end(lastError);
      else retry();
    };
    update({ phase: state.get().attempt ? "reconnecting" : "connecting" });
  };
  /** Tells a hub world the chosen class (ADR 0128); a match is never told
   * (it plays the class its ticket names). */
  const chosenClass = () => deps.playClass?.() ?? null;
  const sendClass = (to: SocketLike) => {
    if (!ticket?.world) return;
    const index = chosenClass();
    const frame = index === null ? null : encodeSetClass(index);
    if (!frame) return;
    to.send(frame);
    // The world keeps the last build over a class change (ADR 0168): each
    // class has its own, so it follows.
    sendStats(to);
  };
  /** Tells a hub world the chosen class's stat points (ADR 0168); a match
   * is never told. */
  const chosenStats = () => deps.stats?.() ?? null;
  const sendStats = (to: SocketLike) => {
    if (!ticket?.world) return;
    const build = chosenStats();
    const frame = build ? encodeSetStats(build) : null;
    if (frame) to.send(frame);
  };
  /** A hub world (not watching): the player's look changes there live
   * (ADR 0057 amended 2026-12-17); a match keeps the look locked at join. */
  const liveWorld = () => Boolean(ticket?.world && !ticket.spectator);
  const currentLook = () => deps.appearance?.() ?? null;
  const lookKey = (look: Appearance) => encodeSetLook(look)?.join(",") ?? null;
  const sendLook = (to: SocketLike) => {
    if (!liveWorld()) return;
    const look = currentLook();
    const frame = look ? encodeSetLook(look) : null;
    if (!frame) return;
    const key = frame.join(",");
    if (key === sentLook) return;
    sentLook = key;
    to.send(frame);
  };
  const retry = () => {
    if (!ticket || timer !== null) return;
    const attempt = state.get().attempt;
    update({ phase: "reconnecting", attempt: attempt + 1 });
    timer = deps.setTimer(connect, backoffMs(attempt));
  };

  return {
    state,
    /** Joins (or rejoins) a seat, remembering it for this tab and device. */
    join(next: MatchTicket) {
      end(null);
      ticket = next;
      lockedLook = next.spectator ? null : (deps.appearance?.() ?? null);
      // A hub world is never resumed: the door places each page afresh.
      if (!next.world) {
        store(deps.tab, TAB_KEY, next);
        store(deps.device, DEVICE_KEY, next);
      }
      update({
        phase: "connecting",
        attempt: 0,
        ended: null,
        spectator: Boolean(next.spectator),
        world: Boolean(next.world),
        status: null,
      });
      connect();
    },
    /** Leaves the match on this tab; the device still offers a rejoin while the match is live. */
    leave() {
      if (state.get().status?.phase === "finished") store(deps.device, DEVICE_KEY, null);
      end(null);
    },
    /** Closes the socket without forgetting the match (runtime teardown). */
    dispose() {
      stopTimer();
      dropSocket();
      ticket = null;
    },
    /** This tab's match after a reload, if it has one. */
    resumable(): MatchTicket | null {
      return load(deps.tab, TAB_KEY, deps.now());
    },
    /** The last match joined on this device, for an offered rejoin. */
    remembered(): MatchTicket | null {
      return load(deps.device, DEVICE_KEY, deps.now());
    },
    /** The engine's per-frame read: empty without a match. */
    read(): unknown[] {
      if (!ticket) return [];
      const frames = queue;
      queue = [];
      return [generation, ...frames];
    },
    send(frame: Uint8Array) {
      if (socket?.readyState === OPEN) socket.send(frame);
    },
    /** The player chose another class: a hub world hears it at once. */
    classChanged() {
      if (socket?.readyState === OPEN) sendClass(socket);
    },
    /** The player changed their stat points: a hub world plays them at once. */
    statsChanged() {
      if (socket?.readyState === OPEN) sendStats(socket);
    },
    /** The player changed their look: a hub world hears it at once (ADR
     * 0057 amended 2026-12-17); a match keeps the look locked at join. */
    lookChanged() {
      if (socket?.readyState === OPEN) sendLook(socket);
    },
    /** The door's fresh hub ticket after the player changed their display
     * name, title or weapon glows (ADR 0151): the world shows them at once,
     * and a reconnect presents it. A match keeps what it locked at join. */
    restyle(ticketHex: string) {
      if (!ticket || !liveWorld()) return;
      const frame = encodeRestyle(ticketHex);
      if (!frame) return;
      ticket = { ...ticket, ticket: ticketHex };
      if (socket?.readyState === OPEN) socket.send(frame);
    },
    /** The engine's status report; a final error ends the link. */
    onStatus(raw: unknown) {
      const status = parseStatus(raw);
      if (!status) return;
      update({ status });
      if (status.phase === "closed" && endsLink(status.error)) end(status.error);
    },
  };
}
export type Link = ReturnType<typeof createLink>;

/** Reads a development join link from the address bar and removes it, so
 * the ticket does not linger in the visible URL, history or later shares. */
export function takeJoinFragment(win: Window = window) {
  const ticket = parseJoinFragment(win.location.hash);
  if (win.location.hash.includes("ticket="))
    win.history.replaceState(null, "", win.location.pathname + win.location.search);
  return ticket;
}

/** A join link pasted into an already open tab changes only the fragment,
 * which does not reload the page; join it anyway. */
export function installJoinLinks(link: Link, win: Window = window) {
  const onHash = () => {
    const ticket = takeJoinFragment(win);
    if (ticket) {
      if (beforeMatch.get() || customizerVisible.get()) enterArena(() => {});
      link.join(ticket);
    }
  };
  win.addEventListener("hashchange", onHash);
  return () => win.removeEventListener("hashchange", onHash);
}

/** How long a class choice must stand before a hub world is told it. */
const CLASS_SETTLE_MS = 300;
/** How long stat points must stand before a hub world is told them. */
const STATS_SETTLE_MS = 300;
/** How long a look must stand before a hub world is told it: a slider
 * dragged or colours clicked through send only where they stop. The player
 * sees their own look at once. */
export const LOOK_SETTLE_MS = 300;

/** Whether `state` is a live hub world link this player plays in: their
 * own look then shows as they change it (ADR 0057 amended 2026-12-17). */
export function ownsLiveLook(state: LinkState) {
  return (
    Boolean(state.world) && !state.spectator && state.phase !== "idle" && state.phase !== "ended"
  );
}

export function browserLink() {
  const safe = (get: () => Storage) => {
    try {
      return get();
    } catch {
      return null;
    }
  };
  const link = createLink({
    createSocket: (url) => new WebSocket(url) as unknown as SocketLike,
    now: () => Date.now(),
    setTimer: (run, ms) => window.setTimeout(run, ms),
    clearTimer: (id) => window.clearTimeout(id as number),
    tab: safe(() => window.sessionStorage),
    device: safe(() => window.localStorage),
    appearance: () => appearance.get(),
    onReset: () => {
      remoteAppearances.set(null);
      remoteHandles.set(null);
      remoteTags.set(null);
    },
    playClass: () => classById(classChoice.get())?.index ?? null,
    stats: () => buildOf(classChoice.get()),
  });
  // A hub world swaps the player's class as soon as it is chosen (ADR
  // 0128). Arrow keys choose as they move (the radio pattern): tell it once
  // the choice settles, so passing classes are not each played.
  let settle: ReturnType<typeof setTimeout> | undefined;
  const stopClass = classChoice.subscribe(() => {
    clearTimeout(settle);
    settle = setTimeout(() => link.classChanged(), CLASS_SETTLE_MS);
  });
  // Points are clicked in one by one (ADR 0168): told where they stop.
  let statSettle: ReturnType<typeof setTimeout> | undefined;
  const stopStats = statBuilds.subscribe(() => {
    clearTimeout(statSettle);
    statSettle = setTimeout(() => link.statsChanged(), STATS_SETTLE_MS);
  });
  // A hub world shows a changed look to everyone (ADR 0057 amended
  // 2026-12-17), once it settles; the player's own fighter shows it at once.
  let lookSettle: ReturnType<typeof setTimeout> | undefined;
  const stopLook = appearance.subscribe(() => {
    clearTimeout(lookSettle);
    lookSettle = setTimeout(() => link.lookChanged(), LOOK_SETTLE_MS);
  });
  const live = () => ownLookLive.set(ownsLiveLook(link.state.get()));
  live();
  const stopLive = link.state.subscribe(live);
  return {
    ...link,
    dispose() {
      clearTimeout(settle);
      clearTimeout(statSettle);
      clearTimeout(lookSettle);
      stopClass();
      stopStats();
      stopLook();
      stopLive();
      ownLookLive.set(false);
      link.dispose();
    },
  };
}
