import type { AbilityId, Bar } from "./action-bars/model";
import { type Bindings, label, shortLabel } from "./bindings/model";

/** The Spellbook's two columns (ADR 0185). */
export const BOOK_COLUMNS = 2;

/** How the open book is laid out in the space it has: its rows, the spells
 * on a page, and the sizes of an icon and of the text, in CSS pixels. */
export type BookLayout = { rows: number; perPage: number; icon: number; text: number };

const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

/** The width of the book in a window at 100% interface scale. */
const FULL_WIDTH = 352;

/** The layout for `width` by `height` pixels. Icons and text follow the
 * width, which the interface scale sets and other open windows shrink; the
 * icons a little faster, so that a long word fits beside them. A row always
 * has room for three lines of text. Before the space is known (0) it is the
 * one at 100%. */
export function bookLayout(width: number, height: number): BookLayout {
  const scale = (width || FULL_WIDTH) / FULL_WIDTH;
  const icon = Math.round(clamp(46 + 52 * (scale - 1), 24, 64));
  const text = Math.round(clamp(13 * scale, 10, 19) * 2) / 2;
  const row = Math.max(icon + 14, Math.ceil(text * 1.2) * 3 + 4);
  const rows = Math.max(1, height ? Math.floor(height / row) : 8);
  return { rows, perPage: rows * BOOK_COLUMNS, icon, text };
}

/** The page that holds entry `at` of `count`, counted from 0, and how many
 * pages there are: at least one. */
function pageAt(count: number, at: number, perPage: number) {
  const pages = Math.max(1, Math.ceil(count / perPage));
  return { page: clamp(Math.floor(at / perPage), 0, pages - 1), pages };
}

/** The page of `entries` that holds the one at index `at`: a book opened at
 * a spell stays at it when the window, and so the page, changes size. */
export function bookPage<T>(entries: readonly T[], at: number, perPage: number) {
  const { page, pages } = pageAt(entries.length, at, perPage);
  return { page, pages, entries: entries.slice(page * perPage, (page + 1) * perPage) };
}

/** The index of the first entry after turning `by` pages from the one that
 * holds `at`, stopping at the first and the last page. */
export function turnPage(count: number, at: number, perPage: number, by: number): number {
  const { page, pages } = pageAt(count, at, perPage);
  return clamp(page + by, 0, pages - 1) * perPage;
}

/** A key in full ("Shift+2") and as an action slot shows it. */
export type SpellShortcut = { full: string; short: string };

/** The key each spell on the bars is cast with: that of the first slot that
 * holds it and has one. */
export function spellKeys(bars: readonly Bar[], bindings: Bindings): Map<AbilityId, SpellShortcut> {
  const keys = new Map<AbilityId, SpellShortcut>();
  for (const bar of bars)
    for (const slot of bar.slots) {
      if (!slot.ability || slot.rite || keys.has(slot.ability)) continue;
      const chord = bindings[`slot:${slot.id}`]?.find(Boolean);
      if (chord) keys.set(slot.ability, { full: label(chord), short: shortLabel(chord) });
    }
  return keys;
}
