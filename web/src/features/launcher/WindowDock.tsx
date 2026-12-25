import {
  customLobbyVisible,
  draggingSpell,
  engine,
  interaction,
  scoreboardVisible,
  setPanel,
} from "../../state/session";
import { useStore } from "../../state/store";
import { useEffect, useRef } from "react";
import {
  adminWindowVisible,
  characterWindowVisible,
  classGuide,
  closeClassGuide,
  friendsWindowVisible,
  hubWindowVisible,
  inventoryWindowVisible,
  playWindowVisible,
  ritesWindowVisible,
} from "../../state/windows";
import { AdminWindow } from "../admin/AdminWindow";
import { useAdminPanelAllowed } from "../admin/access";
import { InventoryWindow } from "../rewards/InventoryWindow";
import { CharacterWindow } from "../character/CharacterWindow";
import { HubWindow } from "../hub/HubWindow";
import { DockWindow } from "../../ui/DockWindow";
import { Spellbook } from "../spellbook/Spellbook";
import { RitesWindow } from "../rites/RitesWindow";
import { ClassGuideWindow } from "../class-guide/ClassGuide";
import { FriendsWindow } from "./FriendsWindow";
import { PlayWindow } from "./PlayWindow";
import "../../ui/dock.css";

/** The window dock (playtest inbox): Spells, Rites, Friends, Play, Hub, Character,
 * Inventory, the admin panel (ADR 0194) and the class guide (ADR 0124) open here, at the left middle of the
 * screen, each the same size, side by side in that order when several are
 * open. */
export function WindowDock() {
  const spells = useStore(interaction, (s) => s.panel === "spellbook");
  const spectating = useStore(engine, (s) => Boolean(s?.spectating));
  const dragging = useStore(draggingSpell, (d) => d);
  const friends = useStore(friendsWindowVisible, (v) => v);
  const play = useStore(playWindowVisible, (v) => v);
  const hub = useStore(hubWindowVisible, (v) => v);
  const inventory = useStore(inventoryWindowVisible, (v) => v);
  const character = useStore(characterWindowVisible, (v) => v);
  const rites = useStore(ritesWindowVisible, (v) => v);
  const adminAllowed = useAdminPanelAllowed();
  const admin = useStore(adminWindowVisible, (v) => v) && adminAllowed;
  const guide = useStore(classGuide, (g) => g !== null);
  // Windows opened over the custom lobby or the scoreboard are drawn above
  // them. The class guide opened from the custom lobby's picker or the
  // scoreboard's death recap (ADR 0124) closes
  // with them rather than staying behind (they close the other windows as
  // they open, App).
  const lobbyOpen = useStore(customLobbyVisible, (v) => v);
  const boardOpen = useStore(scoreboardVisible, (v) => v);
  const overlay = lobbyOpen || boardOpen;
  const hadOverlay = useRef(overlay);
  useEffect(() => {
    if (hadOverlay.current && !overlay) closeClassGuide();
    hadOverlay.current = overlay;
  }, [overlay]);
  const showSpells = spells && !spectating;
  const showRites = rites && !spectating;
  const shown =
    showSpells || showRites || friends || play || hub || character || inventory || admin || guide;
  if (!shown) return null;
  return (
    <div className={overlay ? "window-dock raised" : "window-dock"}>
      {showSpells && (
        <DockWindow
          title="Spells"
          keyboardOwner={false}
          close={() => setPanel(null)}
          // A dragged spell drops onto the action bars through the window.
          className={`spells-window ${dragging ? "drag-through" : ""}`}
        >
          <Spellbook />
        </DockWindow>
      )}
      {showRites && <RitesWindow />}
      {friends && <FriendsWindow />}
      {play && <PlayWindow />}
      {hub && <HubWindow />}
      {character && <CharacterWindow />}
      {inventory && <InventoryWindow />}
      {admin && <AdminWindow />}
      {guide && <ClassGuideWindow />}
    </div>
  );
}
