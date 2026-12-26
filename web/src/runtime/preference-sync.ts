// Keeps the settings profiles on the account (ADR 0205). The browser's own
// copy stays the one the game reads, so it starts at once and works logged
// out; this sends it to the front door after changes and brings in what
// another device saved.

import { mergePreferences } from "../domain/preferences/merge";
import { parsePreferences, type Preferences } from "../domain/preferences/schema";
import { createStore } from "../state/store";

export const SYNC_KEY = "arena.preferences-sync.v1";
/** What an account left unsaved when another logged in on this browser. */
const leftKey = (account: string) => `arena.preferences-unsaved.v1.${account}`;
/** Changes go out together, this long after the last. */
export const SAVE_AFTER_MS = 2_000;
export const RETRY_AFTER_MS = 30_000;
/** A page being left may send at most 64 KiB (`keepalive`). */
const KEEPALIVE_MAX = 60_000;

export type SyncStatus =
  /** Logged out, or a door without accounts. */
  | "off"
  | "saving"
  | "saved"
  /** The door did not answer; it is asked again. */
  | "offline"
  /** Both sides' profiles do not fit in one list. */
  | "full"
  /** The account's profiles cannot be read, or the door will not take ours. */
  | "refused";

/** Whose copy this browser holds, and how it stands to the door's. */
type Mark = {
  account: string;
  /** The door's save it comes from; 0 for none. */
  revision: number;
  /** When it was last changed since (this browser's clock), or `null`. */
  changed: number | null;
};
type Remote = { revision: number; preferences: Preferences | null; age: number };
type Answer = Pick<Response, "ok" | "status" | "json">;
type PreferenceStore = {
  get(): Preferences;
  set(next: Preferences): void;
  subscribe(listener: () => void): () => void;
};

export type SyncDeps = {
  fetch(url: string, init?: RequestInit): Promise<Answer>;
  storage: Pick<Storage, "getItem" | "setItem" | "removeItem">;
  /** `set` also saves in this browser. */
  preferences: PreferenceStore;
  /** This browser's saved profiles could not be read: leave the account's
   * alone until the player has decided about them. */
  blocked(): boolean;
  now(): number;
  newId(): string;
};

const record = (value: unknown) =>
  (typeof value === "object" && value !== null ? value : {}) as Record<string, unknown>;
const count = (value: unknown) =>
  typeof value === "number" && Number.isSafeInteger(value) && value >= 0 ? value : null;

function parseMark(raw: string | null): Mark | null {
  try {
    const value = record(JSON.parse(raw ?? "null"));
    const revision = count(value.revision);
    if (typeof value.account !== "string" || revision === null) return null;
    return { account: value.account, revision, changed: count(value.changed) };
  } catch {
    return null;
  }
}

/** The door's answer; throws when it, or the profiles in it, make no sense. */
function parseRemote(body: unknown): Remote {
  const value = record(body);
  const revision = count(value.revision);
  if (revision === null) throw new Error("no revision");
  return {
    revision,
    preferences: typeof value.preferences === "string" ? parsePreferences(value.preferences) : null,
    age: count(value.age) ?? 0,
  };
}

export function createPreferenceSync(deps: SyncDeps) {
  const status = createStore<SyncStatus>("off");
  const read = (key: string) => {
    try {
      return deps.storage.getItem(key);
    } catch {
      return null;
    }
  };
  let mark = parseMark(read(SYNC_KEY));
  let account: string | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let busy = false;
  /** Asked to read or save again while busy. */
  let again: "read" | "save" | null = null;
  let adopting = false;

  const setMark = (next: Mark) => {
    mark = next;
    try {
      deps.storage.setItem(SYNC_KEY, JSON.stringify(next));
    } catch {
      // Full or refused storage: this visit still knows.
    }
  };
  const later = (work: "read" | "save", ms: number) => {
    clearTimeout(timer);
    timer = setTimeout(() => void run(work), ms);
  };
  const changed = () => {
    if (adopting) return;
    // While a frame is dragged this comes many times a second.
    const now = deps.now();
    if (mark && (mark.changed === null || now - mark.changed > 1_000))
      setMark({ ...mark, changed: now });
    if (account === null || deps.blocked()) return;
    status.set("saving");
    // Not yet put together with the account's: read those first.
    later(mark?.account === account ? "save" : "read", SAVE_AFTER_MS);
  };
  const adopt = (next: Preferences) => {
    adopting = true;
    try {
      deps.preferences.set(next);
    } finally {
      adopting = false;
    }
  };

  /** Puts the door's copy and this browser's together. */
  const reconcile = (who: string, remote: Remote) => {
    // Another account's changes wait for it; they are not this one's.
    if (mark && mark.account !== who && mark.changed !== null) {
      try {
        const left = JSON.stringify({ mark, preferences: JSON.stringify(deps.preferences.get()) });
        deps.storage.setItem(leftKey(mark.account), left);
      } catch {
        // No room to keep them.
      }
    }
    if (mark?.account !== who) {
      const left = read(leftKey(who));
      if (left !== null) {
        try {
          const value = record(JSON.parse(left));
          const old = parseMark(JSON.stringify(value.mark));
          if (old?.account === who) {
            adopt(parsePreferences(String(value.preferences)));
            setMark(old);
          }
          deps.storage.removeItem(leftKey(who));
        } catch {
          // Unreadable: the door's copy will do.
        }
      }
    }
    const local = deps.preferences.get();
    const known = mark?.account === who ? mark : null;
    if (remote.revision === 0) {
      setMark({ account: who, revision: 0, changed: known?.changed ?? deps.now() });
      return "save";
    }
    if (known && known.revision === remote.revision)
      return known.changed === null ? "done" : "save";
    // The page asked "have" and was told nothing newer: cannot happen here.
    if (!remote.preferences) throw new Error("no profiles");
    // Unchanged since its last save, or another account's: take the door's.
    if ((known && known.changed === null) || (mark && !known)) {
      adopt(remote.preferences);
      const same = deps.preferences.get() === remote.preferences;
      setMark({ account: who, revision: remote.revision, changed: same ? null : deps.now() });
      return same ? "done" : "save";
    }
    // Both changed. A browser new to the account counts as the older.
    const changedAt = known?.changed ?? null;
    const oursIsNewer = changedAt !== null && deps.now() - changedAt < remote.age * 1000;
    const merged = oursIsNewer
      ? mergePreferences(local, remote.preferences, deps.newId)
      : mergePreferences(remote.preferences, local, deps.newId);
    if (!merged) return "full";
    adopt(merged);
    const same = JSON.stringify(deps.preferences.get()) === JSON.stringify(remote.preferences);
    setMark({ account: who, revision: remote.revision, changed: same ? null : deps.now() });
    return same ? "done" : "save";
  };

  const settle = (outcome: ReturnType<typeof reconcile>) => {
    if (outcome === "done") status.set("saved");
    else if (outcome === "full") status.set("full");
    else again = "save";
  };

  const readDoor = async (who: string) => {
    const have = mark?.account === who ? mark.revision : 0;
    const answer = await deps.fetch(`/api/preferences?have=${have}`, {
      cache: "no-store",
      credentials: "same-origin",
    });
    if (account !== who) return;
    if (!answer.ok) return refused(answer.status);
    let remote: Remote;
    try {
      remote = parseRemote(await answer.json());
    } catch {
      status.set("refused");
      return;
    }
    if (account === who) settle(reconcile(who, remote));
  };

  const saveToDoor = async (who: string) => {
    if (mark?.account !== who || mark.changed === null) return;
    status.set("saving");
    const sent = deps.preferences.get();
    const body = JSON.stringify({ base: mark.revision, preferences: JSON.stringify(sent) });
    const answer = await deps.fetch("/api/preferences", {
      method: "POST",
      credentials: "same-origin",
      headers: { "content-type": "application/json" },
      body,
      keepalive: new Blob([body]).size <= KEEPALIVE_MAX,
    });
    if (account !== who) return;
    if (!answer.ok && answer.status !== 409) return refused(answer.status);
    let remote: Remote;
    try {
      remote = parseRemote(await answer.json());
    } catch {
      status.set("refused");
      return;
    }
    if (account !== who) return;
    if (answer.status === 409) {
      settle(reconcile(who, remote));
      return;
    }
    // Changed again while this was on its way: that goes next.
    const same = deps.preferences.get() === sent;
    setMark({ account: who, revision: remote.revision, changed: same ? null : deps.now() });
    if (same) status.set("saved");
    else again = "save";
  };

  const refused = (code: number) => {
    // Logged out elsewhere, or accounts switched off: the account service
    // finds out by itself.
    if (code === 401 || code === 404) status.set("off");
    else if (code === 403 || code === 413 || code === 422) status.set("refused");
    else {
      status.set("offline");
      later("read", RETRY_AFTER_MS);
    }
  };

  const run = async (work: "read" | "save"): Promise<void> => {
    const who = account;
    if (who === null || deps.blocked()) return;
    if (busy) {
      // Reading also saves what is unsaved, so it stands for both.
      again = again === "read" ? "read" : work;
      return;
    }
    busy = true;
    clearTimeout(timer);
    try {
      await (work === "read" ? readDoor(who) : saveToDoor(who));
    } catch {
      if (account === who) {
        status.set("offline");
        later("read", RETRY_AFTER_MS);
      }
    } finally {
      busy = false;
    }
    if (again) {
      const next = again;
      again = null;
      await run(next);
    }
  };

  const stopPreferences = deps.preferences.subscribe(changed);
  return {
    status,
    /** Who is logged in now; also after each time the page asked, so that a
     * page come back to brings in what another device saved. */
    follow(who: string | null): Promise<void> {
      account = who;
      if (who === null) {
        clearTimeout(timer);
        again = null;
        status.set("off");
        return Promise.resolve();
      }
      if (status.get() === "off") status.set("saving");
      return run("read");
    },
    /** The page is being left: send what waits now. */
    flush(): Promise<void> {
      if (account === null || mark?.account !== account || mark.changed === null)
        return Promise.resolve();
      if (status.get() !== "saving") return Promise.resolve();
      return run("save");
    },
    stop() {
      account = null;
      clearTimeout(timer);
      stopPreferences();
    },
  };
}
export type PreferenceSync = ReturnType<typeof createPreferenceSync>;
