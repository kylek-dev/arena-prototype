import { VOLUME, defaultAudio } from "../../domain/audio";
import { label } from "../../domain/bindings/model";
import { audio, audioSaveError, soundStatus, updateAudio } from "../../state/audio";
import { useConfigSelector } from "../../state/config";
import { useStore } from "../../state/store";
import { Check, Group, Row } from "./controls";

export function SoundSettings() {
  const preferences = useStore(audio, (v) => v);
  const error = useStore(audioSaveError, (v) => v);
  const missing = useStore(soundStatus, (s) => s === "missing");
  const key = useConfigSelector((c) => c.bindings.toggleMute)?.find(Boolean);
  const volume = (field: "master" | "effects" | "ambience" | "interface", name: string) => (
    <Row label={name} value={`${preferences[field]}%`}>
      <input
        type="range"
        min={VOLUME.min}
        max={VOLUME.max}
        step={VOLUME.step}
        value={preferences[field]}
        // Heard at the level just set.
        data-ui-sound={field === "effects" || field === "ambience" ? undefined : "press"}
        aria-valuetext={`${preferences[field]} percent`}
        onChange={(e) => updateAudio({ [field]: Number(e.target.value) })}
      />
    </Row>
  );
  return (
    <div className="settings-stack">
      {missing && <p role="status">Sounds could not be loaded.</p>}
      <Group title="Volume">
        {volume("master", "Master")}
        {volume("effects", "Effects")}
        {volume("ambience", "Ambience")}
        {volume("interface", "Interface")}
      </Group>
      <Group title="Mute">
        <Check
          label="Mute"
          hint={key ? `Key: ${label(key)}` : "No key set"}
          checked={preferences.muted}
          onChange={(muted) => updateAudio({ muted })}
        />
        <Check
          label="Mute while the tab is in the background"
          hint="Match found still plays."
          checked={preferences.muteInBackground}
          onChange={(muteInBackground) => updateAudio({ muteInBackground })}
        />
      </Group>
      <div className="settings-actions">
        <button className="kit-button" type="button" onClick={() => updateAudio(defaultAudio)}>
          Reset sound
        </button>
      </div>
      {error && <p role="status">{error}</p>}
    </div>
  );
}
