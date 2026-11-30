import { useLayoutEffect, useRef } from "react";
import { cooldownNumber } from "../../domain/abilities/cooldown-presentation";
import { useConfigSelector } from "../../state/config";
import type { AbilityId } from "../../domain/action-bars/model";
import { cooldownAnimator } from "../../runtime/cooldown-animation";

export function Cooldown({ ability = "pulse" }: { ability?: AbilityId }) {
  const element = useRef<HTMLSpanElement>(null);
  // Read by the per-frame callback without resubscribing it.
  const preferences = useConfigSelector((c) => c.cooldownNumbers);
  const numbers = useRef(preferences);
  numbers.current = preferences;

  useLayoutEffect(
    () =>
      cooldownAnimator.subscribe((visual) => {
        const node = element.current;
        if (!node) return;
        node.hidden = !visual.active;
        node.style.setProperty("--cooldown-sweep", `${visual.sweep}deg`);
        // Avoid replacing text every frame when the tenth-second label is unchanged.
        const label = cooldownNumber(visual, numbers.current);
        if (node.textContent !== label) node.textContent = label;
      }, ability),
    [ability],
  );

  // Availability/tooltips expose authoritative text. Per-frame decorative
  // updates must not flood assistive technology or reconcile the entire bar.
  return <span ref={element} className="cooldown" aria-hidden="true" />;
}
