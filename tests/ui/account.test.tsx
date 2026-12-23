import { TooltipProvider } from "../../web/src/ui/Tooltip";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { AccountBar } from "../../web/src/features/launcher-page/AccountBar";
import { createAccount } from "../../web/src/runtime/account";
import { accountService } from "../../web/src/state/account";
import { matchHistory } from "../../web/src/state/match-history";
import { inventory } from "../../web/src/state/inventory";
import { InventoryWindow } from "../../web/src/features/rewards/InventoryWindow";
import { CharacterWindow } from "../../web/src/features/character/CharacterWindow";
import { inventoryTab } from "../../web/src/state/windows";
import { inventoryUnseen } from "../../web/src/state/progress";

type Reply = { status: number; body?: unknown } | "offline";
const GUEST = { account: null, admin: false, login: true, handle: null, rename_at: null };
const ROOK = {
  account: "00112233445566ff",
  admin: false,
  login: true,
  handle: "Rook#0042",
  rename_at: null,
};

/** A real account service over a scripted door. */
function fakeAccount(routes: Record<string, Reply | Reply[]>) {
  const calls: { url: string; method: string; body?: unknown }[] = [];
  const visited: string[] = [];
  const account = createAccount({
    fetch: async (url, init) => {
      calls.push({
        url,
        method: init?.method ?? "GET",
        ...(init?.body ? { body: JSON.parse(String(init.body)) } : {}),
      });
      const route = routes[url];
      const reply = Array.isArray(route) ? (route.length > 1 ? route.shift() : route[0]) : route;
      if (!reply || reply === "offline") throw new TypeError("offline");
      return {
        ok: reply.status >= 200 && reply.status < 300,
        status: reply.status,
        json: async () => {
          if (reply.body === undefined) throw new SyntaxError("no body");
          return reply.body;
        },
      };
    },
    navigate: (url) => visited.push(url),
    pageProtocol: "https:",
  });
  accountService.set(account);
  return { account, calls, visited };
}

afterEach(() => {
  cleanup();
  accountService.set(null);
  matchHistory.set({ status: "idle", matches: [] });
  inventory.set({ status: "idle", inventory: null });
  vi.unstubAllGlobals();
});

const bar = () => render(<AccountBar />, { wrapper: TooltipProvider });
/** Opens the menu on the player's name and picks `item`. */
async function pick(item: string) {
  fireEvent.click(screen.getByRole("button", { name: /^Account menu for / }));
  await act(async () =>
    fireEvent.click(
      within(screen.getByRole("menu", { name: "Account" })).getByRole("menuitem", { name: item }),
    ),
  );
}

it("offers login and sign-up to a guest", async () => {
  const { account } = fakeAccount({ "/api/auth/me": { status: 200, body: GUEST } });
  await account.refresh();
  bar();
  expect(screen.getByText(/playing as a guest/i)).toBeTruthy();
  expect(screen.getByRole("link", { name: "Log in" }).getAttribute("href")).toBe("/api/auth/login");
  expect(screen.getByRole("link", { name: "Sign up" }).getAttribute("href")).toBe(
    "/api/auth/login?sign_up",
  );
  // The launcher page links the privacy notice (launcher-page.test.tsx).
});

it("says when the door has no login or cannot be reached", async () => {
  const off = fakeAccount({ "/api/auth/me": { status: 200, body: { ...GUEST, login: false } } });
  await off.account.refresh();
  const { rerender } = bar();
  expect(screen.getByRole("group", { name: "Account" }).textContent).toMatch(
    /does not offer accounts/,
  );
  expect(screen.queryByRole("link", { name: "Log in" })).toBeNull();
  const offline = fakeAccount({ "/api/auth/me": "offline" });
  await offline.account.refresh();
  rerender(<AccountBar />);
  expect(offline.account.state.get().status).toBe("unavailable");
  expect(screen.getByRole("group", { name: "Account" }).textContent).toMatch(/cannot be reached/);
});

it("logs out through WorkOS's page, and everywhere through its own route", async () => {
  const { account, calls, visited } = fakeAccount({
    "/api/auth/me": { status: 200, body: ROOK },
    "/api/auth/logout": { status: 200, body: { logout_url: "https://auth.test/logout?s=1" } },
    "/api/auth/logout_everywhere": { status: 200, body: { logout_url: "https://auth.test/out" } },
  });
  await account.refresh();
  bar();
  expect(screen.getByText("Rook#0042")).toBeTruthy();
  // The menu offers everything account management needs.
  fireEvent.click(screen.getByRole("button", { name: "Account menu for Rook#0042" }));
  expect(
    within(screen.getByRole("menu", { name: "Account" }))
      .getAllByRole("menuitem")
      .map((item) => item.textContent),
  ).toEqual([
    "Match history…",
    "Change name…",
    "Change display name…",
    "Log out",
    "Log out everywhere",
    "Delete account…",
  ]);
  // Escape closes it.
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  await pick("Log out");
  expect(calls.at(-1)).toEqual({ url: "/api/auth/logout", method: "POST" });
  expect(visited).toEqual(["https://auth.test/logout?s=1"]);
  // The page is leaving; a second logout waits.
  expect(account.state.get().busy).toBe("logout");
  act(() => account.state.set({ ...account.state.get(), busy: null }));
  await pick("Log out everywhere");
  expect(calls.at(-1)).toEqual({ url: "/api/auth/logout_everywhere", method: "POST" });
  expect(visited.at(-1)).toBe("https://auth.test/out");
});

it("moves the keyboard into the menu and closes it on a click or tab away", async () => {
  const { account } = fakeAccount({ "/api/auth/me": { status: 200, body: ROOK } });
  await account.refresh();
  bar();
  const trigger = screen.getByRole("button", { name: "Account menu for Rook#0042" });
  fireEvent.click(trigger);
  expect(document.activeElement?.textContent).toBe("Match history…");
  fireEvent.keyDown(document.activeElement!, { key: "ArrowDown" });
  expect(document.activeElement?.textContent).toBe("Change name…");
  fireEvent.keyDown(document.activeElement!, { key: "ArrowUp" });
  fireEvent.keyDown(document.activeElement!, { key: "ArrowUp" });
  expect(document.activeElement?.textContent).toBe("Delete account…");
  // Escape closes it and gives the keyboard back to the name.
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(trigger);
  // A click elsewhere closes it.
  fireEvent.click(trigger);
  fireEvent.pointerDown(document.body);
  expect(screen.queryByRole("menu")).toBeNull();
  // So does tabbing out of it.
  fireEvent.click(trigger);
  fireEvent.blur(document.activeElement!, { relatedTarget: document.body });
  expect(screen.queryByRole("menu")).toBeNull();
});

it("refreshes in place when there is no WorkOS session to end", async () => {
  const { account } = fakeAccount({
    "/api/auth/me": [
      { status: 200, body: ROOK },
      { status: 200, body: GUEST },
    ],
    "/api/auth/logout": { status: 204 },
  });
  await account.refresh();
  bar();
  await pick("Log out");
  expect(screen.getByText(/playing as a guest/i)).toBeTruthy();
});

it("asks before deleting, and explains a retry when WorkOS is unreachable", async () => {
  const { account, calls } = fakeAccount({
    "/api/auth/me": [
      { status: 200, body: ROOK },
      { status: 200, body: GUEST },
    ],
    "/api/auth/delete": [{ status: 502, body: { error: "unavailable" } }, { status: 204 }],
  });
  await account.refresh();
  bar();
  await pick("Delete account…");
  expect(calls.some((call) => call.url === "/api/auth/delete")).toBe(false);
  fireEvent.click(screen.getByRole("button", { name: "Keep account" }));
  expect(screen.queryByRole("alertdialog")).toBeNull();
  await pick("Delete account…");
  expect(screen.getByRole("alertdialog", { name: "Delete account" })).toBeTruthy();
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Delete account" })));
  expect(screen.getByRole("alert").textContent).toMatch(/nothing was deleted/i);
  expect(screen.getByText("Rook#0042")).toBeTruthy();
  // The question stays open, so retrying is one click.
  expect(screen.getByRole("alertdialog", { name: "Delete account" })).toBeTruthy();
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Delete account" })));
  expect(calls.filter((call) => call.url === "/api/auth/delete")).toHaveLength(2);
  expect(screen.getByText(/playing as a guest/i)).toBeTruthy();
  expect(screen.queryByRole("alertdialog")).toBeNull();
});

it("tells the player when the door refuses without a reason", async () => {
  const { account } = fakeAccount({
    "/api/auth/me": { status: 200, body: ROOK },
    "/api/auth/logout": { status: 429 },
  });
  await account.refresh();
  bar();
  await pick("Log out");
  expect(screen.getByRole("alert").textContent).toMatch(/too many requests/i);
  fireEvent.click(screen.getByRole("button", { name: "OK" }));
  expect(screen.queryByRole("alert")).toBeNull();
});

it("asks a logged-in player without a name to choose one", async () => {
  const { account } = fakeAccount({
    "/api/auth/me": { status: 200, body: { ...ROOK, handle: null } },
  });
  await account.refresh();
  bar();
  expect(screen.getByText("You are logged in without a player name.")).toBeTruthy();
  expect(screen.getByRole("dialog", { name: "Choose your name" })).toBeTruthy();
  // No Cancel without a name; closing the dialog leaves a way back.
  expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
  fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
  expect(screen.queryByRole("dialog")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Choose your name" }));
  expect(screen.getByRole("dialog", { name: "Choose your name" })).toBeTruthy();
});

it("says accounts cannot be reached when the door answers me with an error", async () => {
  const { account } = fakeAccount({ "/api/auth/me": { status: 500 } });
  await account.refresh();
  bar();
  expect(account.state.get().status).toBe("unavailable");
  expect(screen.getByRole("group", { name: "Account" }).textContent).toMatch(/cannot be reached/);
});

it("explains offline actions and plain-text refusals", async () => {
  const { account } = fakeAccount({
    "/api/auth/me": { status: 200, body: ROOK },
    "/api/auth/logout": "offline",
    "/api/auth/logout_everywhere": { status: 403 },
  });
  await account.refresh();
  bar();
  await pick("Log out");
  expect(screen.getByRole("alert").textContent).toMatch(/could not reach the server/i);
  await pick("Log out everywhere");
  expect(screen.getByRole("alert").textContent).toMatch(/not allowed/i);
});

it("never opens a non-web logout link, and refreshes instead", async () => {
  const { account, visited } = fakeAccount({
    "/api/auth/me": [
      { status: 200, body: ROOK },
      { status: 200, body: GUEST },
    ],
    "/api/auth/logout": { status: 200, body: { logout_url: "javascript:alert(1)" } },
  });
  await account.refresh();
  bar();
  await pick("Log out");
  expect(visited).toEqual([]);
  expect(screen.getByText(/playing as a guest/i)).toBeTruthy();
});

it("sends one request for a quick double click", async () => {
  const { account, calls } = fakeAccount({
    "/api/auth/me": { status: 200, body: ROOK },
    "/api/auth/logout": { status: 200, body: { logout_url: "https://auth.test/out" } },
  });
  await account.refresh();
  await Promise.all([account.logout(), account.logout()]);
  expect(calls.filter((call) => call.url === "/api/auth/logout")).toHaveLength(1);
});

it("re-checks login when the door no longer offers it, and after the page returns", async () => {
  const { account, calls } = fakeAccount({
    "/api/auth/me": [
      { status: 200, body: ROOK },
      { status: 200, body: { ...GUEST, login: false } },
      { status: 200, body: ROOK },
    ],
    "/api/auth/logout": { status: 404 },
  });
  await account.refresh();
  bar();
  await pick("Log out");
  expect(screen.getByRole("group", { name: "Account" }).textContent).toMatch(
    /does not offer accounts/,
  );
  // Back from WorkOS's page through the back/forward cache: nothing waits.
  act(() => account.state.set({ ...account.state.get(), busy: "logout" }));
  await act(async () => account.resume());
  expect(account.state.get().busy).toBeNull();
  expect(calls.filter((call) => call.url === "/api/auth/me")).toHaveLength(3);
  expect(screen.getByText("Rook#0042")).toBeTruthy();
});

it("keeps the account shown when a refresh after an action fails", async () => {
  const { account } = fakeAccount({
    "/api/auth/me": [{ status: 200, body: ROOK }, "offline"],
    "/api/auth/logout": { status: 204 },
  });
  await account.refresh();
  bar();
  await pick("Log out");
  expect(screen.getByRole("alert").textContent).toMatch(/could not reach the server/i);
  expect(screen.getByText("Rook#0042")).toBeTruthy();
});

it("lets a player without a name choose one, and shows the door's number", async () => {
  const { account, calls } = fakeAccount({
    "/api/auth/me": [
      { status: 200, body: { ...ROOK, handle: null } },
      { status: 200, body: { ...ROOK, handle: "Ash#1000" } },
    ],
    "/api/auth/handle": [
      { status: 422, body: { error: "blocked_name" } },
      { status: 200, body: { handle: "Ash#1000" } },
    ],
  });
  await account.refresh();
  bar();
  const dialog = within(screen.getByRole("dialog", { name: "Choose your name" }));
  const field = dialog.getByRole("textbox");
  const save = dialog.getByRole("button", { name: "Save name" });
  fireEvent.change(field, { target: { value: "7up" } });
  expect((save as HTMLButtonElement).disabled).toBe(true);
  fireEvent.change(field, { target: { value: "Badword" } });
  await act(async () => fireEvent.click(save));
  expect(calls.at(-1)).toEqual({
    url: "/api/auth/handle",
    method: "POST",
    body: { name: "Badword" },
  });
  expect(screen.getByRole("alert").textContent).toMatch(/not allowed/i);
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Ash" } });
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Save name" })));
  expect(screen.getByText("Ash#1000")).toBeTruthy();
  expect(screen.queryByRole("dialog")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Account menu for Ash#1000" }));
  expect(screen.getByRole("menuitem", { name: "Change name…" })).toBeTruthy();
});

it("explains full names and the rename wait", async () => {
  // Half an hour under 3 days: "3 days" whichever way the clock steps meanwhile.
  const later = Math.floor(Date.now() / 1000) + 3 * 86_400 - 1800;
  const { account } = fakeAccount({
    "/api/auth/me": { status: 200, body: ROOK },
    "/api/auth/handle": [
      { status: 409, body: { error: "name_full" } },
      { status: 429, body: { error: "too_soon", rename_at: later } },
    ],
  });
  await account.refresh();
  bar();
  await pick("Change name…");
  expect(screen.getByRole("dialog", { name: "Change name" })).toBeTruthy();
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Popular" } });
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Save name" })));
  expect(screen.getByRole("alert").textContent).toMatch(/too many players have that name/i);
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Save name" })));
  expect(screen.getByRole("alert").textContent).toMatch(/changed your name recently/i);
  expect(screen.getByText(/a different name in 3 days/i)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("textbox")).toBeNull();
});

it("handles name answers without a reason, offline, and after logging out elsewhere", async () => {
  const { account, calls } = fakeAccount({
    "/api/auth/me": [
      { status: 200, body: ROOK },
      { status: 200, body: GUEST },
    ],
    "/api/auth/handle": ["offline", { status: 429 }, { status: 401 }],
  });
  await account.refresh();
  bar();
  await pick("Change name…");
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Ash" } });
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Save name" })));
  expect(screen.getByRole("alert").textContent).toMatch(/could not reach the server/i);
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Save name" })));
  expect(screen.getByRole("alert").textContent).toMatch(/too many requests/i);
  // Cancel clears the old refusal.
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("alert")).toBeNull();
  await pick("Change name…");
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Ash" } });
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Save name" })));
  expect(calls.filter((call) => call.url === "/api/auth/me")).toHaveLength(2);
  expect(screen.getByText(/playing as a guest/i)).toBeTruthy();
});

it("changes the display name beside the handle, within its rules and wait (ADR 0151)", async () => {
  const later = Math.floor(Date.now() / 1000) + 20 * 3600 - 600;
  const { account, calls } = fakeAccount({
    "/api/auth/me": [
      { status: 200, body: { ...ROOK, display_name: "Rook" } },
      { status: 200, body: { ...ROOK, display_name: "Rooky", display_rename_at: later } },
    ],
    "/api/auth/display_name": [
      { status: 422, body: { error: "blocked_name" } },
      { status: 200, body: { display_name: "Rooky" } },
      { status: 429, body: { error: "too_soon", rename_at: later } },
    ],
  });
  await account.refresh();
  bar();
  // The handle's own name is the default: nothing more beside the handle.
  expect(screen.queryByText(/^as /)).toBeNull();
  await pick("Change display name…");
  const dialog = screen.getByRole("dialog", { name: "Change display name" });
  expect(dialog.textContent).toMatch(/still use Rook#0042/);
  const field = within(dialog).getByRole("textbox");
  expect(field.getAttribute("placeholder")).toBe("Rook");
  // A space never passes, so a name cannot pose as a title or a handle.
  fireEvent.change(field, { target: { value: "Rook the Bold" } });
  expect(
    (within(dialog).getByRole("button", { name: "Save display name" }) as HTMLButtonElement)
      .disabled,
  ).toBe(true);
  fireEvent.change(field, { target: { value: "Badword" } });
  await act(async () =>
    fireEvent.click(within(dialog).getByRole("button", { name: "Save display name" })),
  );
  expect(screen.getByRole("alert").textContent).toMatch(/not allowed/i);
  fireEvent.change(field, { target: { value: "Rooky" } });
  await act(async () =>
    fireEvent.click(within(dialog).getByRole("button", { name: "Save display name" })),
  );
  expect(calls.filter((call) => call.url === "/api/auth/display_name").at(-1)).toEqual({
    url: "/api/auth/display_name",
    method: "POST",
    body: { name: "Rooky" },
  });
  expect(screen.queryByRole("dialog", { name: "Change display name" })).toBeNull();
  // The handle stays the account's name; the display name shows beside it.
  expect(screen.getByText("Rook#0042")).toBeTruthy();
  expect(screen.getByText("as Rooky")).toBeTruthy();
  // Another change within a day waits.
  await pick("Change display name…");
  expect(screen.getByText(/a different display name in 20 hours/i)).toBeTruthy();
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Rookie" } });
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Save display name" })));
  expect(screen.getByRole("alert").textContent).toMatch(/changed your name recently/i);
});

it("shows the match history, each match opening into both teams' scores", async () => {
  const { account } = fakeAccount({ "/api/auth/me": { status: 200, body: ROOK } });
  await account.refresh();
  const score = { damage_done: 1234, damage_taken: 50, healing_done: 0, healing_received: 0 };
  const seat = (handle: string, team: number, me: boolean, standing: string) => ({
    handle,
    team,
    me,
    standing,
    left: false,
    killing_blows: me ? 1 : 0,
    ...score,
  });
  const answers: unknown[] = [
    { matches: [] },
    {
      matches: [
        {
          id: "00000000000000ab",
          kind: "queue",
          mode: "1v1",
          outcome: "team_a",
          standing: "won",
          team: 0,
          seconds: 95,
          ended: Math.floor(Date.now() / 1000) - 150, // 2.5 minutes: "2 minutes ago" with 30 s of clock slack either way
          players: [seat("Rook#0042", 0, true, "won"), seat("Wren#0007", 1, false, "lost")],
        },
      ],
    },
  ];
  const fetched: string[] = [];
  vi.stubGlobal("fetch", async (url: URL) => {
    fetched.push(url.pathname);
    return { ok: true, status: 200, json: async () => answers.shift() };
  });
  bar();
  await pick("Match history…");
  expect(fetched).toEqual(["/api/matches/history"]);
  const dialog = () => screen.getByRole("dialog", { name: "Match history" });
  expect(within(dialog()).getByText(/No matches yet/)).toBeTruthy();
  // Opening it again reads it again.
  fireEvent.keyDown(dialog(), { key: "Escape" });
  await pick("Match history…");
  expect(fetched).toHaveLength(2);
  expect(within(dialog()).getByText("Last 1 match: 1 won, 0 lost")).toBeTruthy();
  const row = within(dialog()).getByText("Victory").closest("summary")!;
  expect(row.textContent).toContain("1v1 · Queue");
  expect(row.textContent).toContain("vs Wren#0007");
  expect(row.textContent).toContain("1:35");
  expect(row.textContent).toContain("2 minutes ago");
  const table = within(dialog()).getByRole("table");
  const mine = within(table).getByRole("rowheader", { name: "Rook#0042" }).closest("tr")!;
  expect(mine.className).toBe("history-me");
  expect(mine.textContent).toContain(new Intl.NumberFormat().format(1234));
  expect(within(table).getByText("Opponents")).toBeTruthy();
});

it("the in-game Inventory window shows its tabs, the level and currencies under them, and the collection; the Character window the ranked standings", async () => {
  const { account } = fakeAccount({ "/api/auth/me": { status: 200, body: ROOK } });
  await account.refresh();
  const odds = {
    drop_percent: 25,
    drop_win_percent: 35,
    guaranteed_after: 5,
    rarity_percent: { common: 60, uncommon: 25, rare: 11, epic: 3.5, legendary: 0.5 },
    epic_rise_percent: 0.5,
    epic_at_most: 198,
    epic_now_percent: 4,
  };
  const wallet = { marks: 1240, glory: 90, materials: 45, glory_this_week: 60, glory_cap: 1000 };
  const answers: unknown[] = [
    {
      level: { level: 1, into: 0, needed: 1000 },
      experience: 0,
      wallet: { ...wallet, marks: 0, glory: 0, materials: 0, glory_this_week: 0 },
      items: [],
      catalogue_size: 24,
      odds,
    },
    {
      level: { level: 3, into: 50, needed: 1200 },
      experience: 2150,
      wallet,
      items: [
        {
          id: "dye-moss",
          name: "Moss Dye",
          kind: "dye",
          rarity: "common",
          spell: null,
          acquired: 1,
        },
        {
          id: "look-quell-frostbind",
          name: "Quell: Frostbind",
          kind: "spell_look",
          rarity: "epic",
          spell: "Quell",
          acquired: 2,
        },
      ],
      catalogue_size: 24,
      odds,
    },
  ];
  const fetched: string[] = [];
  const standings = {
    season: { name: "Preseason", preseason: true },
    brackets: [
      {
        mode: "1v1",
        points: 1450,
        tier: "vanguard",
        division: 2,
        played: 14,
        placements_left: 0,
        wins: 9,
        losses: 5,
        draws: 0,
      },
      {
        mode: "3v3",
        points: null,
        tier: null,
        division: null,
        played: 2,
        placements_left: 3,
        wins: 1,
        losses: 1,
        draws: 0,
      },
    ],
  };
  vi.stubGlobal("fetch", async (url: URL) => {
    fetched.push(url.pathname);
    const body = url.pathname === "/api/ranked" ? standings : answers.shift();
    return { ok: true, status: 200, json: async () => body };
  });
  // A new item is marked until the window opens.
  inventoryUnseen.set(true);
  inventoryTab.set("collection");
  const shown = render(<InventoryWindow />, { wrapper: TooltipProvider });
  await act(async () => {});
  expect(inventoryUnseen.get()).toBe(false);
  // The ranked standings left the inventory for the Character window.
  expect(fetched).toEqual(["/api/inventory"]);
  const dialog = () => screen.getByRole("dialog", { name: "Inventory" });
  expect(within(dialog()).queryByRole("region", { name: "Ranked" })).toBeNull();
  const tabs = within(dialog()).getAllByRole("tab");
  expect(tabs).toHaveLength(5);
  ["Bags", "Infusions", "Forge", "Titles", "Collection"].forEach((name, i) =>
    expect(within(dialog()).getByRole("tab", { name: new RegExp(`^${name}`) })).toBe(tabs[i]),
  );
  within(dialog()).getByText(/^0 of \d+ items collected/);
  shown.unmount();
  const character = render(<CharacterWindow />, { wrapper: TooltipProvider });
  await act(async () => {});
  expect(fetched.sort()).toEqual(["/api/inventory", "/api/inventory", "/api/ranked"]);
  const sheet = screen.getByRole("dialog", { name: "Character" });
  expect(within(sheet).getByRole("heading", { level: 3, name: "Rook" })).toBeTruthy();
  const rankedRows = within(sheet).getByRole("region", { name: "Ranked" });
  expect(rankedRows.textContent).toContain("Vanguard II · 1450 points");
  expect(rankedRows.textContent).toContain("9 won · 5 lost");
  expect(rankedRows.textContent).toContain("Placements · 2 of 5 played");
  expect(rankedRows.textContent).toContain("Unrated");
  expect(
    within(sheet).getByRole("meter", { name: "Experience" }).getAttribute("aria-valuetext"),
  ).toBe("Level 3 · 50 / 1,200");
  character.unmount();
  render(<InventoryWindow />, { wrapper: TooltipProvider });
  await act(async () => {});
  expect(fetched.filter((path) => path === "/api/inventory")).toHaveLength(3);
  expect(
    within(dialog()).getByRole("meter", { name: "Experience" }).getAttribute("aria-valuetext"),
  ).toBe("Level 3 · 50 / 1,200");
  const currencies = within(dialog()).getByLabelText("Currencies");
  expect(currencies.textContent).toContain("Marks1,240");
  expect(currencies.textContent).toContain("(60 / 1,000 this week)");
  expect(currencies.textContent).toContain("Materials45");
  expect(within(dialog()).getByText("2 of 24 items collected.")).toBeTruthy();
  // One list: the two owned first, the rarer before the other.
  const items = within(within(dialog()).getByRole("list", { name: "All items" })).getAllByRole(
    "listitem",
  );
  expect(items.map((row) => row.dataset.owned).slice(0, 3)).toEqual(["true", "true", "false"]);
  expect(items[0].textContent).toContain("Quell: Frostbind");
  expect(items[0].className).toContain("rarity-epic");
  expect(within(dialog()).getByText("Drop rates")).toBeTruthy();
  expect(within(dialog()).getByText(/A drop is certain after 5 matches/)).toBeTruthy();
});
