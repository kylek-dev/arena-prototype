import {
  customLobbyVisible,
  draggingSpell,
  engine,
  interaction,
  scoreboardVisible,
  setPanel,
} from "../../state/session";
import { beforeMatch, customizerVisible } from "../../state/appearance";
import { useStore } from "../../state/store";
import { useEffect, useRef } from "react";
import {
  adminWindowVisible,
  characterWindowVisible,
  forgeWindowVisible,
  friendsWindowVisible,
  hubWindowVisible,
  inventoryWindowVisible,
  playWindowVisible,
  ritesWindowVisible,
} from "../../state/windows";
import { ForgeWindow } from "../rewards/ForgeWindow";
import { AdminWindow } from "../admin/AdminWindow";
import { useAdminPanelAllowed } from "../admin/access";
import { InventoryWindow } from "../rewards/InventoryWindow";
import { CharacterWindow } from "../character/CharacterWindow";
import { HubWindow } from "../hub/HubWindow";
import { DockWindow } from "../../ui/DockWindow";
import { Spellbook } from "../spellbook/Spellbook";
import { RitesWindow } from "../rites/RitesWindow";
import { FriendsWindow } from "./FriendsWindow";
import { PlayWindow } from "./PlayWindow";
import "../../ui/dock.css";

/** The window dock (playtest inbox): Spells, Rites, Friends, Play, Hub,
 * Character, Inventory, the Forge (ADR 0193) and the admin panel (ADR 0194)
 * open here, at the left middle of the screen, each the same size, side by
 * side in that order when several are open. */
export function WindowDock() {
  const spells = useStore(interaction, (s) => s.panel === "spellbook");
  const spectating = useStore(engine, (s) => Boolean(s?.spectating));
  const dragging = useStore(draggingSpell, (d) => d);
  const friends = useStore(friendsWindowVisible, (v) => v);
  const play = useStore(playWindowVisible, (v) => v);
  const hub = useStore(hubWindowVisible, (v) => v);
  const inventory = useStore(inventoryWindowVisible, (v) => v);
  const forge = useStore(forgeWindowVisible, (v) => v);
  const character = useStore(characterWindowVisible, (v) => v);
  const rites = useStore(ritesWindowVisible, (v) => v);
  const adminAllowed = useAdminPanelAllowed();
  const admin = useStore(adminWindowVisible, (v) => v) && adminAllowed;
  // Windows opened over a full-screen page are drawn above it. The Character
  // window, opened there to change class (the custom lobby, a challenge on
  // the launcher page) or to read a guide (the scoreboard's death recap),
  // closes with it; the page closed the others as it opened (App).
  const lobbyOpen = useStore(customLobbyVisible, (v) => v);
  const boardOpen = useStore(scoreboardVisible, (v) => v);
  const launcherPage = useStore(beforeMatch, (v) => v);
  const customizing = useStore(customizerVisible, (v) => v);
  const overlay = lobbyOpen || boardOpen || launcherPage || customizing;
  const raised = lobbyOpen || boardOpen || (overlay && character);
  const hadOverlay = useRef(overlay);
  useEffect(() => {
    if (hadOverlay.current && !overlay) characterWindowVisible.set(false);
    hadOverlay.current = overlay;
  }, [overlay]);
  const showSpells = spells && !spectating;
  const showRites = rites && !spectating;
  const shown =
    showSpells || showRites || friends || play || hub || character || inventory || forge || admin;
  if (!shown) return null;
  return (
    <div className={raised ? "window-dock raised" : "window-dock"}>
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
      {forge && <ForgeWindow />}
      {admin && <AdminWindow />}
    </div>
  );
}
