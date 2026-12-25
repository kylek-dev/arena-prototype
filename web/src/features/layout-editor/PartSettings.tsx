import { Button } from "../../ui/Button";
import {
  builtInGrow,
  type FramePart,
  growsIcons,
  PART_SCALE,
  type PartFrame,
  partOf,
  partsOf,
} from "../../domain/layout/frame-parts";
import { DR_ICON_SIZE } from "../../domain/preferences/schema";
import { updateConfig, useConfigSelector } from "../../state/config";
import { nudgePart, selectedPart, setPart } from "../../state/frame-parts";
import { useStore } from "../../state/store";
import { Check, Group, Row } from "../settings/controls";
import "./part-settings.css";

const NAMES: Record<FramePart, string> = {
  castBar: "Cast bar",
  buffs: "Buffs",
  debuffs: "Debuffs",
  dr: "Diminishing returns",
  combat: "Combat mark",
  pets: "Summons",
};

/** The layout editor's settings for what hangs on the selected unit frame
 * (ADR 0202): pick a part here or on the frame, then place and size it. */
export function PartSettings({ frame }: { frame: PartFrame }) {
  const layout = useConfigSelector((c) => c.frames[frame]);
  const attached = useConfigSelector((c) => c.castBarAttached);
  const drSize = useConfigSelector((c) => c.arenaDrSize);
  const castTarget = useConfigSelector((c) => c.arenaCastTarget);
  const parts = partsOf(frame, attached);
  const picked = useStore(selectedPart, (s) => (s?.frame === frame ? s.part : null));
  const part = picked && parts.includes(picked) ? picked : null;
  const place = part && partOf(layout.parts, frame, part);
  return (
    <Group title="Parts" description="Drag a part, or pick it and use the arrow keys.">
      <div className="part-picker" role="group" aria-label="Parts">
        {parts.map((id) => (
          <Button
            key={id}
            variant="soft"
            className={`kit-choice${id === "dr" ? " part-wide" : ""}`}
            aria-pressed={id === part}
            onClick={() => selectedPart.set(id === part ? null : { frame, part: id })}
            onKeyDown={(e) => {
              if (id === part) nudgePart(frame, e);
            }}
          >
            {NAMES[id]}
          </Button>
        ))}
      </div>
      {part && place && (
        <>
          <Check
            label={`Show ${NAMES[part].toLowerCase()}`}
            checked={place.visible}
            onChange={(visible) => setPart(frame, part, { ...place, visible })}
          />
          {part === "dr" ? (
            // One size for every frame's (Settings → Interface has it too).
            <Row label="Icon size, all frames" value={`${drSize} px`}>
              <input
                type="range"
                min={DR_ICON_SIZE.min}
                max={DR_ICON_SIZE.max}
                step={1}
                value={drSize}
                onChange={(e) => updateConfig((c) => ({ ...c, arenaDrSize: +e.target.value }))}
              />
            </Row>
          ) : (
            <Row label="Part size" value={`${Math.round(place.scale * 100)}%`}>
              <input
                type="range"
                min={PART_SCALE.min}
                max={PART_SCALE.max}
                step={PART_SCALE.step}
                value={place.scale}
                onChange={(e) => setPart(frame, part, { ...place, scale: +e.target.value })}
              />
            </Row>
          )}
          {growsIcons(part) && (
            <Check
              label="Icons grow to the left"
              checked={(place.grow ?? builtInGrow(frame, part)) === "left"}
              onChange={(left) => setPart(frame, part, { ...place, grow: left ? "left" : "right" })}
            />
          )}
          {frame === "opponents" && part === "castBar" && (
            <Check
              label="Show cast target"
              checked={castTarget}
              onChange={(on) => updateConfig((c) => ({ ...c, arenaCastTarget: on }))}
            />
          )}
          <div className="settings-actions">
            <Button variant="soft" onClick={() => setPart(frame, part, null)}>
              Reset part
            </Button>
          </div>
        </>
      )}
    </Group>
  );
}
