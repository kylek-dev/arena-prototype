// The launcher's painted icons: one square image per button,
// `assets/ui/menu/<id>.webp` (128 × 128 px, drawn at 36 px times the
// interface scale). A button without its file shows its letter instead.

/** The launcher's buttons, in their order along the row. */
export const MENU_IDS = [
  "play",
  "friends",
  "hub",
  "character",
  "inventory",
  "spells",
  "rites",
  "customize",
  "menu",
] as const;
export type MenuId = (typeof MENU_IDS)[number];

/** The prepared files, by path; Vite fingerprints the URLs. */
const FILES = import.meta.glob("../../../../assets/ui/menu/*.webp", {
  eager: true,
  query: "?url",
  import: "default",
}) as Record<string, string>;

/** Each button's icon URL, for the files that exist. */
export const MENU_ICONS: Partial<Record<MenuId, string>> = menuIcons(FILES);

export function menuIcons(files: Record<string, string>): Partial<Record<MenuId, string>> {
  const icons: Partial<Record<MenuId, string>> = {};
  for (const [path, url] of Object.entries(files)) {
    const id = path.match(/([^/]+)\.webp$/)?.[1];
    if (id && (MENU_IDS as readonly string[]).includes(id)) icons[id as MenuId] = url;
  }
  return icons;
}
