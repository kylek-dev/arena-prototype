/**
 * Dev-only infusion lab (ADR 0206): `scripts/infusion-lab.sh`, then open
 * http://127.0.0.1:8020/dev/infusions.html. A weapon and its infusion alone,
 * close up, in the real engine; one view for each version compared, all on
 * one camera. What is chosen is kept in the address, so a view can be opened
 * again. Not part of the production build.
 */
import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import {
  type FromView,
  GAME_VIEW,
  type ToView,
  type Told,
  type Wish,
  fit,
  isLocal,
  lines,
  label,
  numbers,
  range,
  turned,
  withNumber,
} from "./infusion-looks";

interface Setup {
  name: string;
  versions: { name: string; url: string }[];
  weapons: string[];
  infusions: { id: string; name: string; rarity: string }[];
}
interface View {
  /** The infusions its file has. */
  file: string;
  /** Its text with the sliders' changes. */
  text: string;
  errors: Record<string, string[]>;
  state: string;
  standing?: Told["standing"];
  labels: NonNullable<Told["labels"]>;
}
type Choice = Omit<Wish, "view" | "swings" | "steps" | "restarts"> & {
  bloom: boolean;
  renderer: string;
  turning: boolean;
  shown: string[];
};

const EMPTY: View = { file: "", text: "", errors: {}, state: "Loading", labels: [] };
const BACKGROUNDS = [
  ["dark", "Dark"],
  ["grey", "Gray"],
  ["pale", "Pale stone"],
  ["stone", "Arena stone"],
  ["arena", "Arena sand"],
];
const MOTIONS = [
  ["still", "Still"],
  ["sway", "Sway"],
  ["run", "Run"],
  ["swing", "Swing, looped"],
];
const SPEEDS = [
  [1, "1"],
  [0.5, "1/2"],
  [0.25, "1/4"],
] as const;

/** The last word of a weapon's folder: "moonlit-voidblade" is its name. */
const title = (id: string) => id.replaceAll("-", " ").replace(/^./, (first) => first.toUpperCase());

function read(setup: Setup): { choice: Choice; view?: Wish["view"] } {
  const asked = new URLSearchParams(location.search);
  const flag = (name: string, usual: boolean) =>
    asked.has(name) ? asked.get(name) === "1" : usual;
  const names = [setup.name, ...setup.versions.map((each) => each.name)];
  const shown = (asked.get("versions")?.split(",") ?? names).filter((name) => names.includes(name));
  const view = asked.get("view")?.split(",").map(Number);
  return {
    choice: {
      glow: asked.has("glow") ? asked.get("glow") || null : "glow-crimson-oath",
      all: flag("all", false),
      weapon: asked.get("weapon") ?? `weapons/${setup.weapons.at(-1)}.glb`,
      background: asked.get("background") ?? "stone",
      shade: flag("shade", false),
      motion: asked.get("motion") ?? "still",
      speed: Number(asked.get("speed") ?? 1) || 1,
      paused: flag("paused", false),
      bloom: flag("bloom", true),
      renderer: asked.get("renderer") ?? "auto",
      turning: flag("turning", false),
      shown: shown.length ? shown : names.slice(0, 1),
    },
    view: view?.length === 3 && view.every(Number.isFinite) ? (view as Wish["view"]) : undefined,
  };
}

function Choose({ on, set, children }: { on: boolean; set: () => void; children: ReactNode }) {
  return (
    <button type="button" aria-pressed={on} onClick={set}>
      {children}
    </button>
  );
}

function Lab({ setup }: { setup: Setup }) {
  const first = useMemo(() => read(setup), [setup]);
  const [choice, setChoice] = useState(first.choice);
  const [views, setViews] = useState<Record<string, View>>({});
  const [tuned, setTuned] = useState(first.choice.shown.at(-1) ?? setup.name);
  const [copied, setCopied] = useState(false);
  const frames = useRef(new Map<string, HTMLIFrameElement>());
  const counts = useRef({ swings: 0, steps: 0, restarts: 0 });
  const camera = useRef<Wish["view"]>(first.view ?? [0.35, 0.25, 1]);
  // A view from the address stays until something else is chosen.
  const fitted = useRef(first.view ? "asked" : "");
  const latest = useRef(choice);
  latest.current = choice;
  const versions = useMemo(
    () => [{ name: setup.name, url: location.origin }, ...setup.versions],
    [setup],
  );
  const change = (what: Partial<Choice>) => setChoice((was) => ({ ...was, ...what }));
  const patch = useCallback(
    (name: string, what: (was: View) => Partial<View>) =>
      setViews((was) => {
        const view = was[name] ?? EMPTY;
        return { ...was, [name]: { ...view, ...what(view) } };
      }),
    [],
  );

  const post = useCallback(
    (name: string, message: ToView) => {
      const version = versions.find((each) => each.name === name);
      if (version) frames.current.get(name)?.contentWindow?.postMessage(message, version.url);
    },
    [versions],
  );
  const ask = useCallback(
    (only?: string) => {
      const { bloom, renderer, turning, shown, ...wish } = latest.current;
      const message: ToView = {
        lab: "set",
        wish: { ...wish, ...counts.current, view: camera.current },
        bloom,
      };
      for (const name of only ? [only] : shown) post(name, message);
    },
    [post],
  );

  // What is chosen, to every view and into the address.
  useEffect(() => {
    ask();
    const { turning: _, shown, ...kept } = choice;
    const address = new URLSearchParams();
    for (const [key, value] of Object.entries(kept))
      address.set(key, typeof value === "boolean" ? (value ? "1" : "0") : String(value ?? ""));
    address.set("versions", shown.join(","));
    history.replaceState(null, "", `?${address}`);
  }, [choice, ask]);

  // As close as fits the weapon, or all of them.
  const close = useCallback(
    (times = 1) => {
      const { shown } = latest.current;
      const standing = shown.map((name) => views[name]?.standing).find(Boolean);
      const frame = frames.current.get(shown[0]);
      if (!standing || !frame) return;
      const aspect = frame.clientWidth / Math.max(1, frame.clientHeight);
      const [yaw, pitch] = camera.current;
      camera.current = [yaw, pitch, fit(standing.wide, standing.tall, aspect) * times];
      ask();
    },
    [views, ask],
  );
  const picture = `${choice.weapon} ${choice.all} ${choice.shown.length}`;
  const standing = choice.shown.map((name) => views[name]?.standing?.tall ?? 0).join();
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when another picture stands
  useEffect(() => {
    const now = `${picture} ${standing}`;
    if (fitted.current === "asked" || fitted.current === now || !/[1-9]/.test(standing)) return;
    fitted.current = now;
    if (choice.all) camera.current = [0, 0.1, camera.current[2]];
    close();
  }, [picture, standing]);

  useEffect(() => {
    const hear = (event: MessageEvent<FromView>) => {
      if (!isLocal(event.origin)) return;
      const name = [...frames.current].find(([, f]) => f.contentWindow === event.source)?.[0];
      const message = event.data;
      if (!name || !message?.lab) return;
      if (message.lab === "file") {
        // The file wins over the sliders: it is newer.
        patch(name, () => ({ file: message.looks, text: message.looks }));
        ask(name);
      } else if (message.lab === "started") {
        patch(name, () => ({ state: message.renderer === "webgpu" ? "WebGPU" : "WebGL2" }));
        ask(name);
      } else if (message.what.source !== undefined) {
        const { source, errors = [] } = message.what;
        patch(name, (was) => ({
          // A good file ends what the engine said of a bad one.
          errors: { ...was.errors, [source]: errors, ...(errors.length ? {} : { engine: [] }) },
        }));
      } else if (message.what.seconds !== undefined) {
        const state = `Saved file shown after ${message.what.seconds.toFixed(2)} s`;
        patch(name, () => ({ state }));
      } else if (message.what.standing) {
        const { standing } = message.what;
        patch(name, () => ({ standing }));
      } else if (message.what.labels) {
        const { labels } = message.what;
        patch(name, () => ({ labels }));
      } else if (message.what.error) {
        const { error } = message.what;
        patch(name, ({ errors }) => {
          // A panic says why first, and then only that it stopped.
          const engine = [...(errors.engine ?? []), error].slice(0, 3);
          return { errors: { ...errors, engine } };
        });
      }
    };
    addEventListener("message", hear);
    return () => removeEventListener("message", hear);
  }, [ask, patch]);

  useEffect(() => {
    if (!choice.turning) return;
    let last = performance.now();
    let frame = requestAnimationFrame(function turn(now) {
      camera.current = [camera.current[0] + (now - last) * 0.0003, ...camera.current.slice(1)] as
        Wish["view"];
      last = now;
      ask();
      frame = requestAnimationFrame(turn);
    });
    return () => cancelAnimationFrame(frame);
  }, [choice.turning, ask]);

  // The numbers of the chosen infusion, in the version being tuned.
  const target = choice.shown.includes(tuned) ? tuned : choice.shown[0];
  const view = views[target] ?? EMPTY;
  const id = choice.glow ?? "";
  const was = useMemo(() => numbers(view.file, id), [view.file, id]);
  const now = useMemo(() => numbers(view.text, id), [view.text, id]);
  const sending = useRef<number>(undefined);
  const tuning = useRef("");
  const tune = (text: string) => {
    patch(target, () => ({ text }));
    // Not for every pixel moved, but while it moves.
    tuning.current = text;
    sending.current ??= window.setTimeout(() => {
      sending.current = undefined;
      post(target, { lab: "looks", text: tuning.current });
    }, 60);
  };
  const count = (what: "swings" | "steps" | "restarts") => {
    counts.current[what] += 1;
    ask();
  };
  const place = (at: Wish["view"]) => {
    camera.current = at;
    ask();
  };

  return (
    <div className="lab">
      <aside className="side">
        <h1>Infusion lab</h1>
        <h2>Infusion</h2>
        <div className="list">
          <Choose on={choice.all} set={() => change({ all: !choice.all })}>
            All
          </Choose>
          <Choose on={!choice.all && !choice.glow} set={() => change({ all: false, glow: null })}>
            None
          </Choose>
          {setup.infusions.map((each) => (
            <Choose
              key={each.id}
              on={!choice.all && choice.glow === each.id}
              set={() => change({ all: false, glow: each.id })}
            >
              {each.name}
            </Choose>
          ))}
        </div>
        <h2>Weapon</h2>
        <div className="row">
          {setup.weapons.map((each) => (
            <Choose
              key={each}
              on={choice.weapon === `weapons/${each}.glb`}
              set={() => change({ weapon: `weapons/${each}.glb` })}
            >
              {title(each)}
            </Choose>
          ))}
        </div>
        <h2>Background</h2>
        <div className="row">
          {BACKGROUNDS.map(([key, name]) => (
            <Choose
              key={key}
              on={choice.background === key}
              set={() => change({ background: key })}
            >
              {name}
            </Choose>
          ))}
        </div>
        <h2>Light</h2>
        <div className="row">
          <Choose on={!choice.shade} set={() => change({ shade: false })}>
            Sun
          </Choose>
          <Choose on={choice.shade} set={() => change({ shade: true })}>
            Shade
          </Choose>
          <Choose on={choice.bloom} set={() => change({ bloom: !choice.bloom })}>
            Bloom
          </Choose>
        </div>
        <h2>Motion</h2>
        <div className="row">
          {MOTIONS.map(([key, name]) => (
            <Choose
              key={key}
              on={choice.motion === key}
              set={() => {
                counts.current.restarts += 1;
                change({ motion: key });
              }}
            >
              {name}
            </Choose>
          ))}
          <button type="button" onClick={() => count("swings")}>
            Swing once
          </button>
        </div>
        <h2>Speed</h2>
        <div className="row">
          {SPEEDS.map(([speed, name]) => (
            <Choose key={name} on={choice.speed === speed} set={() => change({ speed })}>
              {name}
            </Choose>
          ))}
          <Choose on={choice.paused} set={() => change({ paused: !choice.paused })}>
            Pause
          </Choose>
          <button type="button" disabled={!choice.paused} onClick={() => count("steps")}>
            Next frame
          </button>
        </div>
        <h2>Camera</h2>
        <div className="row">
          <button type="button" onClick={() => close()}>
            Fit
          </button>
          <button type="button" onClick={() => close(0.4)}>
            Close-up
          </button>
          <button
            type="button"
            onClick={() => place([camera.current[0], GAME_VIEW.pitch, GAME_VIEW.distance])}
          >
            Game distance
          </button>
          <Choose on={choice.turning} set={() => change({ turning: !choice.turning })}>
            Turn slowly
          </Choose>
        </div>
        <p className="hint">Drag to turn, scroll to zoom.</p>
        {versions.length > 1 && (
          <>
            <h2>Versions</h2>
            <div className="row">
              {versions.map(({ name }) => (
                <Choose
                  key={name}
                  on={choice.shown.includes(name)}
                  set={() => {
                    const shown = versions
                      .map((each) => each.name)
                      .filter((each) => (each === name) !== choice.shown.includes(each));
                    if (shown.length) change({ shown });
                  }}
                >
                  {name}
                </Choose>
              ))}
            </div>
          </>
        )}
        <h2>Renderer</h2>
        <div className="row">
          {[
            ["auto", "As the game"],
            ["webgpu", "WebGPU"],
            ["webgl2", "WebGL2"],
          ].map(([key, name]) => (
            <Choose key={key} on={choice.renderer === key} set={() => change({ renderer: key })}>
              {name}
            </Choose>
          ))}
        </div>
        {!choice.all && was.length > 0 && (
          <>
            <h2>Numbers{choice.shown.length > 1 ? `: ${target}` : ""}</h2>
            {choice.shown.length > 1 && (
              <div className="row">
                {choice.shown.map((name) => (
                  <Choose key={name} on={name === target} set={() => setTuned(name)}>
                    {name}
                  </Choose>
                ))}
              </div>
            )}
            {now.map(({ key, value }, k) => {
              const before = was[k]?.value ?? value;
              const [min, max, step] = range(id, key, before);
              const set = (value: number) => tune(withNumber(view.text, id, key, value));
              return (
                <label key={key} className={value === before ? "number" : "number changed"}>
                  <span title={key}>{label(key)}</span>
                  <input
                    type="range"
                    min={min}
                    max={max}
                    step={step}
                    value={value}
                    onChange={(event) => set(Number(event.target.value))}
                  />
                  <input
                    type="number"
                    aria-label={`${key}, exact`}
                    step="any"
                    value={value}
                    onChange={(event) =>
                      event.target.value !== "" && set(Number(event.target.value))
                    }
                  />
                </label>
              );
            })}
            <div className="row">
              <button
                type="button"
                onClick={async () => {
                  await navigator.clipboard.writeText(lines(view.text, id));
                  setCopied(true);
                  setTimeout(() => setCopied(false), 1500);
                }}
              >
                {copied ? "Copied" : "Copy TOML"}
              </button>
              <button
                type="button"
                disabled={view.text === view.file}
                onClick={() => tune(view.file)}
              >
                Back to the file
              </button>
            </div>
          </>
        )}
      </aside>
      <div
        className="views"
        onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
        onPointerMove={(event) => {
          if (event.buttons) place(turned(camera.current, event.movementX, event.movementY));
        }}
        onWheel={(event) => place(turned(camera.current, 0, 0, event.deltaY))}
      >
        {versions
          .filter(({ name }) => choice.shown.includes(name))
          .map(({ name, url }) => {
            const { state, errors, labels } = views[name] ?? EMPTY;
            const wrong = Object.entries(errors).filter(([, each]) => each.length);
            const renderer = choice.renderer === "auto" ? "" : `?renderer=${choice.renderer}`;
            return (
              <div className="view" key={name} data-version={name}>
                <iframe
                  key={renderer}
                  title={name}
                  src={`${url}/dev/infusion-view.html${renderer}`}
                  ref={(frame) => {
                    if (frame) frames.current.set(name, frame);
                    else frames.current.delete(name);
                  }}
                />
                {versions.length > 1 && <div className="name">{name}</div>}
                <div className="state">{state}</div>
                {labels.map(([glow, [x, y]]) => (
                  <div
                    className="label"
                    key={glow}
                    style={{ left: `${x * 100}%`, top: `${y * 100}%` }}
                  >
                    {setup.infusions.find((each) => each.id === glow)?.name ?? glow}
                  </div>
                ))}
                {wrong.length > 0 && (
                  <pre className="errors">
                    {wrong
                      .map(([file, each]) =>
                        [
                          file === "engine"
                            ? "The engine reported this. If the view stopped, reload the page."
                            : `${file}: the last good one is still shown.`,
                          ...each,
                        ].join("\n"),
                      )
                      .join("\n\n")}
                  </pre>
                )}
              </div>
            );
          })}
      </div>
    </div>
  );
}

const root = createRoot(document.getElementById("lab")!);
fetch("/__infusion-lab/setup")
  .then((response) => {
    if (!response.ok || !response.headers.get("content-type")?.includes("json"))
      throw new Error("Start the lab with scripts/infusion-lab.sh.");
    return response.json();
  })
  .then((setup: Setup) => root.render(<Lab setup={setup} />))
  .catch((error) => root.render(<p>{String(error.message)}</p>));
