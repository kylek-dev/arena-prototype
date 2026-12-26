import type { Account } from "./account";
import { createPreferenceSync } from "./preference-sync";
import { persistence, preferences, setPreferences } from "../state/config";
import { preferenceSyncStatus } from "../state/preference-sync";

/** The page's profile sync, following who is logged in. */
export function browserPreferenceSync(account: Account): () => void {
  const sync = createPreferenceSync({
    fetch: (url, init) => fetch(new URL(url, window.location.origin), init),
    storage: {
      getItem: (key) => localStorage.getItem(key),
      setItem: (key, value) => localStorage.setItem(key, value),
      removeItem: (key) => localStorage.removeItem(key),
    },
    preferences: {
      ...preferences,
      // Written at once: the note of what this browser holds is too.
      set(next) {
        setPreferences(next);
        persistence.flush();
      },
    },
    blocked: () => persistence.blocked,
    now: () => Date.now(),
    newId: () => crypto.randomUUID(),
  });
  const show = () => preferenceSyncStatus.set(sync.status.get());
  const stopStatus = sync.status.subscribe(show);
  // Each answer of the door is a new `me`, so a page come back to asks again.
  let last = account.state.get().me;
  const follow = () => {
    const { me } = account.state.get();
    if (me === last) return;
    last = me;
    void sync.follow(me?.account ?? null);
  };
  const stopAccount = account.state.subscribe(follow);
  if (last) void sync.follow(last.account);
  const hidden = () => {
    if (document.visibilityState === "hidden") void sync.flush();
  };
  document.addEventListener("visibilitychange", hidden);
  return () => {
    document.removeEventListener("visibilitychange", hidden);
    stopAccount();
    stopStatus();
    sync.stop();
    preferenceSyncStatus.set("off");
  };
}
