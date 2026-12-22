import { weaponColors, type WeaponPreferences } from "../../domain/weapons";
import { weapons, weaponsSaveError, updateWeapons } from "../../state/weapons";
import { useStore } from "../../state/store";
import { Group, Row } from "./controls";

export function WeaponSettings() {
  const preferences = useStore(weapons, (v) => v);
  const error = useStore(weaponsSaveError, (v) => v);
  return (
    <div className="settings-stack">
      <Group
        title="Back weapon"
        description="Cosmetic only. Combat stats and abilities stay unchanged. Applies immediately."
      >
        <Row label="Weapon">
          <select
            value={preferences.weapon}
            onChange={(e) =>
              updateWeapons({ weapon: e.target.value as WeaponPreferences["weapon"] })
            }
          >
            <option value="glaives">Verdant Eclipse · paired glaives</option>
            <option value="staff">Aetherthorn · crystal staff</option>
          </select>
        </Row>
        <Row
          label="Energy color"
          hint="Metal and grip finishes are kept. A procedural weapon shows while the model loads."
        >
          <select
            value={preferences.color}
            onChange={(e) => updateWeapons({ color: e.target.value as WeaponPreferences["color"] })}
          >
            {weaponColors.map((color) => (
              <option key={color} value={color}>
                {color[0].toUpperCase() + color.slice(1)}
              </option>
            ))}
          </select>
        </Row>
      </Group>
      {error && <p role="status">{error}</p>}
    </div>
  );
}
