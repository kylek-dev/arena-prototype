import { Hint } from "../../ui/Tooltip";
import { Placed } from "../../ui/Placed";
import { updateConfig, useConfigSelector } from "../../state/config";
import { networkLink } from "../../state/network";
import { engine, interaction, setPanel } from "../../state/session";
import { createStore, useStore } from "../../state/store";
import {
  characterWindowVisible,
  friendsWindowVisible,
  hubWindowVisible,
  inventoryWindowVisible,
  openPlay,
  playWindowVisible,
  ritesWindowVisible,
} from "../../state/windows";
import { inventoryUnseen } from "../../state/progress";
import type { LinkState } from "../../domain/network";
import { shortLabel } from "../../domain/bindings/model";
import { MENU_ICONS, type MenuId } from "./menu-icons";
import "./launcher.css";

const NO_LINK = createStore<LinkState>({ phase: "idle", attempt: 0, ended: null, status: null });

type Entry = {
  id: MenuId;
  /** Its key, shown small in the corner (and as the button until its icon exists). */
  letter: string;
  name: string;
  /** What the tooltip says in place of the name: news, or why it is not available. */
  hint?: string;
  open: boolean;
  disabled: boolean;
  toggle: () => void;
  /** Something new to see inside (a new item). */
  marked?: boolean;
};

/** The in-game launcher (playtest inbox): a row of icon buttons, each with
 * its name in a tooltip, that open the Play, Friends, Hub,
 * Character, Inventory, Spells and Rites windows, and last the game menu.
 * Character's letter is its key, U (ADR 0153). The appearance and the forge
 * have no button: they open at their stations in the hub (ADR 0193).
 * A button whose icon (menu-icons.ts) is not made yet shows its letter.
 * Its own frame, movable with the layout editor; the chat is independent. */
export function Launcher() {
  const value = useConfigSelector((c) => c.frames.launcher);
  const editing = useStore(interaction, (s) => s.layout);
  const panel = useStore(interaction, (s) => s.panel);
  const play = useStore(playWindowVisible, (v) => v);
  const friends = useStore(friendsWindowVisible, (v) => v);
  const hub = useStore(hubWindowVisible, (v) => v);
  const inventory = useStore(inventoryWindowVisible, (v) => v);
  const character = useStore(characterWindowVisible, (v) => v);
  const rites = useStore(ritesWindowVisible, (v) => v);
  const unseen = useStore(inventoryUnseen, (v) => v);
  const link = useStore(networkLink, (l) => l);
  const statusSpectator = useStore(link?.state ?? NO_LINK, (s) => Boolean(s.status?.spectator));
  const engineSpectating = useStore(engine, (s) => Boolean(s?.spectating));
  const spectating = statusSpectator || engineSpectating;
  const menuKey = useConfigSelector((c) => c.bindings.menu?.find(Boolean) ?? null);

  const entries: Entry[] = [
    {
      id: "play",
      letter: "P",
      name: "Play",
      open: play,
      disabled: false,
      toggle: () => (play ? playWindowVisible.set(false) : openPlay()),
    },
    {
      id: "friends",
      letter: "F",
      name: "Friends",
      open: friends,
      disabled: false,
      toggle: () => friendsWindowVisible.set(!friends),
    },
    {
      id: "hub",
      letter: "H",
      name: "Hub",
      open: hub,
      disabled: false,
      toggle: () => hubWindowVisible.set(!hub),
    },
    {
      id: "character",
      letter: "U",
      name: "Character",
      open: character,
      disabled: false,
      toggle: () => characterWindowVisible.set(!character),
    },
    {
      id: "inventory",
      letter: "I",
      name: "Inventory",
      hint: unseen ? "Inventory: new item" : undefined,
      open: inventory,
      disabled: false,
      toggle: () => inventoryWindowVisible.set(!inventory),
      marked: unseen,
    },
    {
      id: "spells",
      letter: "S",
      name: "Spells",
      hint: spectating ? "Not available while spectating." : undefined,
      open: panel === "spellbook",
      disabled: spectating,
      toggle: () => setPanel(panel === "spellbook" ? null : "spellbook"),
    },
    {
      id: "rites",
      letter: "R",
      name: "Rites",
      hint: spectating ? "Not available while spectating." : undefined,
      open: rites,
      disabled: spectating,
      toggle: () => ritesWindowVisible.set(!rites),
    },
    {
      id: "menu",
      letter: menuKey ? shortLabel(menuKey) : "",
      name: "Game menu",
      open: panel === "menu" || panel === "settings",
      disabled: false,
      toggle: () => setPanel("menu"),
    },
  ];
  return (
    <Placed
      id="launcher"
      value={value}
      onChange={(next) => updateConfig((c) => ({ ...c, frames: { ...c.frames, launcher: next } }))}
    >
      <nav className="launcher" aria-label="Windows">
        {entries.map((entry) => {
          const icon = MENU_ICONS[entry.id];
          return (
            <Hint key={entry.id} text={entry.hint ?? entry.name} side="top">
              <button
                type="button"
                className="launcher-button kit-button"
                data-menu={entry.id}
                aria-label={entry.marked ? `${entry.name} (new item)` : entry.name}
                aria-pressed={entry.open}
                aria-disabled={entry.disabled || undefined}
                tabIndex={editing ? -1 : 0}
                onClick={() => {
                  if (!entry.disabled) entry.toggle();
                }}
              >
                {/* Just the icon (the user's request of 2026-12-21): no key on it. */}
                {icon ? (
                  <img className="launcher-icon" src={icon} alt="" draggable={false} />
                ) : (
                  <span className="launcher-letter" aria-hidden="true">
                    {entry.letter || "\u2261"}
                  </span>
                )}
                {entry.marked && <span className="launcher-marker" aria-hidden="true" />}
              </button>
            </Hint>
          );
        })}
      </nav>
    </Placed>
  );
}
