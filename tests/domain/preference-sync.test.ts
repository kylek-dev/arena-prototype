import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { mergePreferences } from "../../web/src/domain/preferences/merge";
import {
  initial,
  MAX_PROFILES,
  type Preferences,
  switchClassBars,
} from "../../web/src/domain/preferences/schema";
import {
  createPreferenceSync,
  RETRY_AFTER_MS,
  SAVE_AFTER_MS,
  SYNC_KEY,
} from "../../web/src/runtime/preference-sync";
import { createStore } from "../../web/src/state/store";

/** The door's `/api/preferences`, as `crates/arena-world/src/door/preferences.rs`. */
function fakeDoor() {
  const rows = new Map<string, { revision: number; data: string; saved: number }>();
  const door = {
    rows,
    /** Answer everything with this status instead. */
    fail: null as number | "offline" | null,
    saves: 0,
    reads: 0,
    /** Runs while a save is on its way. */
    during: null as (() => void) | null,
    fetchFor: (account: string) => async (url: string, init?: RequestInit) => {
      if (door.fail === "offline") throw new TypeError("offline");
      const answer = (status: number, body: unknown) => ({
        ok: status < 300,
        status,
        json: async () => body,
      });
      if (door.fail) return answer(door.fail, { error: "x" });
      const row = rows.get(account);
      const shown = (have: number) =>
        !row
          ? { revision: 0 }
          : row.revision === have
            ? { revision: have }
            : {
                revision: row.revision,
                preferences: row.data,
                age: Math.floor((Date.now() - row.saved) / 1000),
              };
      if (init?.method !== "POST") {
        door.reads += 1;
        return answer(200, shown(Number(new URL(url, "http://x").searchParams.get("have"))));
      }
      door.saves += 1;
      door.during?.();
      const { base, preferences } = JSON.parse(String(init.body)) as {
        base: number;
        preferences: string;
      };
      if ((row?.revision ?? 0) !== base) return answer(409, { ...shown(0), error: "changed" });
      rows.set(account, { revision: base + 1, data: preferences, saved: Date.now() });
      return answer(200, { revision: base + 1 });
    },
  };
  return door;
}
type Door = ReturnType<typeof fakeDoor>;

/** One browser: its storage outlives its page. */
function browser(door: Door, start: Preferences = initial()) {
  const kept = new Map<string, string>();
  let saved = start;
  let ids = 0;
  const open = (account: string) => {
    const store = createStore(saved);
    store.subscribe(() => (saved = store.get()));
    const sync = createPreferenceSync({
      fetch: door.fetchFor(account),
      storage: {
        getItem: (key) => kept.get(key) ?? null,
        setItem: (key, value) => void kept.set(key, value),
        removeItem: (key) => void kept.delete(key),
      },
      preferences: store,
      blocked: () => false,
      now: () => Date.now(),
      newId: () => `new-${++ids}`,
    });
    return { store, sync, account, enter: () => sync.follow(account) };
  };
  return { open, kept, saved: () => saved };
}
const named = (name: string, scale = 1, id = "default"): Preferences => {
  const p = initial();
  const config = { ...p.profiles[0].config, uiScale: scale };
  return { ...p, active: id, profiles: [{ id, name, config }] };
};
const names = (p: Preferences) => p.profiles.map((v) => v.name);
const scales = (p: Preferences) => p.profiles.map((v) => v.config.uiScale);
const stored = (door: Door, account = "a") =>
  JSON.parse(door.rows.get(account)?.data ?? "null") as Preferences;
const wait = (ms: number) => vi.advanceTimersByTimeAsync(ms);

beforeEach(() => void vi.useFakeTimers({ now: 1_800_000_000_000 }));
afterEach(() => void vi.useRealTimers());

it("sends a browser's profiles up on the first login and brings them to the next", async () => {
  const door = fakeDoor();
  const home = browser(door, named("Mine", 1.2)).open("a");
  await home.enter();
  expect(home.sync.status.get()).toBe("saved");
  expect(stored(door)).toEqual(home.store.get());
  // A new computer has only the untouched default: nothing to keep of it.
  const work = browser(door).open("a");
  await work.enter();
  expect(work.store.get()).toEqual(home.store.get());
  expect(work.sync.status.get()).toBe("saved");
  expect(door.saves).toBe(1);
});

it("saves changes together a moment later, and one made while saving after it", async () => {
  const door = fakeDoor();
  const page = browser(door).open("a");
  await page.enter();
  for (const scale of [1.1, 1.2, 1.3]) {
    page.store.set(named("Default", scale));
    await wait(SAVE_AFTER_MS / 2);
  }
  expect(door.saves).toBe(1);
  expect(page.sync.status.get()).toBe("saving");
  door.during = () => {
    door.during = null;
    page.store.set(named("Default", 0.9));
  };
  await wait(SAVE_AFTER_MS);
  expect(scales(stored(door))).toEqual([0.9]);
  expect(page.sync.status.get()).toBe("saved");
  expect(door.saves).toBe(3);
});

it("brings in another device's save when the page is come back to", async () => {
  const door = fakeDoor();
  const [one, two] = [browser(door).open("a"), browser(door).open("a")];
  await one.enter();
  await two.enter();
  one.store.set(named("Default", 1.3));
  await wait(SAVE_AFTER_MS);
  await two.enter();
  expect(scales(two.store.get())).toEqual([1.3]);
  expect(names(two.store.get())).toEqual(["Default"]);
});

it("keeps the older of two changed copies as an extra profile", async () => {
  for (const newerIsOne of [true, false]) {
    const door = fakeDoor();
    const [one, two] = [browser(door).open("a"), browser(door).open("a")];
    await one.enter();
    await two.enter();
    // `two` changes while the door is away; `one` before or after it.
    if (!newerIsOne) {
      one.store.set(named("Default", 1.1));
      await wait(60_000);
    }
    door.fail = "offline";
    two.store.set(named("Default", 1.3));
    await wait(SAVE_AFTER_MS);
    expect(two.sync.status.get()).toBe("offline");
    await wait(5_000);
    door.fail = null;
    if (newerIsOne) {
      one.store.set(named("Default", 1.1));
      await wait(SAVE_AFTER_MS);
    }
    await wait(RETRY_AFTER_MS);
    expect(names(two.store.get())).toEqual(["Default", "Default (older)"]);
    expect(scales(two.store.get())).toEqual(newerIsOne ? [1.1, 1.3] : [1.3, 1.1]);
    expect(stored(door)).toEqual(two.store.get());
    await one.enter();
    expect(one.store.get()).toEqual(two.store.get());
  }
});

it("sends what a closed page left unsaved on the next visit", async () => {
  const door = fakeDoor();
  const home = browser(door);
  const page = home.open("a");
  await page.enter();
  page.store.set(named("Default", 1.3));
  page.sync.stop();
  await wait(60_000);
  expect(door.saves).toBe(1);
  await home.open("a").enter();
  expect(scales(stored(door))).toEqual([1.3]);
  // A page only hidden sends at once.
  const next = home.open("a");
  await next.enter();
  next.store.set(named("Default", 0.8));
  await next.sync.flush();
  expect(scales(stored(door))).toEqual([0.8]);
});

it("never mixes two accounts on one computer, nor loses what one left unsaved", async () => {
  const door = fakeDoor();
  door.rows.set("b", { revision: 4, data: JSON.stringify(named("B", 0.8)), saved: Date.now() });
  const shared = browser(door, named("A", 1.1));
  const first = shared.open("a");
  await first.enter();
  first.store.set(named("A", 1.3));
  first.sync.stop();
  const second = shared.open("b");
  await second.enter();
  expect(second.store.get()).toEqual(named("B", 0.8));
  expect(stored(door, "b")).toEqual(named("B", 0.8));
  second.sync.stop();
  const again = shared.open("a");
  await again.enter();
  expect(again.store.get()).toEqual(named("A", 1.3));
  expect(stored(door, "a")).toEqual(named("A", 1.3));
  expect(stored(door, "b")).toEqual(named("B", 0.8));
});

it("drops nothing when both lists do not fit, and goes on once they do", async () => {
  const many = (prefix: string, n: number): Preferences => {
    const profiles = Array.from({ length: n }, (_, i) => ({
      ...named(`${prefix}${i}`).profiles[0],
      id: `${prefix}${i}`,
    }));
    return { version: 1, active: profiles[0].id, profiles };
  };
  const door = fakeDoor();
  const theirs = many("s", 5);
  door.rows.set("a", { revision: 2, data: JSON.stringify(theirs), saved: Date.now() });
  const page = browser(door, many("l", 4)).open("a");
  await page.enter();
  expect(page.sync.status.get()).toBe("full");
  expect(page.store.get()).toEqual(many("l", 4));
  expect(stored(door)).toEqual(theirs);
  page.store.set(many("l", 3));
  await wait(SAVE_AFTER_MS);
  expect(page.sync.status.get()).toBe("saved");
  expect(names(stored(door))).toHaveLength(MAX_PROFILES);
});

it("leaves alone what it cannot read or is not let save", async () => {
  const door = fakeDoor();
  door.rows.set("a", { revision: 3, data: `{"version":9}`, saved: Date.now() });
  const page = browser(door, named("Mine", 1.2)).open("a");
  await page.enter();
  expect(page.sync.status.get()).toBe("refused");
  page.store.set(named("Mine", 1.3));
  await wait(60_000);
  expect(door.rows.get("a")?.data).toBe(`{"version":9}`);
  expect(scales(page.store.get())).toEqual([1.3]);
  // Logged out: nothing is asked or sent.
  await page.sync.follow(null);
  const asked = door.reads + door.saves;
  page.store.set(named("Mine", 1));
  await wait(60_000);
  expect(door.reads + door.saves).toBe(asked);
  expect(page.sync.status.get()).toBe("off");
});

it("reads a spoiled note of its own as none", async () => {
  const door = fakeDoor();
  const home = browser(door, named("Mine", 1.2));
  home.kept.set(SYNC_KEY, "{not json");
  const page = home.open("a");
  await page.enter();
  expect(names(stored(door))).toEqual(["Mine"]);
});

it("keeps no copy of a profile only the game switched to another class", () => {
  const base = initial();
  const switched = {
    ...base,
    profiles: [
      { ...base.profiles[0], config: switchClassBars(base.profiles[0].config, "nightblade") },
    ],
  };
  expect(switched.profiles[0].config.barsClass).toBe("nightblade");
  expect(switched).not.toEqual(base);
  let n = 0;
  const merge = (a: Preferences, b: Preferences) => mergePreferences(a, b, () => `n${n++}`);
  expect(merge(named("Default", 1.2), switched)).toEqual(named("Default", 1.2));
  // Names stay unique and within their length.
  const long = "x".repeat(40);
  const merged = merge(named(long, 1.2), named(long, 1.3));
  expect(merged && names(merged)).toEqual([long, `${"x".repeat(32)} (older)`]);
});
