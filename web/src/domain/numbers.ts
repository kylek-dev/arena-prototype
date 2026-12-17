// Health, damage, healing and resource amounts as text (ADR 0094: health in
// the tens of thousands). One style everywhere: exact amounts with a comma
// between groups of three digits (`30,000`) wherever there is room (unit
// frames, tooltips, screen reader text), and the short form (`12.5k`) only
// where space is tight (floating combat text). Pure; fixed separators, so the
// text does not change with the browser's locale.

/** `value` (an integer; fractions are dropped) with commas between groups of
 * three digits: `7500` → `7,500`, `30000` → `30,000`, `-1234` → `-1,234`. */
export function formatAmount(value: number): string {
  if (!Number.isFinite(value)) return "—";
  const whole = Math.trunc(value);
  const digits = String(Math.abs(whole));
  const grouped = digits.replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return whole < 0 ? `-${grouped}` : grouped;
}

/** Up to one decimal, never rounded up, without a trailing `.0`. */
function tenths(value: number, unit: number): string {
  const scaled = Math.floor((value * 10) / unit) / 10;
  return scaled % 1 === 0 ? String(scaled) : scaled.toFixed(1);
}

/** `value` short, for tight spaces: exact (with commas) below 10,000, then
 * thousands (`12.5k`, `30k`), millions (`1.2M`) and billions (`4.2B`) with at
 * most one decimal. Rounds towards zero, so it never shows more than happened
 * (`29,999` is `29.9k`, not `30k`). */
export function formatShort(value: number): string {
  if (!Number.isFinite(value)) return "—";
  const whole = Math.trunc(Math.abs(value));
  const sign = value < 0 && whole > 0 ? "-" : "";
  if (whole < 10_000) return sign + formatAmount(whole);
  if (whole < 1_000_000) return `${sign}${tenths(whole, 1_000)}k`;
  if (whole < 1_000_000_000) return `${sign}${tenths(whole, 1_000_000)}M`;
  return `${sign}${tenths(whole, 1_000_000_000)}B`;
}
