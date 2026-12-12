import { useRef } from "react";
import { percent, type Progress } from "../domain/loading";
import "./progress-bar.css";

/**
 * A loading bar with what is happening and how far it has got. It never
 * moves back: a stage that restarts (the sweep after a new shader) holds
 * the bar where it was. A faint sheen keeps crossing the fill on the
 * compositor, so the bar looks alive even while the page's thread is busy.
 */
export function ProgressBar({ progress, label }: { progress: Progress; label: string }) {
  const furthest = useRef(0);
  furthest.current = Math.max(furthest.current, progress.value);
  const shown = percent(furthest.current);
  return (
    <div className="progress">
      <div
        className="progress-track"
        role="progressbar"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={shown}
        aria-valuetext={`${progress.label}, ${shown}%`}
      >
        <div className="progress-fill" style={{ transform: `scaleX(${shown / 100})` }} />
      </div>
      <p className="progress-text">
        <span>{progress.label}…</span>
        <span className="progress-percent">{shown}%</span>
      </p>
    </div>
  );
}
