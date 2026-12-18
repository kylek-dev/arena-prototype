import { audio, updateAudio } from "../state/audio";
import { nameplateNotice } from "./nameplate-feedback";

/** The mute key: the Sound section's own setting, and a short word on
 * screen where the nameplate keys say theirs. */
export function toggleMute() {
  const muted = !audio.get().muted;
  updateAudio({ muted });
  nameplateNotice.set({ message: muted ? "Sound muted" : "Sound on" });
}
