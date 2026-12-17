/** How health and resource bars write their value (Settings → Interface). */
export type BarTextStyle = "actual" | "percent";
/** Whether the value is always shown, or only while the pointer is over
 * (or the keyboard is on) the frame. */
export type BarTextShow = "always" | "hover";
export type BarTextPreferences = { style: BarTextStyle; show: BarTextShow };
export const DEFAULT_BAR_TEXT: BarTextPreferences = { style: "actual", show: "always" };

import { formatAmount } from "../numbers";

/**
 * A bar's value as text: `22,500/30,000` (exact, with thousands separators,
 * ADR 0094), or `75%`. A percentage never says
 * 0% for anything left nor 100% for anything missing, so a sliver of health
 * reads 1% and a scratch 99%.
 */
export function barText(value: number, max: number, style: BarTextStyle) {
  if (style === "actual") return `${formatAmount(value)}/${formatAmount(max)}`;
  if (!(max > 0)) return "0%";
  const exact = (value / max) * 100;
  const shown = value <= 0 ? 0 : value >= max ? 100 : Math.min(99, Math.max(1, Math.round(exact)));
  return `${shown}%`;
}
