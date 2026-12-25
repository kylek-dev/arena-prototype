/**
 * Dev-only lab for the Inventory and Character windows (ADR 0153): `npm run
 * dev`, then open http://127.0.0.1:8000/dev/inventory.html. A fixture door
 * answers the page's requests in the door's own format, so the windows run
 * their real code: `?tab=bags|infusions|titles` picks the Inventory tab,
 * `?character` opens the Character window beside it (`?character=guide` on
 * the class guide, `&guide=<class id>` on another class's), `?forge` the
 * hub's forge alone with its prompt behind it (ADR 0193), and
 * `?empty` gives a fresh account, `?guest` a guest, and `?scale=0.6` to 1.6
 * the interface scale. Wearing, forging and titles work against
 * the fixture. Not part of the production build (vite.config.ts lists its
 * pages).
 */
import "../src/app/fonts";
import { Theme } from "@radix-ui/themes";
import "@radix-ui/themes/styles.css";
import { createRoot } from "react-dom/client";
import { WindowDock } from "../src/features/launcher/WindowDock";
import { createAccount } from "../src/runtime/account";
import { accountService } from "../src/state/account";
import { characterKits } from "../src/state/appearance";
import { classChoice } from "../src/state/class-choice";
import {
  characterTab,
  characterWindowVisible,
  forgeWindowVisible,
  openClassGuide,
  inventoryTab,
  inventoryWindowVisible,
  type InventoryTab,
} from "../src/state/windows";
import "../src/styles/global.css";
import { StationPrompt } from "../src/features/stations/StationPrompt";
import { engine } from "../src/state/session";
import { TooltipProvider } from "../src/ui/Tooltip";

const query = new URLSearchParams(location.search);
const empty = query.has("empty");
const guest = query.has("guest");
const scale = Number(query.get("scale") ?? 1);
const item = (
  id: string,
  name: string,
  kind: string,
  rarity: string,
  acquired: number,
  extra: Record<string, unknown> = {},
) => ({
  id,
  name,
  kind,
  rarity,
  spell: kind === "spell_look" ? "Rift Bolt" : null,
  acquired,
  ...extra,
});
const items = empty
  ? []
  : [
      item("dye-moss", "Moss Dye", "dye", "common", 1),
      item("dye-rust", "Rust Dye", "dye", "common", 2),
      item("banner-plain-pennant", "Plain Pennant", "banner", "common", 3),
      item("dye-cerulean", "Cerulean Dye", "dye", "uncommon", 4),
      item("dye-ember", "Ember Dye", "dye", "uncommon", 5),
      item("banner-twin-spears", "Twin Spears Banner", "banner", "uncommon", 6),
      item("dye-arcane-violet", "Arcane Violet Dye", "dye", "rare", 7),
      item("dye-gilded", "Gilded Dye", "dye", "rare", 8),
      item("banner-black-stone", "Black Stone Banner", "banner", "rare", 9),
      item("banner-griffin", "Griffin Banner", "banner", "epic", 10),
      item("title-the-bold", "the Bold", "title", "uncommon", 11, { position: "suffix" }),
      item("title-arena-veteran", "Arena Veteran", "title", "rare", 12, { position: "prefix" }),
      item("title-stormcaller", "Stormcaller", "title", "legendary", 13, { position: "prefix" }),
      item("look-rift-bolt-starfall", "Rift Bolt: Starfall", "spell_look", "legendary", 14),
      item("glow-ember-temper", "Ember Temper", "weapon_glow", "uncommon", 15),
      item("glow-rime-whisper", "Rime Whisper", "weapon_glow", "rare", 16),
      item("glow-hollow-star", "Hollow Star", "weapon_glow", "legendary", 17),
    ];
const state = {
  title: empty ? null : ("title-the-bold" as string | null),
  glows: empty ? {} : ({ "nightblade.main": "glow-hollow-star" } as Record<string, string>),
  materials: empty ? 0 : 340,
};
const priced = (id: string, name: string, rarity: string, materials: number) => ({
  ...item(id, name, "weapon_glow", rarity, 0),
  materials,
});
const forge = [
  priced("glow-ember-temper", "Ember Temper", "uncommon", 60),
  priced("glow-rime-whisper", "Rime Whisper", "rare", 160),
  priced("glow-thunder-vein", "Thunder Vein", "rare", 160),
  priced("glow-crimson-oath", "Crimson Oath", "epic", 480),
  priced("glow-hollow-star", "Hollow Star", "legendary", 1600),
];
const wallet = () => ({
  marks: empty ? 0 : 12_480,
  glory: empty ? 0 : 640,
  materials: state.materials,
  glory_this_week: empty ? 0 : 220,
  glory_cap: 1000,
});
const door: Record<string, () => unknown> = {
  "/api/auth/me": () => ({
    account: guest ? null : "00112233445566ff",
    admin: false,
    login: true,
    handle: guest ? null : "Rook#0042",
    rename_at: null,
    displayName: "Rook",
  }),
  "/api/inventory": () => ({
    level: empty ? { level: 1, into: 0, needed: 1000 } : { level: 7, into: 820, needed: 1600 },
    experience: 9820,
    wallet: wallet(),
    items,
    catalogue_size: 28,
    odds: {
      drop_percent: 25,
      drop_win_percent: 35,
      guaranteed_after: 5,
      rarity_percent: { common: 60, uncommon: 25, rare: 11, epic: 3.5, legendary: 0.5 },
      epic_rise_percent: 0.5,
      epic_at_most: 198,
      epic_now_percent: 6.5,
    },
    glows: state.glows,
    forge,
    title: { equipped: state.title },
  }),
  "/api/ranked": () => ({
    season: { name: "Preseason", preseason: true },
    brackets: empty
      ? []
      : [
          { mode: "1v1", points: 1450, tier: "vanguard", division: 2, played: 14, placements_left: 0, wins: 9, losses: 5, draws: 0 },
          { mode: "3v3", points: null, tier: null, division: null, played: 2, placements_left: 3, wins: 1, losses: 1, draws: 0 },
        ],
  }),
};
const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });
window.fetch = async (input, init) => {
  const path = new URL(String(input instanceof Request ? input.url : input), location.origin).pathname;
  const body = init?.body ? JSON.parse(String(init.body)) : null;
  if (init?.method === "POST") {
    if (path === "/api/title") {
      state.title = body.id;
      return json({ equipped: body.id });
    }
    if (path === "/api/glows") {
      if (body.glow) state.glows[body.weapon] = body.glow;
      else delete state.glows[body.weapon];
      return json(body);
    }
    if (path === "/api/forge") {
      const made = forge.find((f) => f.id === body.item)!;
      if (state.materials < made.materials) return json({ error: "too_poor" }, 409);
      state.materials -= made.materials;
      return json({ item: made, wallet: wallet() });
    }
  }
  const answer = door[path];
  return answer ? json(answer()) : new Response(null, { status: 404 });
};

classChoice.set("nightblade");
inventoryTab.set((query.get("tab") as InventoryTab | null) ?? "bags");
inventoryWindowVisible.set(!query.has("only-character") && !query.has("forge"));
forgeWindowVisible.set(query.has("forge"));
if (query.has("forge"))
  engine.set({
    hub: true,
    station: { near: "mirror", within: ["mirror"], hovered: null },
    player: { health: 100 },
  } as unknown as ReturnType<typeof engine.get>);
characterKits.set([{}] as unknown as ReturnType<typeof characterKits.get>);
characterWindowVisible.set(query.has("character") || query.has("only-character"));
if ((query.get("character") ?? query.get("only-character")) === "guide") characterTab.set("guide");
if (query.has("guide")) openClassGuide(query.get("guide")!);
const account = createAccount({
  fetch: (url, request) => window.fetch(url, request),
  navigate: () => {},
  pageProtocol: location.protocol,
});
accountService.set(account);
void account.refresh();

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
      <WindowDock />
      <StationPrompt />
    </TooltipProvider>
  </Theme>,
);
