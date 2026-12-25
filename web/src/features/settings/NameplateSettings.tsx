import { label } from "../../domain/bindings/model";
import { setNameplates } from "../../runtime/nameplate-feedback";
import {
  NAMEPLATE_SCALE,
  type EnemyPlateColor,
  type FriendlyPlateColor,
  type NameplateStacking,
  type NameplateStyle,
  type TargetHighlight,
} from "../../domain/units/nameplate-style";
import { NAME_SIZE } from "../../domain/preferences/schema";
import { updateConfig, useConfigSelector } from "../../state/config";
import { Check, Group, Row } from "./controls";

export function NameplateSettings() {
  const preferences = useConfigSelector((c) => c.nameplates);
  const keys = useConfigSelector((c) => c.bindings);
  const style = useConfigSelector((c) => c.nameplateStyle);
  const names = useConfigSelector((c) => c.unitNames);
  const setNames = (next: Partial<typeof names>) =>
    updateConfig((c) => ({ ...c, unitNames: { ...c.unitNames, ...next } }));
  const set = (next: Partial<NameplateStyle>) =>
    updateConfig((c) => ({ ...c, nameplateStyle: { ...c.nameplateStyle, ...next } }));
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
      <Group
        title="Names"
        description="Names and titles over characters' heads, in their side's colour. Saved with this interface profile."
      >
        <Check label="Show my own name" checked={names.own} onChange={(own) => setNames({ own })} />
        <Check
          label="Show other characters' names"
          checked={names.others}
          onChange={(others) => setNames({ others })}
        />
        <Row
          label="Name size"
          hint="How large names are. A name on a nameplate stays this size at any zoom; one standing alone keeps its size beside the body."
          value={`${Math.round(names.size * 100)}%`}
        >
          <input
            type="range"
            min={NAME_SIZE.min}
            max={NAME_SIZE.max}
            step={NAME_SIZE.step}
            value={names.size}
            aria-valuetext={`${Math.round(names.size * 100)} percent`}
            onChange={(e) => setNames({ size: Number(e.target.value) })}
          />
        </Row>
      </Group>
      <Group title="Size and overlap">
        <Row
          label="Nameplate scale"
          hint="How large nameplates are. They stay this size at any zoom."
          value={`${Math.round(style.scale * 100)}%`}
        >
          <input
            type="range"
            min={NAMEPLATE_SCALE.min}
            max={NAMEPLATE_SCALE.max}
            step={NAMEPLATE_SCALE.step}
            value={style.scale}
            aria-valuetext={`${Math.round(style.scale * 100)} percent`}
            onChange={(e) => set({ scale: Number(e.target.value) })}
          />
        </Row>
        <Row
          label="When nameplates overlap"
          hint="Stacked plates move up out of each other's way; the lowest on screen keeps its place."
        >
          <select
            value={style.stacking}
            onChange={(e) => set({ stacking: e.target.value as NameplateStacking })}
          >
            <option value="overlap">Overlap · each over its unit</option>
            <option value="stack">Stack · never overlap</option>
          </select>
        </Row>
      </Group>
      <Group title="Colours" description="Low health still turns any bar ember.">
        <Row label="Enemy bars">
          <select
            value={style.enemyColor}
            onChange={(e) => set({ enemyColor: e.target.value as EnemyPlateColor })}
          >
            <option value="red">Red</option>
            <option value="orange">Orange</option>
            <option value="purple">Purple</option>
          </select>
        </Row>
        <Row label="Friendly bars">
          <select
            value={style.friendlyColor}
            onChange={(e) => set({ friendlyColor: e.target.value as FriendlyPlateColor })}
          >
            <option value="green">Green</option>
            <option value="blue">Blue</option>
            <option value="teal">Teal</option>
          </select>
        </Row>
      </Group>
      <Group title="Target">
        <Row label="Target highlight">
          <select
            value={style.target}
            onChange={(e) => set({ target: e.target.value as TargetHighlight })}
          >
            <option value="orbit">Orbiting light</option>
            <option value="glow">Steady glow</option>
            <option value="none">None</option>
          </select>
        </Row>
        <Check
          label="Enlarge the target's nameplate"
          checked={style.enlargeTarget}
          onChange={(enlargeTarget) => set({ enlargeTarget })}
        />
        <Check
          label="Fade other nameplates while you have a target"
          checked={style.fadeOthers}
          onChange={(fadeOthers) => set({ fadeOthers })}
        />
      </Group>
      <p className="setting-hint">
        Left-click a nameplate to target its unit. Right-click an enemy's to focus it, or a friend's
        for more options.
      </p>
    </div>
  );
}
