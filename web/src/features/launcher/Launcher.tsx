import { inMatch as inMatchOf } from "../../domain/network";
import { Hint } from "../../ui/Tooltip";
import { Placed } from "../../ui/Placed";
import { updateConfig, useConfigSelector } from "../../state/config";
import { characterKits, customizerVisible } from "../../state/appearance";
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
  /** The full tooltip: what the window is for, or why it is not available. */
  hint: string;
  open: boolean;
  disabled: boolean;
  toggle: () => void;
  /** Something new to see inside (a new item). */
  marked?: boolean;
};

/** The in-game launcher (playtest inbox): a row of icon buttons, each with
 * its key in the corner and a full tooltip, that open the Play, Friends, Hub,
 * Character, Inventory, Spells, Rites and Customize windows, and last the
 * game menu. Character's letter is its key, U, as C is Customize's (ADR 0153).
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
  const customizing = useStore(customizerVisible, (v) => v);
  const kits = useStore(characterKits, (k) => k.length > 0);
  const link = useStore(networkLink, (l) => l);
  const inMatch = useStore(link?.state ?? NO_LINK, inMatchOf);
  const statusSpectator = useStore(link?.state ?? NO_LINK, (s) => Boolean(s.status?.spectator));
  const engineSpectating = useStore(engine, (s) => Boolean(s?.spectating));
  const spectating = statusSpectator || engineSpectating;
  const menuKey = useConfigSelector((c) => c.bindings.menu?.find(Boolean) ?? null);

  const entries: Entry[] = [
    {
      id: "play",
      letter: "P",
      name: "Play",
      hint: "Play: practice, join a public queue, or host a custom match.",
      open: play,
      disabled: false,
      toggle: () => (play ? playWindowVisible.set(false) : openPlay()),
    },
    {
      id: "friends",
      letter: "F",
      name: "Friends",
      hint: "Friends: view your friends, add players, and manage requests.",
      open: friends,
      disabled: false,
      toggle: () => friendsWindowVisible.set(!friends),
    },
    {
      id: "hub",
      letter: "H",
      name: "Hub",
      hint: "Hub: the players around you. Whisper to them, invite them, add them as friends or block them.",
      open: hub,
      disabled: false,
      toggle: () => hubWindowVisible.set(!hub),
    },
    {
      id: "character",
      letter: "U",
      name: "Character",
      hint: "Character: your level and your ranked standings.",
      open: character,
      disabled: false,
      toggle: () => characterWindowVisible.set(!character),
    },
    {
      id: "inventory",
      letter: "I",
      name: "Inventory",
      hint: unseen
        ? "Inventory: a new item has arrived. Your bags, infusions, forge, titles and collection."
        : "Inventory: your bags, infusions, forge, titles and collection.",
      open: inventory,
      disabled: false,
      toggle: () => inventoryWindowVisible.set(!inventory),
      marked: unseen,
    },
    {
      id: "spells",
      letter: "S",
      name: "Spells",
      hint: spectating
        ? "Spells are unavailable while spectating."
        : "Spells: drag spells onto your action bars.",
      open: panel === "spellbook",
      disabled: spectating,
      toggle: () => setPanel(panel === "spellbook" ? null : "spellbook"),
    },
    {
      id: "rites",
      letter: "R",
      name: "Rites",
      hint: spectating
        ? "Rites are unavailable while spectating."
        : "Rites: write your own casting orders and put them on your action bars.",
      open: rites,
      disabled: spectating,
      toggle: () => ritesWindowVisible.set(!rites),
    },
    {
      id: "customize",
      letter: "C",
      name: "Customize character",
      hint: !kits
        ? "Customization is unavailable because no character is loaded."
        : inMatch
          ? "Customization is unavailable during a match."
          : "Customize character: change your fighter's appearance.",
      open: customizing,
      disabled: !kits || inMatch,
      toggle: () => {
        setPanel(null);
        customizerVisible.set(!customizing);
      },
    },
    {
      id: "menu",
      letter: menuKey ? shortLabel(menuKey) : "",
      name: "Game menu",
      hint: "Game menu: settings, key bindings, and leaving the game.",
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
            <Hint key={entry.id} text={entry.hint} side="top">
              <button
                type="button"
                className="launcher-button"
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
