import { isStealthed } from "../../domain/units/auras";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import "./stealth.css";

/**
 * The stealthed self state (ADR 0112): while the player is in stealth, the
 * whole screen takes a faint night tint, deepest at every edge alike (no
 * one-edge stripe), so it reads at a glance that enemies beyond its
 * detection radius cannot see it. Palette colours only; it never takes a
 * click. A placeholder pending human review (docs/UI-REVIEW.md).
 */
export function StealthTint() {
  const stealthed = useStore(
    engine,
    (s) => !!s && !s.spectating && s.player.health > 0 && isStealthed(s.player.auras),
  );
  if (!stealthed) return null;
  return <div className="stealth-tint" aria-hidden="true" data-testid="stealth-tint" />;
}
