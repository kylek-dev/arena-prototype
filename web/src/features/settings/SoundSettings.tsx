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
  const volume = (
    field: "master" | "effects" | "ambience" | "interface",
    name: string,
    hint: string,
  ) => (
    <Row label={name} hint={hint} value={`${preferences[field]}%`}>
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
      {missing && (
        <p role="status">
          This copy of the game has no sounds in it, or they could not be loaded, so it plays
          silently.
        </p>
      )}
      <Group title="Volume" description="Applies immediately. Saved on this device.">
        {volume("master", "Master volume", "Everything the game plays.")}
        {volume("effects", "Effects volume", "Spells and their impacts.")}
        {volume("ambience", "Ambience volume", "Wind, water, fires and footsteps in the hub.")}
        {volume("interface", "Interface volume", "Windows, buttons and alerts.")}
        <Check
          label="Interface sounds"
          checked={preferences.interfaceSounds}
          onChange={(interfaceSounds) => updateAudio({ interfaceSounds })}
        />
      </Group>
      <Group title="Mute">
        <Check
          label="Mute"
          hint={
            key
              ? `Toggle in game with ${label(key)}.`
              : "No key toggles it (set one in Keybindings)."
          }
          checked={preferences.muted}
          onChange={(muted) => updateAudio({ muted })}
        />
        <Check
          label="Mute while the tab is in the background"
          hint="A match found still sounds."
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
