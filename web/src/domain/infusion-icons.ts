import { iconImage, type SpellIconImage } from "./abilities/catalog";

/** The prepared infusion icons (weapon glows, ADR 0150;
 * `scripts/prepare_infusion_icons.py`), by path; Vite fingerprints the URLs.
 * Bundled by whichever screen imports this module. */
const INFUSION_FILES = import.meta.glob("../../../assets/icons/infusions/*.webp", {
  eager: true,
  query: "?url",
  import: "default",
}) as Record<string, string>;

/** An infusion's icon at 1x and 2x, from its item id (`glow-…`, the
 * catalogue's `icon` is `infusions/<id>`), when both sizes are prepared. */
export function infusionIcon(
  id: string,
  files: Record<string, string> = INFUSION_FILES,
): SpellIconImage | undefined {
  return /^glow-[a-z0-9-]+$/.test(id) ? iconImage(id, files) : undefined;
}
