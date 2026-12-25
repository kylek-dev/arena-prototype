import { Button, Text } from "@radix-ui/themes";
import { useEffect, useRef } from "react";
import { PRIVACY_URL } from "../../domain/account";
import { LOADING_ACCOUNT } from "../../runtime/account";
import { enterGame } from "../../runtime/hub";
import { accountService } from "../../state/account";
import {
  beforeMatch,
  characterKits,
  characterMade,
  customizerVisible,
} from "../../state/appearance";
import { engine, error } from "../../state/session";
import { createStore, useStore } from "../../state/store";
import { arenaReady } from "../loading/Loading";
import { AccountBar } from "./AccountBar";
import { News } from "./News";
import { PartyStatus } from "./PartyStatus";
import "./launcher-page.css";

const NO_ACCOUNT = createStore(LOADING_ACCOUNT);

/**
 * The launcher page (planning/issues/launcher-page.md): what a visitor sees
 * before entering the game. A top bar with the game's name and the account
 * (log in or sign up, a guest's name, a logged-in player's menu: name,
 * log out, delete), the way in, and the news, which admins post here. It
 * covers the whole window while the arena loads behind it, so Enter is
 * immediate once it is ready.
 */
export function LauncherPage() {
  const visible = useStore(beforeMatch, (v) => v);
  const account = useStore(accountService, (a) => a);
  const admin = useStore(account?.state ?? NO_ACCOUNT, (s) => !!s.me?.admin);
  const ready = useStore(engine, (s) => arenaReady(s));
  const failure = useStore(error, (s) => s);
  // Until this device holds a character, its first one is made from here;
  // afterwards the hub's mirror changes it (ADR 0193).
  const creating = useStore(customizerVisible, (v) => v);
  const made = useStore(characterMade, (v) => v);
  const kits = useStore(characterKits, (k) => k.length > 0);
  const enter = useRef<HTMLButtonElement>(null);
  // The page takes the keyboard from the hidden arena: Enter is one key away.
  useEffect(() => {
    if (visible && !creating) enter.current?.focus();
  }, [visible, creating]);
  if (!visible || creating) return null;
  return (
    <section className="launcher-page" aria-label="Launcher" data-keyboard-owner="true">
      <header className="launcher-top">
        <span className="launcher-brand">Arena Prototype</span>
        <AccountBar />
      </header>
      <main className="launcher-main">
        <div className="launcher-hero">
          <h1>Welcome to the arena</h1>
          <Text as="p" size="3" color="gray">
            Meet other players in the hub, queue for matches, or practice on your own.
          </Text>
          <div className="launcher-page-enter">
            <div className="launcher-page-ways">
              <Button ref={enter} size="4" onClick={enterGame}>
                Enter the game
              </Button>
              {!made && kits && (
                <Button
                  size="4"
                  variant="surface"
                  color="gray"
                  onClick={() => customizerVisible.set(true)}
                >
                  Create your character
                </Button>
              )}
            </div>
            <Text size="1" color="gray" role="status">
              {failure
                ? "The arena could not be started. Enter it to see why."
                : ready
                  ? "The arena is ready."
                  : "The arena is loading. You can enter now or when it is ready."}
            </Text>
          </div>
          <PartyStatus />
        </div>
        <News admin={admin} />
      </main>
      <footer className="launcher-page-footer">
        <a href={PRIVACY_URL} target="_blank" rel="noopener">
          Privacy notice
        </a>
      </footer>
    </section>
  );
}
