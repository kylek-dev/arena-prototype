import { Tabs } from "@radix-ui/themes";
import { useEffect } from "react";
import { shownName } from "../../domain/account";
import { classById, classLabel, hasGuide } from "../../domain/classes";
import { IDLE_QUEUE } from "../../domain/matchmaking";
import { type LinkState, inMatch } from "../../domain/network";
import { levelShare, levelText, ownedTitles } from "../../domain/rewards";
import { LOADING_ACCOUNT } from "../../runtime/account";
import { accountService } from "../../state/account";
import { inventory, loadInventory } from "../../state/inventory";
import { matchQueue, networkLink } from "../../state/network";
import { createStore, useStore } from "../../state/store";
import {
  characterTab,
  type CharacterTab,
  characterWindowVisible,
  guideClass,
} from "../../state/windows";
import { Button } from "../../ui/Button";
import { DockWindow } from "../../ui/DockWindow";
import { Hint } from "../../ui/Tooltip";
import { ClassGuide } from "../class-guide/ClassGuide";
import { ClassSelect, useChosenClass } from "../class-picker/ClassSelect";
import { StatPoints } from "./StatPoints";
import { TitledName } from "../rewards/TitledName";
import "../rewards/rewards.css";
import "./character.css";

const NO_ACCOUNT = createStore(LOADING_ACCOUNT);
const NO_QUEUE = createStore(IDLE_QUEUE);
const NO_LINK = createStore<LinkState>({ phase: "idle", attempt: 0, ended: null, status: null });

const TABS: readonly { id: CharacterTab; label: string; hint: string }[] = [
  { id: "stats", label: "Stats", hint: "Spend your class's stat points." },
  { id: "guide", label: "Class guide", hint: "How to play your class, and its abilities." },
];

/** The character's name as the world shows it, with its title. */
function CharacterName() {
  const account = useStore(accountService, (a) => a);
  const me = useStore(account?.state ?? NO_ACCOUNT, (s) => s.me);
  const read = useStore(inventory, (i) => i.inventory);
  const name = shownName(me);
  const title = read
    ? (ownedTitles(read.items).find((t) => t.id === read.equippedTitle) ?? null)
    : null;
  if (!name) return null;
  return (
    <h3 className="character-name">
      <TitledName name={name} title={title} />
    </h3>
  );
}

/** The level, from the inventory, under what scrolls. */
function Level() {
  const read = useStore(inventory, (i) => i.inventory);
  useEffect(() => {
    void loadInventory();
  }, []);
  if (!read) return null;
  return (
    <section className="inventory-level" aria-label="Level">
      <div
        className="rewards-bar kit-bar"
        role="meter"
        aria-label="Experience"
        aria-valuemin={0}
        aria-valuemax={read.level.needed}
        aria-valuenow={read.level.into}
        aria-valuetext={levelText(read.level)}
      >
        <span style={{ width: `${Math.round(levelShare(read.level) * 100)}%` }} />
      </div>
      <span className="inventory-level-text">{levelText(read.level)}</span>
    </section>
  );
}

/** The guide of the player's class, or of another one asked for (an
 * opponent's), then with its name and the way back. */
function Guide({ own }: { own: string }) {
  const asked = useStore(guideClass, (g) => g);
  const id = asked && hasGuide(asked) ? asked : own;
  const row = classById(id);
  const mine = classById(own);
  if (!row) return null;
  return (
    <>
      {id !== own && mine && (
        <Button
          size="1"
          variant="soft"
          color="gray"
          className="character-guide-back"
          onClick={() => guideClass.set(null)}
        >
          ‹ {classLabel(mine)} guide
        </Button>
      )}
      <ClassGuide key={id} row={row} heading={id !== own} />
    </>
  );
}

/** U: the character (ADRs 0153, 0192): its name and title and its class,
 * the one place it is chosen, over the class's stat points (ADR 0168) and
 * guide (ADR 0124) in tabs, with the level in the footer. Guests have all
 * but the name and level. */
export function CharacterWindow() {
  const account = useStore(accountService, (a) => a);
  const me = useStore(account?.state ?? NO_ACCOUNT, (s) => s.me);
  const guest = me !== null && !me.account;
  const tab = useStore(characterTab, (t) => t);
  const queue = useStore(matchQueue, (q) => q);
  const custom = useStore(queue?.state ?? NO_QUEUE, (s) => s.lobby !== null);
  const link = useStore(networkLink, (l) => l);
  const playing = useStore(link?.state ?? NO_LINK, inMatch);
  const own = useChosenClass(custom);
  const read = useStore(guideClass, (g) => g);
  return (
    <DockWindow
      title="Character"
      keyboardOwner={false}
      close={() => characterWindowVisible.set(false)}
      className="character-window kit-tabbed"
    >
      <Tabs.Root
        className="play-tabs"
        value={tab}
        onValueChange={(value) => characterTab.set(value as CharacterTab)}
      >
        <Tabs.List className="play-tabs-list kit-tabs" aria-label="Character" size="1">
          {TABS.map((entry) => (
            // The tooltip sits inside the trigger, as in the Play window.
            <Tabs.Trigger key={entry.id} value={entry.id} className="kit-tab">
              <Hint text={entry.hint} className="kit-tooltip">
                <span className="kit-tab-label">{entry.label}</span>
              </Hint>
            </Tabs.Trigger>
          ))}
        </Tabs.List>
        <div className="character-head">
          {!guest && <CharacterName />}
          <ClassSelect custom={custom} />
          {playing && (
            <p className="character-note">Class and stat changes apply from your next match.</p>
          )}
        </div>
        {/* Another class's guide, or another tab, opens at its top. */}
        <Tabs.Content
          key={`${tab} ${read ?? own}`}
          value={tab}
          className="play-tab-panel character-panel kit-above-divider"
        >
          {tab === "stats" ? <StatPoints /> : <Guide own={own} />}
        </Tabs.Content>
      </Tabs.Root>
      <div className="character-foot kit-divided">
        {guest ? (
          <p className="play-status">Log in on the launcher page to earn levels.</p>
        ) : (
          <Level />
        )}
      </div>
    </DockWindow>
  );
}
