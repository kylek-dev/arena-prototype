import { useEffect, useState } from "react";
import { LOADING_ACCOUNT } from "../../runtime/account";
import { accountService } from "../../state/account";
import { forgeState, inventory, loadInventory } from "../../state/inventory";
import { createStore, useStore } from "../../state/store";
import { forgeWindowVisible } from "../../state/windows";
import { DockWindow } from "../../ui/DockWindow";
import { SearchField } from "../../ui/SearchField";
import { Forge } from "./Forge";

const NO_ACCOUNT = createStore(LOADING_ACCOUNT);
const close = () => forgeWindowVisible.set(false);

/** The window the hub's forge opens (ADR 0193). */
export function ForgeWindow() {
  const state = useStore(inventory, (i) => i);
  const account = useStore(accountService, (a) => a);
  const me = useStore(account?.state ?? NO_ACCOUNT, (s) => s.me);
  const [query, setQuery] = useState("");
  const guest = !!me && !me.account;
  useEffect(() => {
    if (forgeState.get().busy === null) forgeState.set({ busy: null, made: null, error: null });
    if (!guest) void loadInventory();
  }, [guest]);
  return (
    <DockWindow title="Forge" keyboardOwner={false} close={close} className="forge-window">
      {!guest && state.inventory ? (
        <>
          <SearchField label="Search infusions" value={query} onChange={setQuery} />
          <Forge read={state.inventory} query={query} />
        </>
      ) : (
        <p className="inventory-message" role="status">
          {guest
            ? "Log in on the launcher page to forge infusions."
            : state.status === "unavailable"
              ? "The forge is unavailable at the moment."
              : "Loading"}
        </p>
      )}
    </DockWindow>
  );
}
