import { interaction } from "../../state/session";
import { useConfigSelector } from "../../state/config";
import { useStore } from "../../state/store";
import { captureMessage, acceptBinding } from "../../state/binding-capture";
import { actionName } from "./BindingsEditor";

export function QuickBinding() {
  const mode = useStore(interaction, (s) => s),
    message = useStore(captureMessage, (s) => s),
    bars = useConfigSelector((c) => c.bars);
  if (!mode.quick) return null;
  return (
    <aside className="mode-toolbar kit-plate" aria-label="Quick binding">
      <strong>Quick binding</strong>
      <p>Point at a slot and press a key. Escape exits.</p>
      <p role="status">
        {message || (mode.hovered ? actionName(`slot:${mode.hovered}`, bars) : "No slot selected")}
      </p>
      <button
        className="kit-button"
        disabled={!mode.hovered}
        onClick={() => {
          if (mode.hovered) acceptBinding(`slot:${mode.hovered}`, 0, null);
        }}
      >
        Clear key
      </button>
      <button
        className="kit-button"
        onClick={() => interaction.set({ ...mode, quick: false, hovered: null })}
      >
        Done
      </button>
    </aside>
  );
}
