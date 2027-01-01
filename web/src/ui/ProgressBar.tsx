import { useRef } from "react";
import { percent, type Progress } from "../domain/loading";
import frame900 from "../../../assets/ui/loading-bar-900.webp?url";
import frame1800 from "../../../assets/ui/loading-bar-1800.webp?url";
import "./loading-bar-art.css";
import "./progress-bar.css";

/**
 * A loading bar in its painted frame (the user's art of 2027-01-01), with
 * what is happening and how far it has got. It never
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
        <div className="progress-trough">
          <div className="progress-fill" style={{ transform: `scaleX(${shown / 100})` }} />
        </div>
        <img
          className="progress-frame"
          src={frame900}
          srcSet={`${frame900} 900w, ${frame1800} 1800w`}
          sizes="min(900px, 90vw)"
          alt=""
          draggable={false}
        />
      </div>
      <p className="progress-text">
        <span>{progress.label}…</span>
        <span className="progress-percent">{shown}%</span>
      </p>
    </div>
  );
}
