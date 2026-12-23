import { Button } from "../../ui/Button";
import { useMemo, useState } from "react";
import type { Snapshot } from "../../bridge/snapshot";
import { SPELLS } from "../../domain/abilities/catalog";
import { slotEmpty } from "../../domain/action-bars/model";
import { parseRite, RITE_GUIDE } from "../../domain/rites/language";
import {
  MAX_RITE_NAME,
  MAX_RITE_TEXT,
  MAX_RITES,
  type RiteLine,
  type SavedRite,
} from "../../domain/rites/types";
import type { SpellKey } from "../../generated/spells";
import { riteDisplay } from "../../runtime/rites";
import { beginSpellPress } from "../../runtime/spell-drag";
import { createRite, deleteRite, placeRite, updateRite } from "../../state/rites";
import { config, useConfigSelector } from "../../state/config";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { ritesWindowVisible } from "../../state/windows";
import { DockWindow } from "../../ui/DockWindow";
import { SpellIcon } from "../abilities/SpellIcon";
import "./rites.css";

const NO_RITES: SavedRite[] = [];

/** The spell a line casts first (a sequence's first step). */
function firstSpell(lines: readonly RiteLine[]): SpellKey | null {
  const line = lines[0];
  if (!line) return null;
  return line.kind === "cast" ? line.step.spell : (line.steps[0]?.spell ?? null);
}

/** A spell's icon, or a plain mark for a rite that names none yet. */
function RiteIcon({ spell }: { spell: SpellKey | null }) {
  const meta = spell ? SPELLS[spell] : undefined;
  return (
    <span className="rite-icon kit-slot" aria-hidden="true">
      {meta ? <SpellIcon spell={meta} /> : <span className="spell-symbol">·</span>}
    </span>
  );
}

/** Rites (the user's request of 2026-12-21): the game's macros. A list of
 * the player's saved rites, an editor for the chosen one (its name and
 * text, read as it is typed, each problem under it by line), what its next
 * press would do, a way onto the action bars and the guide to the
 * language. */
export function RitesWindow() {
  const rites = useConfigSelector((c) => c.rites ?? NO_RITES);
  const [chosen, setChosen] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [notice, setNotice] = useState("");
  const selected = rites.find((rite) => rite.id === chosen) ?? rites[0] ?? null;
  const full = rites.length >= MAX_RITES;

  function choose(id: string) {
    setChosen(id);
    setConfirming(false);
    setNotice("");
  }

  function create() {
    if (full) return;
    const id = createRite(`Rite ${rites.length + 1}`, "");
    if (id) choose(id);
  }

  return (
    <DockWindow
      title="Rites"
      keyboardOwner={false}
      close={() => ritesWindowVisible.set(false)}
      className="rites-window"
    >
      <div className="rites stack">
        <p className="rites-subtitle">Write your own casting orders.</p>
        <div className="rites-toolbar">
          <Button
            variant="surface"
            size="1"
            className="action-button"
            disabled={full}
            onClick={create}
          >
            New rite
          </Button>
          <span className="rites-count">
            {rites.length} of {MAX_RITES}
          </span>
        </div>
        {rites.length === 0 ? (
          <p className="rites-empty">No rites yet. Choose New rite to write one.</p>
        ) : (
          <ul className="rites-list" aria-label="Your rites">
            {rites.map((rite) => (
              <RiteEntry
                key={rite.id}
                rite={rite}
                selected={rite.id === selected?.id}
                choose={() => choose(rite.id)}
              />
            ))}
          </ul>
        )}
        {selected && (
          <RiteEditor
            key={selected.id}
            rite={selected}
            confirming={confirming}
            setConfirming={setConfirming}
            notice={notice}
            setNotice={setNotice}
            removed={() => {
              setChosen(null);
              setConfirming(false);
              setNotice("");
            }}
          />
        )}
        <RiteGuide />
      </div>
    </DockWindow>
  );
}

function RiteEntry({
  rite,
  selected,
  choose,
}: {
  rite: SavedRite;
  selected: boolean;
  choose: () => void;
}) {
  const parsed = useMemo(() => parseRite(rite.text), [rite.text]);
  const problems = parsed.errors.length;
  const spell = firstSpell(parsed.lines);
  const locked = useConfigSelector((c) => c.assignmentsLocked);
  return (
    <li>
      <button
        type="button"
        className="rites-entry kit-button kit-choice"
        aria-pressed={selected}
        title="Choose to edit; drag onto an action slot to put it there"
        data-spell-draggable={!locked && !!spell}
        onPointerDown={(event) => {
          if (!locked && spell) beginSpellPress(event, { ability: spell }, rite.id);
        }}
        aria-label={`${rite.name || "Unnamed rite"}${problems > 0 ? ` (${problems} ${problems === 1 ? "problem" : "problems"})` : ""}`}
        onClick={choose}
      >
        <RiteIcon spell={spell} />
        <span className="rites-entry-name">{rite.name || "Unnamed rite"}</span>
        {problems > 0 && (
          <span className="rite-warning" aria-hidden="true">
            !
          </span>
        )}
      </button>
    </li>
  );
}

/** What the rite's next press would do, from the runtime's reading of it. */
function nextPress(rite: SavedRite, state: Snapshot | null, errors: number) {
  if (errors > 0) return "Fix the problems above before it can cast.";
  const display = riteDisplay(rite.id, state);
  if (!display.spell) return "It casts nothing now: no line applies.";
  const name = SPELLS[display.spell]?.name ?? display.spell;
  return `The next press casts ${name}.`;
}

function RiteEditor({
  rite,
  confirming,
  setConfirming,
  notice,
  setNotice,
  removed,
}: {
  rite: SavedRite;
  confirming: boolean;
  setConfirming: (value: boolean) => void;
  notice: string;
  setNotice: (value: string) => void;
  removed: () => void;
}) {
  const state = useStore(engine, (s) => s);
  // The name as typed: the saved one is trimmed ("Rite" when empty), which
  // would eat a space typed between two words.
  const [name, setName] = useState(rite.name);
  const parsed = useMemo(() => parseRite(rite.text), [rite.text]);
  const errors = parsed.errors;
  const nameId = `rite-name-${rite.id}`;
  const textId = `rite-text-${rite.id}`;
  const problemsId = `rite-problems-${rite.id}`;

  function putOnBar() {
    if (config().assignmentsLocked) {
      setNotice("Assignments are locked. Unlock in Settings → Action bars.");
      return;
    }
    const slot = config()
      .bars.flatMap((bar) => bar.slots)
      .find(slotEmpty);
    if (!slot) {
      setNotice("No empty action slot. Empty one, then try again.");
      return;
    }
    placeRite(slot.id, rite.id);
    setNotice("Placed on the action bars.");
  }

  return (
    <section className="rite-editor" aria-label="Edit rite">
      <label className="rite-field" htmlFor={nameId}>
        <span>Name</span>
        <input
          id={nameId}
          type="text"
          value={name}
          maxLength={MAX_RITE_NAME}
          spellCheck={false}
          onChange={(event) => {
            setName(event.target.value);
            updateRite(rite.id, { name: event.target.value });
          }}
          onBlur={() => setName(rite.name)}
        />
      </label>
      <label className="rite-field" htmlFor={textId}>
        <span>Orders</span>
        <textarea
          id={textId}
          className="rite-text"
          value={rite.text}
          maxLength={MAX_RITE_TEXT}
          rows={8}
          spellCheck={false}
          autoCapitalize="off"
          autoCorrect="off"
          aria-invalid={errors.length > 0 || undefined}
          aria-describedby={problemsId}
          onChange={(event) => updateRite(rite.id, { text: event.target.value })}
        />
      </label>
      <div id={problemsId}>
        {errors.length > 0 ? (
          <ul className="rite-problems" aria-label="Problems">
            {errors.map((error) => (
              <li key={`${error.line}:${error.message}`}>
                Line {error.line}: {error.message}
              </li>
            ))}
          </ul>
        ) : null}
        <p className="rite-summary">{nextPress(rite, state, errors.length)}</p>
      </div>
      <div className="rite-actions">
        <Button variant="surface" size="1" className="action-button" onClick={putOnBar}>
          Put on bar
        </Button>
        {confirming ? (
          <span className="rite-confirm" role="group" aria-label="Confirm delete">
            <span>Delete {rite.name || "this rite"}?</span>
            <Button
              variant="surface"
              size="1"
              color="red"
              className="action-button"
              onClick={() => {
                deleteRite(rite.id);
                removed();
              }}
            >
              Delete
            </Button>
            <Button
              variant="soft"
              size="1"
              className="action-button"
              onClick={() => setConfirming(false)}
            >
              Keep
            </Button>
          </span>
        ) : (
          <Button
            variant="surface"
            size="1"
            className="action-button"
            onClick={() => setConfirming(true)}
          >
            Delete
          </Button>
        )}
      </div>
      {notice && (
        <p className="rite-notice" role="status">
          {notice}
        </p>
      )}
    </section>
  );
}

type GuideBlock = { kind: "heading" | "text" | "code"; lines: string[] };

/** The guide's text as blocks: a line in capitals is a heading, indented
 * lines are code (a blank line between two of them stays in the block),
 * other lines a paragraph each. */
export function guideBlocks(text: string): GuideBlock[] {
  const blocks: GuideBlock[] = [];
  let blank = false;
  for (const line of text.split("\n")) {
    const trimmed = line.trim();
    if (!trimmed) {
      blank = true;
      continue;
    }
    const last = blocks[blocks.length - 1];
    if (/^(\s{2,}|\t)/.test(line)) {
      const code = line.replace(/^(\s{2,}|\t)/, "");
      if (last?.kind === "code") last.lines.push(...(blank ? ["", code] : [code]));
      else blocks.push({ kind: "code", lines: [code] });
    } else if (/^[A-Z][A-Z ]+$/.test(trimmed)) {
      blocks.push({ kind: "heading", lines: [trimmed] });
    } else {
      blocks.push({ kind: "text", lines: [trimmed] });
    }
    blank = false;
  }
  return blocks;
}

/** A line of the guide with what it quotes ("reset after 5 seconds", or
 * in backticks) in monospace, as the words to type. */
function Inline({ text }: { text: string }) {
  const parts = text.split(/(`[^`]+`|"[^"]+")/);
  return (
    <>
      {parts.map((part, i) =>
        /^(`[^`]+`|"[^"]+")$/.test(part) ? <code key={i}>{part.slice(1, -1)}</code> : part,
      )}
    </>
  );
}

function RiteGuide() {
  const blocks = useMemo(() => guideBlocks(RITE_GUIDE), []);
  return (
    <details className="rite-guide">
      <summary>How rites work</summary>
      <div className="rite-guide-body">
        {blocks.map((block, i) =>
          block.kind === "code" ? (
            <pre key={i} className="rite-code kit-well">
              <code>{block.lines.join("\n")}</code>
            </pre>
          ) : block.kind === "heading" ? (
            <h3 key={i} className="rite-guide-heading">
              {block.lines[0].charAt(0) + block.lines[0].slice(1).toLowerCase()}
            </h3>
          ) : (
            <p key={i}>
              <Inline text={block.lines.join(" ")} />
            </p>
          ),
        )}
      </div>
    </details>
  );
}
