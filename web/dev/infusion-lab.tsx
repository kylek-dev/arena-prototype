/**
 * Dev-only infusion lab (ADR 0206): `scripts/infusion-lab.sh`, then open
 * http://127.0.0.1:8020/dev/infusions.html. A weapon and its infusion alone,
 * close up, in the real engine; one view for each version compared, all on
 * one camera. What is chosen is kept in the address, so a view can be opened
 * again. Not part of the production build.
 */
import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { palette } from "../src/domain/palette";
import {
  ALL_SMOKE,
  type FromView,
  GAME_VIEW,
  type Layer,
  type Smoke,
  TABS,
  type Tab,
  type Table,
  type ToView,
  type Told,
  type Wish,
  colors,
  copied,
  fit,
  isLocal,
  label,
  layerRange,
  layers,
  numbers,
  range,
  shows,
  tab as tabOf,
  turned,
  withSmoke,
  withValue,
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
const BACKGROUNDS: [string, string][] = [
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

const RENDERERS: [string, string][] = [
  ["auto", "As the game"],
  ["webgpu", "WebGPU"],
  ["webgl2", "WebGL2"],
];

/** Only the weapon, its place on the page always the same: for the tools in
 * scripts/infusion. */
const BARE = new URLSearchParams(location.search).has("bare");

interface Over {
  smoke: Smoke;
  off: string[];
}
const NOTHING: Over = { smoke: {}, off: [] };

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

/** A number: a slider, its exact value, and the way back to the file's. */
function Slide(props: {
  name: string;
  hint?: string;
  value: number;
  was: number;
  reach: [min: number, max: number, step: number];
  set: (value: number) => void;
}) {
  const { name, hint, value, was, set } = props;
  const [min, max, step] = props.reach;
  return (
    <div className={value === was ? "number" : "number changed"}>
      <span title={hint}>{name}</span>
      <input
        type="range"
        aria-label={name}
        {...{ min, max, step, value }}
        onChange={(event) => set(Number(event.target.value))}
      />
      <input
        type="number"
        aria-label={`${name}, exact`}
        step="any"
        value={Number(value.toFixed(5))}
        onChange={(event) => event.target.value !== "" && set(Number(event.target.value))}
      />
      <button
        type="button"
        className="back"
        aria-label={`${name}: back to ${was}`}
        title={`Back to ${was}`}
        disabled={value === was}
        onClick={() => set(was)}
      >
        ↺
      </button>
    </div>
  );
}

const FAMILIES = [...new Set(Object.keys(palette).map((key) => key.replace(/-\d+$/, "")))]
  // A person's, not a spell's.
  .filter((family) => !/skin|hair|eye|grave/.test(family))
  .map((family) => ({
    family,
    shades: Object.entries(palette).filter(([key]) => key.replace(/-\d+$/, "") === family),
  }));

/** A color: a swatch of the palette, all of them on a click. `own` are the
 * infusion's own three, for what it sheds. */
function Swatch(props: {
  name: string;
  value: string;
  was: string;
  own?: Record<string, string>;
  set: (value: string) => void;
}) {
  const { name, value, was, own = {}, set } = props;
  const [open, setOpen] = useState(false);
  const shown = (key: string) =>
    key === "white" ? "#fff" : (palette[(own[key] ?? key) as keyof typeof palette] ?? "none");
  const chip = (key: string) => (
    <button
      key={key}
      type="button"
      className="chip"
      aria-label={key}
      aria-pressed={key === value}
      title={key}
      style={{ background: shown(key) }}
      onClick={() => set(key)}
    />
  );
  return (
    <div className={value === was ? "color" : "color changed"}>
      <button type="button" className="of" aria-expanded={open} onClick={() => setOpen(!open)}>
        <span>{name}</span>
        <i style={{ background: shown(value) }} />
        <em>{value || "mixed"}</em>
      </button>
      {open && (
        <div className="swatches">
          {Object.keys(own).length > 0 && (
            <div>
              <span>its own</span>
              {Object.keys(own).map(chip)}
            </div>
          )}
          {FAMILIES.map(({ family, shades }) => (
            <div key={family}>
              <span>{family}</span>
              {shades.map(([key]) => chip(key))}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

/** What one tab tunes of an infusion. */
function Tuned(props: {
  file: string;
  text: string;
  id: string;
  open: Tab;
  over: Over;
  setOver: (over: Over) => void;
  set: (key: string, value: number | string, layer?: string) => void;
  setAll: (of: "color" | "hot", value: string) => void;
}) {
  const { file, text, id, open, over, setOver, set, setAll } = props;
  const own = Object.fromEntries(
    colors(text, id)
      .filter(({ key }) => key.startsWith("tint."))
      .map(({ key, value }) => [key.slice(5), value]),
  );
  const values = (of: string, table: Table, wanted: (key: string) => boolean) => {
    const layer = table === "emitters" ? of : undefined;
    const was = new Map<string, number | string>(
      [...numbers(file, of, table), ...colors(file, of, table)].map((each) => [
        each.key,
        each.value,
      ]),
    );
    const now = numbers(text, of, table).filter(({ key }) => wanted(key));
    const tints = colors(text, of, table).filter(({ key }) => wanted(key));
    const long = (key: string) =>
      [...now, ...tints].filter((each) => each.key.replace(/\d$/, "") === key.replace(/\d$/, ""))
        .length;
    return [
      ...tints.map(({ key, value }) => (
        <Swatch
          key={key}
          name={label(key, long(key))}
          value={value}
          was={String(was.get(key) ?? value)}
          own={layer ? own : undefined}
          set={(value) => set(key, value, layer)}
        />
      )),
      ...now.map(({ key, value }) => {
        const before = Number(was.get(key) ?? value);
        return (
          <Slide
            key={key}
            name={label(key, long(key), id)}
            hint={key}
            value={value}
            was={before}
            reach={layer ? layerRange(key, before) : range(id, key, before)}
            set={(value) => set(key, value, layer)}
          />
        );
      }),
    ];
  };
  const all = layers(text, id);
  const section = (layer: Layer) => {
    const off = over.off.includes(layer.id);
    return (
      <details key={layer.id} className={off ? "off" : ""}>
        <summary>
          <b>{layer.what}</b> {layer.name}
          {!layer.trail && (
            <button
              type="button"
              aria-pressed={!off}
              onClick={(event) => {
                event.preventDefault();
                const others = over.off.filter((each) => each !== layer.id);
                setOver({ ...over, off: off ? others : [...others, layer.id] });
              }}
            >
              {off ? "Hidden" : "Shown"}
            </button>
          )}
        </summary>
        {values(layer.id, "emitters", (key) => !/^offset\.[02]$/.test(key))}
      </details>
    );
  };
  const own_ = values(id, "glows", (key) => tabOf(key) === open && shows(text, id, key));
  if (open !== "Smoke")
    return (
      <>
        {own_.length ? own_ : <p className="hint">Nothing to set here for this infusion.</p>}
        {open === "Trail and light" && all.filter((each) => each.trail).map(section)}
      </>
    );
  const smoke = all.filter((each) => each.what === "Smoke");
  /** The one color all smoke has, if it is one. */
  const one = (from: string, of: "color" | "hot") => {
    const found = smoke.flatMap((each) =>
      colors(from, each.id, "emitters").filter(({ key }) => key.startsWith(of)),
    );
    const names = new Set(found.map(({ value }) => value));
    return names.size === 1 ? found[0].value : "";
  };
  return (
    <>
      {smoke.length > 0 && (
        <section>
          <h2>All smoke</h2>
          {(["color", "hot"] as const).map((of) => (
            <Swatch
              key={of}
              name={label(of)}
              value={one(text, of)}
              was={one(file, of)}
              own={own}
              set={(value) => setAll(of, value)}
            />
          ))}
          {(Object.keys(ALL_SMOKE) as (keyof typeof ALL_SMOKE)[]).map((name) => (
            <Slide
              key={name}
              name={`${name} ×`}
              value={over.smoke[name] ?? 1}
              was={1}
              reach={[0, 4, 0.02]}
              set={(value) => {
                const { [name]: _, ...rest } = over.smoke;
                setOver({ ...over, smoke: value === 1 ? rest : { ...rest, [name]: value } });
              }}
            />
          ))}
        </section>
      )}
      <h2>Layer by layer</h2>
      {all.filter((each) => !each.trail).map(section)}
    </>
  );
}

function Lab({ setup }: { setup: Setup }) {
  const first = useMemo(() => read(setup), [setup]);
  const [choice, setChoice] = useState(first.choice);
  const [views, setViews] = useState<Record<string, View>>({});
  const [tuned, setTuned] = useState(first.choice.shown.at(-1) ?? setup.name);
  const [done, setDone] = useState(false);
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
    if (BARE) address.set("bare", "1");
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

  // What is tuned: the chosen infusion, in the version chosen for it.
  const target = choice.shown.includes(tuned) ? tuned : choice.shown[0];
  const view = views[target] ?? EMPTY;
  const id = choice.glow ?? "";
  const [open, setOpen] = useState<Tab>("Blade");
  // Laid over the file's text: all smoke at once, and layers not shown.
  const [over, setOver] = useState<Over>(NOTHING);
  const text = useMemo(
    () => withSmoke(view.text, id, over.smoke, over.off),
    [view.text, id, over],
  );
  // Another infusion, or a newer file, starts from what the file says.
  // biome-ignore lint/correctness/useExhaustiveDependencies: these are what it starts anew for
  useEffect(() => setOver(NOTHING), [id, target, view.file]);
  const sent = useRef<Record<string, string>>({});
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new file is already in the engine
  useEffect(() => {
    sent.current[target] = view.file;
  }, [target, view.file]);
  const sending = useRef<number>(undefined);
  const tuning = useRef({ target, text });
  tuning.current = { target, text };
  useEffect(() => {
    if (!text || sent.current[target] === text) return;
    // Not for every pixel moved, but while it moves.
    sending.current ??= window.setTimeout(() => {
      const { target, text } = tuning.current;
      sending.current = undefined;
      sent.current[target] = text;
      post(target, { lab: "looks", text });
    }, 90);
  }, [text, target, post]);
  const tune = (text: string) => patch(target, () => ({ text }));
  const count = (what: "swings" | "steps" | "restarts") => {
    counts.current[what] += 1;
    ask();
  };
  const place = (at: Wish["view"]) => {
    camera.current = at;
    ask();
  };

  const pick = (name: string, value: string, options: [string, string][], set: (v: string) => void) => (
    <label className="pick">
      <span>{name}</span>
      <select value={value} onChange={(event) => set(event.target.value)}>
        {options.map(([key, name]) => (
          <option key={key} value={key}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );

  return (
    <div className={BARE ? "lab bare" : "lab"}>
      <nav className="side">
        <h1>Infusion lab</h1>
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
      </nav>
      <header className="bar">
        <div className="group">
          {pick(
            "Weapon",
            choice.weapon,
            setup.weapons.map((each) => [`weapons/${each}.glb`, title(each)]),
            (weapon) => change({ weapon }),
          )}
          {pick("Background", choice.background, BACKGROUNDS, (background) =>
            change({ background }),
          )}
          {pick("Renderer", choice.renderer, RENDERERS, (renderer) => change({ renderer }))}
        </div>
        <div className="group">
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
        <div className="group">
          {pick(
            "Speed",
            String(choice.speed),
            SPEEDS.map(([speed, name]) => [String(speed), name]),
            (speed) => change({ speed: Number(speed) }),
          )}
          <Choose on={choice.paused} set={() => change({ paused: !choice.paused })}>
            Pause
          </Choose>
          <button type="button" disabled={!choice.paused} onClick={() => count("steps")}>
            Next frame
          </button>
        </div>
        <div className="group">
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
        <div className="group">
          <Choose on={choice.shade} set={() => change({ shade: !choice.shade })}>
            Shade
          </Choose>
          <Choose on={choice.bloom} set={() => change({ bloom: !choice.bloom })}>
            Bloom
          </Choose>
        </div>
        {versions.length > 1 && (
          <div className="group">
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
        )}
      </header>
      {!choice.all && id && view.text && (
        <aside className="tune">
          <h1>{setup.infusions.find((each) => each.id === id)?.name}</h1>
          {choice.shown.length > 1 && (
            <div className="group">
              {choice.shown.map((name) => (
                <Choose key={name} on={name === target} set={() => setTuned(name)}>
                  {name}
                </Choose>
              ))}
            </div>
          )}
          <div className="tabs" role="tablist">
            {TABS.map((name) => (
              <button
                key={name}
                type="button"
                role="tab"
                aria-selected={open === name}
                onClick={() => setOpen(name)}
              >
                {name}
              </button>
            ))}
          </div>
          <div className="values" key={`${id} ${open}`}>
            <Tuned
              {...{ file: view.file, text: view.text, id, open, over, setOver }}
              set={(key, value, layer) =>
                tune(
                  layer
                    ? withValue(view.text, layer, key, value, "emitters")
                    : withValue(view.text, id, key, value),
                )
              }
              setAll={(of, value) => {
                let next = view.text;
                for (const layer of layers(next, id).filter((each) => each.what === "Smoke"))
                  for (const { key } of colors(next, layer.id, "emitters"))
                    if (key.startsWith(of)) next = withValue(next, layer.id, key, value, "emitters");
                tune(next);
              }}
            />
          </div>
          <div className="group foot">
            <button
              type="button"
              className="main"
              onClick={async () => {
                await navigator.clipboard.writeText(copied(view.file, text, id));
                setDone(true);
                setTimeout(() => setDone(false), 1500);
              }}
            >
              {done ? "Copied" : "Copy TOML"}
            </button>
            <button
              type="button"
              disabled={text === view.file}
              onClick={() => {
                tune(view.file);
                setOver(NOTHING);
              }}
            >
              Back to the file
            </button>
          </div>
        </aside>
      )}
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
