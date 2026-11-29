import { label } from "../../domain/bindings/model";
import { useConfigSelector } from "../../state/config";
import { setNameplates } from "../../runtime/nameplate-feedback";
import { Check, Group } from "./controls";

export function NameplateSettings() {
  const preferences = useConfigSelector((c) => c.nameplates);
  const keys = useConfigSelector((c) => c.bindings);
  const toggle = (action: string) => {
    const key = keys[action]?.find(Boolean);
    return key
      ? `Toggle in game with ${label(key)}.`
      : "No key toggles it (set one in Keybindings).";
  };
  return (
    <div className="settings-stack">
      <Group
        title="Show"
        description="Your own character never has a nameplate. Saved with this interface profile."
      >
        <Check
          label="Enemy nameplates"
          hint={toggle("toggleEnemyNameplates")}
          checked={preferences.enemy}
          onChange={(checked) => setNameplates("enemy", checked)}
        />
        <Check
          label="Friendly nameplates"
          hint={toggle("toggleFriendlyNameplates")}
          checked={preferences.friendly}
          onChange={(checked) => setNameplates("friendly", checked)}
        />
      </Group>
      <p className="setting-hint">
        Left-click a nameplate to target its unit. Right-click an enemy's to focus it, or a friend's
        for more options.
      </p>
    </div>
  );
}
