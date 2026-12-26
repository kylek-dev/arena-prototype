import { useEffect, useState } from "react";
import { fpsGrade, framesPerSecond, type Grade, latencyGrade } from "../../domain/performance";
import { networkLink } from "../../state/network";
import { engine, interaction } from "../../state/session";
import { createStore, useStore } from "../../state/store";
import { updateConfig, useConfigSelector } from "../../state/config";
import type { LinkState } from "../../domain/network";
import { Placed } from "../../ui/Placed";
import { openUnitMenu } from "../../state/unit-menu";
import "./performance.css";

const NO_LINK = createStore<LinkState>({ phase: "idle", attempt: 0, ended: null, status: null });
/** How often the readings update. */
const SAMPLE_MS = 500;

type Readings = { fps: number | null; ping: number | null };

/** Two readings a second of the engine's frame rate and the server's round
 * trip; only while the display is shown. */
function useReadings(): Readings {
  const [readings, setReadings] = useState<Readings>({ fps: null, ping: null });
  useEffect(() => {
    let before: { frames: number; at: number } | null = null;
    const timer = setInterval(() => {
      const frames = engine.get()?.frames;
      const now = frames === undefined ? null : { frames, at: performance.now() };
      const fps = now && !document.hidden ? framesPerSecond(before, now) : null;
      before = now;
      const link = networkLink.get()?.state.get();
      const open = link?.phase === "open";
      const rtt = open ? (link?.status?.rttMs ?? null) : null;
      setReadings({ fps, ping: rtt });
    }, SAMPLE_MS);
    return () => clearInterval(timer);
  }, []);
  return readings;
}

function Reading({
  label,
  value,
  unit,
  detail,
  grade,
}: {
  label: string;
  value: string;
  unit: string;
  detail: string;
  grade: Grade;
}) {
  return (
    <div className="perf-reading" data-grade={grade}>
      <span className="perf-label">{label}</span>
      <span className="perf-value">
        {value}
        <span className="perf-unit">{unit}</span>
      </span>
      <span className="perf-detail">{detail}</span>
    </div>
  );
}

function Readout() {
  const { fps: lastFps, ping: lastPing } = useReadings();
  const link = useStore(networkLink, (l) => l);
  const linked = useStore(link?.state ?? NO_LINK, (s) => s.phase === "open");
  const fpsShown = lastFps === null ? "—" : String(Math.round(lastFps));
  const pingShown = !linked ? "—" : lastPing === null ? "…" : String(Math.round(lastPing));
  return (
    <div
      className="perf kit-plate"
      role="status"
      // The game's own menu, not the browser's: edit its place, or hide it.
      onContextMenu={(e) => {
        e.preventDefault();
        openUnitMenu({
          kind: "frame",
          title: "FPS and latency",
          frame: "performance",
          x: e.clientX,
          y: e.clientY,
          hide: () => togglePerformanceDisplay(false),
        });
      }}
      aria-label={`${fpsShown} frames a second, ${linked ? `${pingShown} milliseconds latency` : "offline"}`}
    >
      <Reading
        label="FPS"
        value={fpsShown}
        unit=""
        detail={lastFps ? `${(1000 / lastFps).toFixed(1)} ms` : "—"}
        grade={fpsGrade(lastFps)}
      />
      <Reading
        label="Latency"
        value={pingShown}
        unit={linked ? "ms" : ""}
        detail={linked ? "to the server" : "offline"}
        grade={linked ? latencyGrade(lastPing) : "none"}
      />
    </div>
  );
}

/** The FPS and latency display: a small movable HUD frame the player turns
 * on in Settings → Interface or with `/fps` (off by default). */
export function PerformanceDisplay() {
  const value = useConfigSelector((c) => c.frames.performance);
  const editing = useStore(interaction, (s) => s.layout);
  if (!value.visible && !editing) return null;
  return (
    <Placed
      id="performance"
      value={value}
      onChange={(next) =>
        updateConfig((c) => ({ ...c, frames: { ...c.frames, performance: next } }))
      }
    >
      <Readout />
    </Placed>
  );
}

/** Shows or hides the display, as Settings and `/fps` do. */
export function togglePerformanceDisplay(show?: boolean) {
  updateConfig((c) => ({
    ...c,
    frames: {
      ...c.frames,
      performance: { ...c.frames.performance, visible: show ?? !c.frames.performance.visible },
    },
  }));
}
