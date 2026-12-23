import { useEffect } from "react";
import { LOADING_ACCOUNT } from "../../runtime/account";
import { accountService } from "../../state/account";
import { inventoryUnseen } from "../../state/progress";
import { createStore, useStore } from "../../state/store";
import { inventoryWindowVisible } from "../../state/windows";
import { DockWindow } from "../../ui/DockWindow";
import { Inventory } from "./Inventory";

const NO_ACCOUNT = createStore(LOADING_ACCOUNT);

/** I: the account's items in tabs, with its level and currencies, in game
 * (ADRs 0090, 0153); the ranked standings are in the Character window.
 * Opening it clears the new-item marker. */
export function InventoryWindow() {
  const account = useStore(accountService, (a) => a);
  const me = useStore(account?.state ?? NO_ACCOUNT, (s) => s.me);
  useEffect(() => {
    inventoryUnseen.set(false);
  }, []);
  return (
    <DockWindow
      title="Inventory"
      keyboardOwner={false}
      close={() => inventoryWindowVisible.set(false)}
      className="inventory-window kit-panel kit-tabbed"
    >
      {me && !me.account ? (
        <p className="play-status inventory-message">
          Log in on the launcher page to keep rewards, items and a ranked standing.
        </p>
      ) : (
        <Inventory />
      )}
    </DockWindow>
  );
}
