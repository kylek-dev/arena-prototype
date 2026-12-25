/**
 * Dev-only lab for the other windows of the stone kit (ADR 0185): `npm run
 * dev`, then open http://127.0.0.1:8000/dev/windows.html. The real windows
 * over fixtures: `?show=` takes any of play, friends, hub, rites and admin
 * (comma separated, side by side), and one of menu, settings, layout, lobby
 * (a custom lobby) or challenge;
 * `?tab=practice|queue|host` picks the Play tab
 * (`zone|player|units|overlays|combat` the admin panel's), `?ranked` its ranked
 * queues, `?guest` a guest, and `?scale=0.6` to 1.6 the interface scale. Not
 * part of the production build (vite.config.ts lists its pages).
 */
import "../src/app/fonts";
import { Theme } from "@radix-ui/themes";
import "@radix-ui/themes/styles.css";
import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { showAdmin } from "./admin-fixture";
import { WindowDock } from "../src/features/launcher/WindowDock";
import { LayoutSettings } from "../src/features/layout-editor/LayoutSettings";
import { GameMenu } from "../src/features/menu/GameMenu";
import { Settings } from "../src/features/settings/Settings";
import { createAccount } from "../src/runtime/account";
import { createFriends } from "../src/runtime/friends";
import { createQueue } from "../src/runtime/matchmaking";
import { accountService, friendsService } from "../src/state/account";
import { classChoice } from "../src/state/class-choice";
import { updateConfig } from "../src/state/config";
import { matchQueue } from "../src/state/network";
import { rankedChosen } from "../src/state/ranked";
import { engine } from "../src/state/session";
import { createStore } from "../src/state/store";
import {
  friendsWindowVisible,
  hubWindowVisible,
  openPlay,
  type PlayTab,
  ritesWindowVisible,
} from "../src/state/windows";
import "../src/styles/global.css";
// Loaded by the game beside the windows: the lab must show what it does to them.
import "../src/features/launcher/launcher.css";
import { CustomLobby } from "../src/features/custom-lobby/CustomLobby";
import { InvitePrompt } from "../src/features/friends/InvitePrompt";
import { Modal } from "../src/ui/Dialog";
import { MovableWindow } from "../src/ui/MovableWindow";
import { TooltipProvider } from "../src/ui/Tooltip";

const query = new URLSearchParams(location.search);
const scale = Number(query.get("scale") ?? 1);
const guest = query.has("guest");
const show = new Set((query.get("show") ?? "play").split(","));
const friend = (handle: string, relation: string, presence?: string) => ({
  handle,
  relation,
  presence,
});
const door: Record<string, unknown> = {
  "/api/auth/me": {
    account: guest ? null : "00112233445566ff",
    admin: false,
    login: true,
    handle: guest ? null : "Rook#0042",
    rename_at: null,
    displayName: "Rook",
  },
  "/api/friends": {
    friends: [
      friend("Cyd#0003", "incoming"),
      friend("Ash#1000", "friend", "online"),
      friend("Hollowmere#7731", "friend", "in_match"),
      friend("Juniper#0420", "friend", "searching"),
      ...["Brann", "Corvin", "Isolde", "Marrow", "Pell", "Sable", "Thessaly", "Wick"].map(
        (name, i) => friend(`${name}#${2210 + i * 371}`, "friend", "offline"),
      ),
      friend("Dot#0004", "outgoing"),
    ],
    blocked: ["Eve#0005"],
  },
  "/api/ranked": {
    season: { name: "Preseason", preseason: true },
    brackets: [
      { mode: "1v1", points: 1450, tier: "vanguard", division: 2, played: 14, placements_left: 0, wins: 9, losses: 5, draws: 0 },
      { mode: "3v3", points: null, tier: null, division: null, played: 2, placements_left: 3, wins: 1, losses: 1, draws: 0 },
    ],
  },
};
window.fetch = async (input) => {
  const url = new URL(String(input instanceof Request ? input.url : input), location.origin);
  const answer = door[url.pathname];
  return new Response(answer ? JSON.stringify(answer) : null, { status: answer ? 200 : 404 });
};
const fetch = (url: string, request?: RequestInit) => window.fetch(url, request);
const account = createAccount({ fetch, navigate: () => {}, pageProtocol: location.protocol });
accountService.set(account);
void account.refresh();
friendsService.set(createFriends({ fetch, now: () => Date.now(), later: () => () => {} }));

const queue = createQueue({
  url: "ws://door.invalid/api/queue",
  createSocket: () => ({
    readyState: 0,
    onopen: null,
    onclose: null,
    onerror: null,
    onmessage: null,
    send: () => {},
    close: () => {},
  }),
  now: () => Date.now(),
  randomBytes: (count) => new Uint8Array(count),
  storage: null,
  onMatch: () => {},
});
const inHub = show.has("hub");
matchQueue.set(
  inHub
    ? { ...queue, hub: createStore({ status: "in" as const, instance: null, notice: null }) }
    : queue,
);
if (show.has("lobby") || show.has("challenge"))
  queue.state.set({
    ...queue.state.get(),
    connection: "online",
    challenges: show.has("challenge") ? [{ from: "Ash#1000", answering: false }] : [],
    lobby: show.has("lobby")
      ? {
          code: "K7P2QX",
          mode: "2v2",
          settings: { version: 1, map: "colosseum", roundSeconds: 1200, allowSpectators: true },
          spectatorSlots: 4,
          you: 1,
          host: true,
          canStart: false,
          members: [
            { id: 1, slot: "team_a", host: true, you: true, handle: "Rook#0042" },
            { id: 2, slot: "team_b", host: false, you: false, handle: "Ash#1000" },
          ],
        }
      : null,
  } as unknown as ReturnType<typeof queue.state.get>);
const unit = (id: string, name: string, handle: string, title?: string) => ({
  id,
  name,
  handle,
  title,
  tag: "Team",
  x: 0,
  z: 0,
  health: 100,
  maxHealth: 100,
});
engine.set({
  hub: inHub || undefined,
  roster: inHub
    ? [
        unit("a", "Ash", "Ash#1000"),
        unit("b", "Hollowmere", "Hollowmere#7731"),
        unit("c", "Quill", "Quill#5150"),
      ]
    : undefined,
  tick: 30,
  frames: 100,
  player: { id: "practice-player", name: "Rook", x: 0, z: 0, health: 100, maxHealth: 100 },
  target: { id: "practice-opponent", name: "Bot", x: 1, z: 1, health: 75, maxHealth: 100 },
  selected: true,
  distance: 1,
  range: 6,
  cooldown: 0,
  attackStatus: "Ready",
  feedback: "",
  won: false,
  character: { status: "placeholder" },
  camera: { yaw: 0, pitch: 1, distance: 5 },
  pulse: { damage: 25, cooldown: 1, range: 6 },
  playerClass: "nightblade",
} as unknown as NonNullable<ReturnType<typeof engine.get>>);
updateConfig((c) => ({
  ...c,
  rites: [
    { id: "rite-1", name: "Opener", text: "cast Sundering Lance" },
    { id: "rite-2", name: "Panic", text: "this line is not an order" },
  ],
}));
classChoice.set("nightblade");
rankedChosen.set(query.has("ranked"));
if (show.has("play")) openPlay((query.get("tab") as PlayTab | null) ?? "queue");
friendsWindowVisible.set(show.has("friends"));
hubWindowVisible.set(inHub);
ritesWindowVisible.set(show.has("rites"));
if (show.has("admin")) showAdmin(query.get("tab"), !query.has("outside"));

/** After the theme's element is there, which a dialog is drawn in. */
function Dialogs() {
  const [ready, setReady] = useState(false);
  useEffect(() => setReady(true), []);
  if (!ready || !(show.has("menu") || show.has("settings"))) return null;
  return (
    <Modal
      title={show.has("menu") ? "Game menu" : "Settings"}
      modal={false}
      className={show.has("menu") ? "menu-dialog" : "settings-dialog"}
      close={() => {}}
    >
      {show.has("menu") ? <GameMenu /> : <Settings />}
    </Modal>
  );
}

createRoot(document.getElementById("lab")!).render(
  <Theme
    id="overlay-theme"
    className="overlay-theme"
    appearance="dark"
    accentColor="gold"
    grayColor="slate"
    radius="medium"
    panelBackground="solid"
    style={{
      ["--ui-scale" as string]: scale,
      ["--scaling" as string]: scale,
      minHeight: "100vh",
      background:
        "linear-gradient(180deg, var(--pal-stone-4), var(--pal-stone-2) 55%, var(--pal-night-2))",
    }}
  >
    <TooltipProvider>
      <CustomLobby />
      <InvitePrompt />
      <WindowDock />
      <Dialogs />
      {show.has("layout") && (
        <MovableWindow title="Edit layout" close={() => {}} className="layout-window">
          <LayoutSettings />
        </MovableWindow>
      )}
    </TooltipProvider>
  </Theme>,
);
