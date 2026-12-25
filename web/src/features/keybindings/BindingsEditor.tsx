import { useState } from "react";
import { SPELLS } from "../../domain/abilities/catalog";
import type { Bar } from "../../domain/action-bars/model";
import { actionList, defaults, label } from "../../domain/bindings/model";
import { useConfigSelector, updateConfig } from "../../state/config";
import { captureMessage, acceptBinding, pendingBinding } from "../../state/binding-capture";
import { interaction } from "../../state/session";
import { useStore } from "../../state/store";
import { SearchField } from "../../ui/SearchField";
import { matches } from "../../domain/search";
import { Modal } from "../../ui/Dialog";

/** Every built-in action's name as the player reads it. */
const NAMES: Record<string, string> = {
  forward: "Move forward",
  back: "Move backward",
  left: "Strafe left",
  right: "Strafe right",
  autorun: "Autorun",
  jump: "Jump",
  toggleSheath: "Sheathe / draw weapon",
  interact: "Interact",
  stopCasting: "Stop casting",
  nextTarget: "Next enemy (in front)",
  previousTarget: "Previous enemy (in front)",
  clearTarget: "Clear target",
  setFocus: "Focus the target",
  clearFocus: "Clear focus",
  targetFocus: "Target the focus",
  menu: "Game menu",
  settings: "Settings",
  spellbook: "Spells",
  inventory: "Inventory",
  rites: "Rites",
  character: "Character",
  combatLog: "Combat log",
  deathRecap: "Death recap",
  adminPanel: "Admin panel",
  quickBind: "Quick binding",
  layout: "Edit layout",
  toggleEnemyNameplates: "Toggle enemy nameplates",
  toggleFriendlyNameplates: "Toggle friendly nameplates",
  toggleMute: "Mute / unmute sound",
  reset: "Reset practice",
};

/** The groups the list shows, in order; action bar slots come last, a
 * group per bar. */
const GROUPS: { id: string; title: string; actions: string[] }[] = [
  {
    id: "movement",
    title: "Movement",
    actions: ["forward", "back", "left", "right", "autorun", "jump"],
  },
  {
    id: "combat",
    title: "Targeting and combat",
    actions: [
      "nextTarget",
      "previousTarget",
      "clearTarget",
      "setFocus",
      "clearFocus",
      "targetFocus",
      "stopCasting",
      "toggleSheath",
      "interact",
    ],
  },
  {
    id: "interface",
    title: "Interface",
    actions: [
      "menu",
      "settings",
      "spellbook",
      "rites",
      "character",
      "inventory",
      "combatLog",
      "deathRecap",
      "adminPanel",
      "quickBind",
      "layout",
      "toggleEnemyNameplates",
      "toggleFriendlyNameplates",
      "toggleMute",
      "reset",
    ],
  },
];

/** An action's name: a built-in's own, or a slot's bar, place and spell. */
function actionName(action: string, bars: readonly Bar[] = []) {
  if (!action.startsWith("slot:")) return NAMES[action] ?? action;
  const id = action.slice(5);
  for (const [b, bar] of bars.entries()) {
    const index = bar.slots.findIndex((s) => s.id === id);
    if (index >= 0) {
      const ability = bar.slots[index].ability;
      return `Bar ${b + 1} · Slot ${index + 1}${ability ? ` (${SPELLS[ability].name})` : ""}`;
    }
  }
  return "Action bar slot";
}

export function BindingConflict() {
  const pending = useStore(pendingBinding, (s) => s);
  const bars = useConfigSelector((c) => c.bars);
  return (
    pending && (
      <Modal title="Binding conflict" close={() => pendingBinding.set(null)}>
        <p>
          {label(pending.value)} is assigned to{" "}
          {pending.conflicts
            .map(
              (c) => `${actionName(c.action, bars)} (${c.entry === 0 ? "primary" : "secondary"})`,
            )
            .join(", ")}
          . Replace those bindings?
        </p>
        <div className="row">
          <button
            className="kit-button kit-main"
            onClick={() => acceptBinding(pending.action, pending.entry, pending.value, true)}
          >
            Replace
          </button>
          <button className="kit-button" onClick={() => pendingBinding.set(null)}>
            Cancel
          </button>
        </div>
      </Modal>
    )
  );
}

const FILTERS = [
  { id: "all", label: "All" },
  { id: "movement", label: "Movement" },
  { id: "combat", label: "Targeting" },
  { id: "interface", label: "Interface" },
  { id: "slots", label: "Action bars" },
];

/** The keybindings, all of them with their own search and filters; or, for
 * the settings window's search, those that `query` finds. */
export function BindingsEditor({ query: asked = "" }: { query?: string }) {
  const bindings = useConfigSelector((c) => c.bindings),
    bars = useConfigSelector((c) => c.bars);
  const capture = useStore(interaction, (s) => s.capture),
    message = useStore(captureMessage, (s) => s);
  const [search, setSearch] = useState(""),
    [filter, setFilter] = useState("all");
  const all = actionList(bars);
  const listed = new Set(GROUPS.flatMap((g) => g.actions));
  // Built-in actions no group names (none today) still show, under Other.
  const groups = [
    ...GROUPS.map((g) => ({ ...g, actions: g.actions.filter((a) => all.includes(a)) })),
    {
      id: "interface",
      title: "Other",
      actions: all.filter((a) => !a.startsWith("slot:") && !listed.has(a)),
    },
    ...bars.map((bar, b) => ({
      id: "slots",
      title: `Action bar ${b + 1}`,
      actions: bar.slots.map((s) => `slot:${s.id}`),
    })),
  ];
  const query = (asked || search).trim();
  const shown = groups
    .filter((g) => filter === "all" || g.id === filter)
    .map((g) => ({
      ...g,
      actions: g.actions.filter(
        (a) =>
          !query ||
          matches(query, actionName(a, bars), a) ||
          bindings[a]?.some((c) => c && label(c).toLowerCase() === query.toLowerCase()),
      ),
    }))
    .filter((g) => g.actions.length);
  return (
    <div className="bindings">
      <div className="bindings-toolbar" hidden={!!asked}>
        <SearchField
          className="bindings-search"
          label="Search actions"
          placeholder="Search actions or keys"
          value={search}
          onChange={setSearch}
        />
        <div className="segmented kit-well" role="group" aria-label="Show">
          {FILTERS.map((f) => (
            <button
              key={f.id}
              type="button"
              className="kit-pick"
              aria-pressed={filter === f.id}
              onClick={() => setFilter(f.id)}
            >
              {f.label}
            </button>
          ))}
        </div>
      </div>
      <p role="status" className="bindings-status">
        {capture
          ? `Press a key, the middle or a side mouse button, or turn the wheel for ${actionName(capture.action, bars)} · Escape cancels`
          : message}
      </p>
      {capture && (
        <Modal
          title={`Bind ${actionName(capture.action, bars)}`}
          description={`Press a physical key, the middle or a side mouse button, or turn the mouse wheel for the ${capture.entry === 0 ? "primary" : "secondary"} binding. Shift chords are supported. ${capture.action === "menu" ? "Escape can be assigned here; use Cancel to leave." : "Escape cancels."} Browser/OS shortcuts remain reserved.`}
          className="capture-dialog"
          escapeBlocked
          close={() => interaction.set({ ...interaction.get(), capture: null })}
        >
          <p role="status">{message || "Waiting for a supported key…"}</p>
          <button
            className="kit-button"
            onClick={() => interaction.set({ ...interaction.get(), capture: null })}
          >
            Cancel capture
          </button>
        </Modal>
      )}
      <div className="binding-table" role="table" aria-label="Keybindings">
        <div className="binding-head" role="row">
          <span role="columnheader">Action</span>
          <span role="columnheader">Primary</span>
          <span role="columnheader">Secondary</span>
        </div>
        {shown.map((group) => (
          <div key={group.title} role="rowgroup" className="binding-group">
            <div className="binding-group-title" role="row">
              <span role="cell" aria-colspan={3}>
                <h4>{group.title}</h4>
              </span>
            </div>
            {group.actions.map((action) => (
              <div className="binding-row" role="row" key={action}>
                <span role="rowheader" className="binding-name">
                  {actionName(action, bars)}
                </span>
                {([0, 1] as const).map((entry) => {
                  const value = bindings[action]?.[entry] ?? null;
                  const which = entry === 0 ? "primary" : "secondary";
                  const name = actionName(action, bars);
                  return (
                    <span role="cell" className="binding-cell" key={entry}>
                      <button
                        type="button"
                        aria-label={`Bind ${name} ${which}`}
                        className={`keycap kit-button${value ? "" : " unbound"}${
                          capture?.action === action && capture.entry === entry ? " selected" : ""
                        }`}
                        onClick={() => {
                          captureMessage.set("");
                          interaction.set({ ...interaction.get(), capture: { action, entry } });
                        }}
                      >
                        {value ? label(value) : "—"}
                      </button>
                      <button
                        type="button"
                        className="keycap-clear"
                        aria-label={`Clear ${name} ${which}`}
                        title="Clear"
                        disabled={!value}
                        onClick={() => acceptBinding(action, entry, null)}
                      >
                        ×
                      </button>
                    </span>
                  );
                })}
              </div>
            ))}
          </div>
        ))}
      </div>
      {!asked && !shown.length && <p className="bindings-empty">No action matches “{search}”.</p>}
      <div className="bindings-footer" hidden={!!asked}>
        <p className="setting-hint">
          Keys are physical positions, so a printed letter may differ on non-US keyboards. Plain
          keys and Shift chords work; Ctrl, Alt, Meta and function keys stay with the browser. An
          unbound Shift+Tab leaves the game for the page.
        </p>
        <button
          type="button"
          className="kit-button"
          onClick={() => updateConfig((c) => ({ ...c, bindings: defaults(c.bars) }))}
        >
          Restore default keys
        </button>
      </div>
    </div>
  );
}
