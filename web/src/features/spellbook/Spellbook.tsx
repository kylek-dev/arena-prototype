import {
  type CSSProperties,
  type KeyboardEvent,
  type WheelEvent,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useConfigSelector, updateConfig } from "../../state/config";
import { draggingSpell, engine, pressingSpell, spellInBook } from "../../state/session";
import { useStore } from "../../state/store";
import { beginSpellPress } from "../../runtime/spell-drag";
import { playUi } from "../../runtime/ui-sounds";
import { ABILITY_IDS } from "../../domain/action-bars/model";
import { unplacedSpells } from "../../domain/action-bars/unplaced";
import { spellRow } from "../../domain/casting";
import { hasGuide, ownKit } from "../../domain/classes";
import { bookLayout, bookPage, spellKeys, turnPage } from "../../domain/spellbook";
import { DEFAULT_CLASS } from "../../generated/spells.js";
import { openClassGuide } from "../../state/windows";
import { SPELLS, spellSchool } from "../../domain/abilities/catalog";
import { matches } from "../../domain/search";
import { isTextEntry } from "../../runtime/focus";
import { SearchField } from "../../ui/SearchField";
import { Hint } from "../../ui/Tooltip";
import { SpellDetails } from "../abilities/SpellDetails";
import { SpellIcon } from "../abilities/SpellIcon";
import { Button } from "@radix-ui/themes";
import "./spellbook.css";

/** The hint on a spell that no action bar slot holds, directly or in a rite. */
export const UNPLACED_HINT = "Not on your action bars.";

/** The wheel turns at most one page in this time: a touchpad's one swipe
 * is many small turns. */
const WHEEL_TURN_MS = 250;

/** Which way each key turns the page while the book has focus. */
const TURNS: Record<string, number> = { ArrowLeft: -1, PageUp: -1, ArrowRight: 1, PageDown: 1 };

/** P: the spells of the player's class as an open book (ADR 0185), two
 * columns read down the left and then the right, in pages that fit the
 * window, never a scrollbar. A spell is dragged from here onto the bars. */
export function Spellbook() {
  const state = useStore(engine, (s) => s);
  const locked = useConfigSelector((c) => c.assignmentsLocked);
  // The player's own kit (ADR 0097): another class's spells are not listed.
  const kit = ownKit(state);
  const playing = state?.playerClass ?? DEFAULT_CLASS;
  const bars = useConfigSelector((c) => c.bars);
  const rites = useConfigSelector((c) => c.rites);
  const bindings = useConfigSelector((c) => c.bindings);
  // The castable spells no slot of the bars in play holds, highlighted so
  // the player sees what is left to place.
  const unplaced = useMemo(() => unplacedSpells(bars, rites, kit), [bars, rites, kit]);
  const keys = useMemo(() => spellKeys(bars, bindings), [bars, bindings]);
  const [search, setSearch] = useState("");
  const known = useMemo(
    () =>
      ABILITY_IDS.filter((ability) => {
        if (!kit.has(ability)) return false;
        const { name, description } = SPELLS[ability];
        const passive = spellRow(ability).passive && "Passive";
        return matches(search, name, description, spellSchool(ability), passive || null);
      }),
    [kit, search],
  );

  const book = useRef<HTMLDivElement>(null);
  const spread = useRef<HTMLDivElement>(null);
  const lastWheel = useRef(Number.NEGATIVE_INFINITY);
  const [space, setSpace] = useState({ width: 0, height: 0 });
  useLayoutEffect(() => {
    const element = spread.current;
    if (!element) return;
    const measure = () => {
      const { clientWidth: width, clientHeight: height } = element;
      setSpace((s) => (s.width === width && s.height === height ? s : { width, height }));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const layout = bookLayout(space.width, space.height);

  // A closed book, or one whose page turned under the pointer, points at none.
  useEffect(() => () => spellInBook.set(null), []);

  // The first spell of the page it is open at; another class's book opens
  // at its first page.
  const [opened, setOpened] = useState({ kit, at: 0 });
  const at = opened.kit === kit ? opened.at : 0;
  const { page, pages, entries } = bookPage(known, at, layout.perPage);
  const turn = (by: number, held = false) => {
    // A spell held by the pointer stays on its page.
    if (pressingSpell.get() || draggingSpell.get()) return;
    const next = turnPage(known.length, at, layout.perPage, by);
    if (next === page * layout.perPage) return;
    // The focused spell goes with its page, and a button is disabled at the
    // end: the book keeps the focus, and the keys that turn it.
    if (book.current?.contains(document.activeElement)) book.current.focus();
    spellInBook.set(null);
    if (!held) playUi("page");
    setOpened({ kit, at: next });
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (isTextEntry(event.target as Element)) return;
    const by = TURNS[event.key];
    if (!by || event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    event.stopPropagation();
    turn(by, event.repeat);
  };
  const onWheel = (event: WheelEvent) => {
    const by = Math.sign(event.deltaY || event.deltaX);
    if (!by || event.ctrlKey || event.timeStamp - lastWheel.current < WHEEL_TURN_MS) return;
    lastWheel.current = event.timeStamp;
    turn(by);
  };

  return (
    <div className="spellbook" ref={book} tabIndex={-1} onKeyDown={onKeyDown} onWheel={onWheel}>
      {locked && (
        <Button
          variant="soft"
          className="kit-button spellbook-unlock"
          onClick={() => updateConfig((c) => ({ ...c, assignmentsLocked: false }))}
        >
          Unlock spell dragging
        </Button>
      )}
      <SearchField
        className="spellbook-search"
        label="Search spells"
        value={search}
        onChange={(value) => {
          setSearch(value);
          setOpened({ kit, at: 0 });
        }}
      />
      {known.length === 0 && (
        <p className="search-nothing spellbook-search" role="status">
          No spell matches “{search.trim()}”.
        </p>
      )}
      <div
        className="spellbook-spread"
        role="group"
        aria-label="Known spells"
        ref={spread}
        style={
          {
            "--book-rows": layout.rows,
            "--book-icon": `${layout.icon}px`,
            "--book-text": `${layout.text}px`,
          } as CSSProperties
        }
      >
        {entries.map((ability) => {
          const spell = SPELLS[ability];
          const missing = unplaced.has(ability);
          const key = keys.get(ability);
          const show = () => spellInBook.set(ability);
          const hide = () => spellInBook.get() === ability && spellInBook.set(null);
          const how = locked
            ? "Assignments are locked. Unlock in Settings → Action bars."
            : `Drag onto an action slot. This copies ${spell.name} and never casts it.`;
          return (
            <Hint
              key={ability}
              className="kit-tooltip"
              side="right"
              text={
                <SpellDetails
                  ability={ability}
                  state={state}
                  shortcut={key?.full}
                  instruction={missing ? `${UNPLACED_HINT} ${how}` : how}
                />
              }
            >
              <button
                type="button"
                className="spellbook-entry"
                aria-label={`${spell.name} spell`}
                aria-description={missing ? UNPLACED_HINT : undefined}
                data-unplaced={missing || undefined}
                data-spell-draggable={!locked}
                draggable={false}
                onPointerDown={(event) => beginSpellPress(event, { ability })}
                onDragStart={(event) => event.preventDefault()}
                onPointerEnter={show}
                onPointerLeave={hide}
                onFocus={show}
                onBlur={hide}
              >
                <span className="spellbook-icon kit-slot">
                  <SpellIcon spell={spell} />
                  {key && <kbd>{key.short}</kbd>}
                </span>
                <span className="spellbook-words">
                  <span className="spellbook-name">{spell.name}</span>
                  {spellRow(ability).passive && <span className="spellbook-note">Passive</span>}
                </span>
              </button>
            </Hint>
          );
        })}
      </div>
      <div className="spellbook-foot kit-divided">
        <div className="spellbook-pages">
          <button
            type="button"
            className="kit-button spellbook-turn"
            aria-label="Previous page"
            disabled={page === 0}
            onClick={() => turn(-1)}
          >
            ‹
          </button>
          <span role="status">
            Page {page + 1} of {pages}
          </span>
          <button
            type="button"
            className="kit-button spellbook-turn"
            aria-label="Next page"
            disabled={page === pages - 1}
            onClick={() => turn(1)}
          >
            ›
          </button>
        </div>
        {/* The player's own class guide (ADR 0124). */}
        {hasGuide(playing) && (
          <Button
            size="1"
            variant="soft"
            color="gray"
            className="kit-button"
            onClick={() => openClassGuide(playing)}
          >
            Class guide
          </Button>
        )}
      </div>
    </div>
  );
}
