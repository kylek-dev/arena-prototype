/**
 * Dev-only lab for the Spellbook (ADR 0185): `npm run dev`, then open
 * http://127.0.0.1:8000/dev/spellbook.html. The real window over a synthetic
 * snapshot: `?class=` picks the class by its data id, `?locked` locks the
 * assignments, `?scale=0.6` to 1.6 is the interface scale and `?bars=0` to 1
 * the share of the bars' default spells still on them. Not part of the
 * production build (vite.config.ts lists its pages).
 */
import "@fontsource-variable/alegreya/wght.css";
import "@fontsource/marcellus/400.css";
import { Theme } from "@radix-ui/themes";
import "@radix-ui/themes/styles.css";
import { createRoot } from "react-dom/client";
import { kitOf } from "../src/domain/classes";
import { WindowDock } from "../src/features/launcher/WindowDock";
import { updateConfig } from "../src/state/config";
import { engine, interaction } from "../src/state/session";
import "../src/styles/global.css";
import { TooltipProvider } from "../src/ui/Tooltip";

const query = new URLSearchParams(location.search);
const scale = Number(query.get("scale") ?? 1);
const playerClass = query.get("class") ?? "nightblade";
const kit = kitOf(playerClass);
const placed = Math.round(kit.length * Number(query.get("bars") ?? 0.75));
updateConfig((c) => {
  let next = 0;
  return {
    ...c,
    assignmentsLocked: query.has("locked"),
    bars: c.bars.map((bar) => ({
      ...bar,
      slots: bar.slots.map((slot) => ({
        id: slot.id,
        ability: next < placed ? kit[next++] : null,
      })),
    })),
  };
});
engine.set({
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
  playerClass,
});
interaction.set({ ...interaction.get(), panel: "spellbook" });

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
    </TooltipProvider>
  </Theme>,
);
