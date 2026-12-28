import { useRef, useState, type CSSProperties, type PointerEvent, type ReactNode } from "react";
import { Button } from "../../ui/Button";
import {
  chosen,
  chosenVariant,
  defaultAppearance,
  eyeSet,
  featureGroups,
  groupLabels,
  hairSet,
  muscleTargets,
  outfitSlots,
  randomAppearance,
  selectKit,
  skinSet,
  swatchOf,
  tintsEyes,
  tintsSkin,
  type Appearance,
  type Group,
  type Kit,
  type Swatch,
} from "../../domain/appearance";
import {
  appearance,
  appearanceSaveError,
  beforeMatch,
  characterKits,
  customizerVisible,
  finishCharacter,
  PREVIEW_PITCH_LIMIT,
  preview,
  updateAppearance,
} from "../../state/appearance";
import { enterGame } from "../../runtime/hub";
import { engine } from "../../state/session";
import { useStore } from "../../state/store";
import { ancestryNames, bodyNames, describe, optionName, variantName } from "./labels";
import { ArmorSlots } from "./ArmorSlots";
import "./customizer.css";

type Tab = "body" | "head" | "outfit";
const tabs: [Tab, string][] = [
  ["body", "Body"],
  ["head", "Head"],
  ["outfit", "Outfit"],
];
const materialLabels: Record<string, string> = {
  Ranger: "Ranger colors",
  Peasant: "Peasant colors",
  Hair_Fantasy: "Hair shade",
};

function Choices({
  label,
  options,
  value,
  onChange,
}: {
  label: string;
  options: { id: string; label: string }[];
  value: string | undefined;
  onChange: (id: string) => void;
}) {
  return (
    <fieldset className="customizer-field">
      <legend>{label}</legend>
      <div className="customizer-choices" role="radiogroup" aria-label={label}>
        {options.map((option) => (
          <button
            key={option.id}
            type="button"
            role="radio"
            aria-checked={option.id === value}
            className="customizer-choice kit-button kit-choice"
            onClick={() => onChange(option.id)}
          >
            {option.label}
          </button>
        ))}
      </div>
    </fieldset>
  );
}

function Swatches({
  label,
  options,
  value,
  onChange,
}: {
  label: string;
  options: Swatch[];
  value: string;
  onChange: (id: string) => void;
}) {
  const current = options.find((o) => o.id === value);
  return (
    <fieldset className="customizer-field">
      <legend>
        {label} {current && <span className="customizer-current">{current.label}</span>}
      </legend>
      <div className="customizer-swatches" role="radiogroup" aria-label={label}>
        {options.map((option) => (
          <button
            key={option.id}
            type="button"
            role="radio"
            aria-checked={option.id === value}
            aria-label={option.label}
            title={option.label}
            className="customizer-swatch"
            style={{ background: `var(--pal-${option.color})` }}
            onClick={() => onChange(option.id)}
          />
        ))}
      </div>
    </fieldset>
  );
}

function Section({ children }: { children: ReactNode }) {
  return <div className="customizer-section stack">{children}</div>;
}

const unique = (values: string[]) => [...new Set(values)];

interface TabProps {
  kits: Kit[];
  kit: Kit;
  look: Appearance;
  set: (next: Appearance) => void;
}

const setGroup = (look: Appearance, group: Group, id: string): Appearance => ({
  ...look,
  groups: { ...look.groups, [group]: id },
});

function variantChoices(kit: Kit, material: string) {
  return (kit.materials[material]?.variants ?? []).map((v, i) => ({
    id: v.id,
    // The undead's complexions are named; the other kits' skins are numbered shades.
    label: kit.ancestry === "undead" ? v.label : variantName(material, i, v.label),
  }));
}

function BodyTab({ kits, kit, look, set }: TabProps) {
  // The default look's body (the male) comes first, whatever order the kits were built in.
  const bodies = unique(kits.map((k) => k.body)).sort(
    (a, b) => Number(b === defaultAppearance.body) - Number(a === defaultAppearance.body),
  );
  const ancestries = unique(kits.map((k) => k.ancestry));
  const skin = variantChoices(kit, "Skin");
  return (
    <Section>
      <Choices
        label="Body type"
        options={bodies.map((id) => ({ id, label: bodyNames[id] ?? id }))}
        value={kit.body}
        onChange={(body) => set({ ...look, body })}
      />
      {ancestries.length > 1 && (
        <Choices
          label="Ancestry"
          options={ancestries.map((id) => ({
            id,
            label: ancestryNames[id] ?? id,
          }))}
          value={kit.ancestry}
          onChange={(ancestry) => set({ ...look, ancestry })}
        />
      )}
      {tintsSkin(kit) && (
        <Swatches
          label="Skin tone"
          options={skinSet.options}
          value={swatchOf(skinSet, look.skinTone)?.id ?? look.skinTone}
          onChange={(skinTone) => set({ ...look, skinTone })}
        />
      )}
      {skin.length > 1 && (
        <Choices
          label={kit.ancestry === "human" ? "Underwear" : "Complexion"}
          options={skin}
          value={chosenVariant(kit, look, "Skin")?.id}
          onChange={(id) => set({ ...look, variants: { ...look.variants, Skin: id } })}
        />
      )}
      {kit.morph && (
        <label className="customizer-field customizer-slider">
          <span>Build</span>
          <input
            type="range"
            className="kit-slider"
            min={0}
            max={1}
            step={0.05}
            value={look.build}
            style={{ "--kit-share": look.build } as CSSProperties}
            onChange={(e) => set({ ...look, build: e.target.valueAsNumber })}
          />
          <span className="customizer-range-labels" aria-hidden="true">
            <span>Lean</span>
            <span>Heavy</span>
          </span>
        </label>
      )}
      {muscleTargets(kit).length > 0 && (
        <label className="customizer-field customizer-slider">
          <span>
            {kit.build?.label ?? "Muscle"}{" "}
            <span className="customizer-current" aria-hidden="true">
              {look.muscle}
            </span>
          </span>
          <input
            type="range"
            className="kit-slider"
            min={0}
            max={100}
            step={1}
            value={look.muscle}
            style={{ "--kit-share": look.muscle / 100 } as CSSProperties}
            onChange={(e) => set({ ...look, muscle: e.target.valueAsNumber })}
          />
          <span className="customizer-range-labels" aria-hidden="true">
            <span>Slim</span>
            <span>Muscular</span>
          </span>
        </label>
      )}
    </Section>
  );
}

function HeadTab({ kit, look, set }: TabProps) {
  const eyes = kit.materials.Eyes?.variants ?? [];
  const tintedEyes = tintsEyes(kit);
  const tinted = (part: "brows" | "facialHair") =>
    Object.values(kit.materials).some((m) => m.tint === part);
  const hairs = hairSet(kit);
  /** The offered swatch a saved id shows as (a retired one shows as the nearest). */
  const shown = (id: string) => swatchOf(hairs, id)?.id ?? id;
  const hooded = kit.groups.head && chosen(kit, look, "head")?.id !== "none";
  const shades = variantChoices(kit, "Hair_Fantasy");
  return (
    <Section>
      {featureGroups.map(
        (group) =>
          // A group with no choice to make (only "None", such as facial hair on a body without beards) is hidden.
          (kit.groups[group]?.length ?? 0) > 1 && (
            <Choices
              key={group}
              label={groupLabels[group]}
              options={kit.groups[group].map((o) => ({
                id: o.id,
                label: optionName(kit, o),
              }))}
              value={chosen(kit, look, group)?.id}
              onChange={(id) => set(setGroup(look, group, id))}
            />
          ),
      )}
      {hooded && <p className="customizer-note">Hidden by your hood.</p>}
      <Swatches
        label="Hair color"
        options={hairs.options}
        value={shown(look.hairColor)}
        onChange={(hairColor) => {
          // Brows and beard follow the hair until they are given their own colour.
          const follow = (own: string) => (own === look.hairColor ? hairColor : own);
          set({
            ...look,
            hairColor,
            browColor: follow(look.browColor),
            facialHairColor: follow(look.facialHairColor),
          });
        }}
      />
      {tinted("brows") && (
        <Swatches
          label="Eyebrow color"
          options={hairs.options}
          value={shown(look.browColor)}
          onChange={(browColor) => set({ ...look, browColor })}
        />
      )}
      {tinted("facialHair") && (
        <Swatches
          label="Facial hair color"
          options={hairs.options}
          value={shown(look.facialHairColor)}
          onChange={(facialHairColor) => set({ ...look, facialHairColor })}
        />
      )}
      {shades.length > 1 && (
        <Choices
          label={materialLabels.Hair_Fantasy}
          options={shades}
          value={chosenVariant(kit, look, "Hair_Fantasy")?.id}
          onChange={(id) => set({ ...look, variants: { ...look.variants, Hair_Fantasy: id } })}
        />
      )}
      {tintedEyes && (
        <Swatches
          label="Eye color"
          options={eyeSet.options}
          value={swatchOf(eyeSet, look.eyes)?.id ?? kit.eyes}
          onChange={(eyes) => set({ ...look, eyes })}
        />
      )}
      {!tintedEyes && eyes.length > 0 && (
        <Choices
          label={kit.ancestry === "undead" ? "Eye glow" : "Eyes"}
          options={eyes}
          value={chosenVariant(kit, look, "Eyes")?.id}
          onChange={(eyes) => set({ ...look, eyes })}
        />
      )}
    </Section>
  );
}

function OutfitTab({ kit, look, set }: TabProps) {
  const slots = outfitSlots.filter((slot) => kit.groups[slot]);
  const armor = <ArmorSlots kit={kit} look={look} set={set} />;
  // The finished kits wear armor; only the older ones have outfits of their own.
  if (!slots.length) return armor;
  const sets = unique(
    slots.flatMap((slot) => kit.groups[slot].map((o) => o.id)).filter((id) => id !== "none"),
  );
  const variants = sets.filter((name) => (kit.materials[name]?.variants?.length ?? 0) > 1);
  return (
    <Section>
      {armor}
      <div className="customizer-sets">
        {sets.map((name) => (
          <Button
            key={name}
            variant="soft"
            size="1"
            onClick={() => {
              let next = look;
              for (const slot of slots)
                if (slot !== "head" && kit.groups[slot].some((o) => o.id === name))
                  next = setGroup(next, slot, name);
              set(next);
            }}
          >
            {optionName(kit, { id: name, label: name })} set
          </Button>
        ))}
        <Button
          variant="soft"
          color="gray"
          size="1"
          onClick={() => {
            let next = look;
            for (const slot of slots) next = setGroup(next, slot, "none");
            set(next);
          }}
        >
          Unequip all
        </Button>
      </div>
      {slots.map((slot) => (
        <Choices
          key={slot}
          label={groupLabels[slot]}
          options={kit.groups[slot].map((o) => ({
            id: o.id,
            label: optionName(kit, o),
          }))}
          value={chosen(kit, look, slot)?.id}
          onChange={(id) => set(setGroup(look, slot, id))}
        />
      ))}
      {variants.map((name) => (
        <Choices
          key={name}
          label={materialLabels[name] ?? `${name} colors`}
          options={variantChoices(kit, name)}
          value={chosenVariant(kit, look, name)?.id}
          onChange={(id) => set({ ...look, variants: { ...look.variants, [name]: id } })}
        />
      ))}
    </Section>
  );
}

/** Drag to orbit the character as the ordinary camera does (across turns,
 * up and down tilts), wheel to zoom; view controls float over it. */
export function Stage() {
  const drag = useRef<{
    x: number;
    y: number;
    yaw: number;
    pitch: number;
  } | null>(null);
  const view = useStore(preview, (v) => v);
  const status = useStore(engine, (s) => s?.character.status);
  return (
    <div
      className="customizer-stage"
      onPointerDown={(e: PointerEvent) => {
        if ((e.target as Element).closest("button")) return;
        // No text selection or native drag-and-drop: either makes the browser cancel the pointer mid-turn.
        e.preventDefault();
        e.currentTarget.setPointerCapture?.(e.pointerId);
        const { yaw, pitch } = preview.get();
        drag.current = { x: e.clientX, y: e.clientY ?? 0, yaw, pitch };
      }}
      onPointerMove={(e: PointerEvent) => {
        if (!drag.current) return;
        // Dragging down lifts the eye to look down, as the ordinary orbit's
        // 0.004 rad per pixel does.
        const pitch = drag.current.pitch + ((e.clientY ?? 0) - drag.current.y) * 0.004;
        preview.set({
          ...preview.get(),
          // The same way round as the ordinary camera: the scene follows the
          // hand.
          yaw: drag.current.yaw - (e.clientX - drag.current.x) * 0.01,
          pitch: Math.min(PREVIEW_PITCH_LIMIT, Math.max(-PREVIEW_PITCH_LIMIT, pitch)),
        });
      }}
      onPointerUp={() => {
        drag.current = null;
      }}
      onPointerCancel={() => {
        drag.current = null;
      }}
      onLostPointerCapture={() => {
        drag.current = null;
      }}
      onDragStart={(e) => e.preventDefault()}
      onWheel={(e) => {
        const current = preview.get();
        preview.set({
          ...current,
          zoom: Math.min(1, Math.max(0, current.zoom - e.deltaY * 0.0015)),
        });
      }}
    >
      {status === "loading" && (
        <p className="customizer-badge kit-plate" role="status">
          Updating…
        </p>
      )}
      {status === "failed" && (
        <p className="customizer-badge kit-plate" role="alert">
          That option could not be shown.
        </p>
      )}
      <div className="customizer-view kit-plate" role="group" aria-label="View">
        <button
          type="button"
          className="customizer-view-button kit-pick"
          aria-label="Turn left"
          onClick={() => preview.set({ ...view, yaw: view.yaw - Math.PI / 4 })}
        >
          ⟲
        </button>
        <button
          type="button"
          className="customizer-view-button kit-pick"
          aria-pressed={view.zoom < 0.5}
          onClick={() => preview.set({ ...view, zoom: 0 })}
        >
          Full body
        </button>
        <button
          type="button"
          className="customizer-view-button kit-pick"
          aria-pressed={view.zoom >= 0.5}
          onClick={() => preview.set({ ...view, zoom: 1 })}
        >
          Face
        </button>
        <button
          type="button"
          className="customizer-view-button kit-pick"
          aria-label="Turn right"
          onClick={() => preview.set({ ...view, yaw: view.yaw + Math.PI / 4 })}
        >
          ⟳
        </button>
      </div>
      <p className="customizer-hint" aria-hidden="true">
        Drag to turn · Scroll to zoom
      </p>
    </div>
  );
}

export function Customizer() {
  const visible = useStore(customizerVisible, (v) => v);
  const kits = useStore(characterKits, (k) => k);
  const look = useStore(appearance, (a) => a);
  const saveError = useStore(appearanceSaveError, (e) => e);
  const first = useStore(beforeMatch, (v) => v);
  const [tab, setTab] = useState<Tab>("body");
  const kit = selectKit(kits, look);
  if (!visible || !kit) return null;
  const close = () => customizerVisible.set(false);
  // The first creation, from the launcher page, goes on into the game.
  const done = () => {
    if (first) {
      finishCharacter();
      enterGame();
    } else close();
  };
  return (
    <div className="customizer">
      <Stage />
      <aside
        className="customizer-panel kit-panel"
        aria-label="Appearance"
        data-keyboard-owner="true"
      >
        <header className="customizer-header kit-header">
          <div>
            <h2>Appearance</h2>
            <p className="customizer-summary">{describe(kit, look)}</p>
          </div>
          <button type="button" className="kit-close" aria-label="Close appearance" onClick={close}>
            ×
          </button>
        </header>
        <div className="customizer-tabs" role="tablist" aria-label="Customization">
          {tabs.map(([id, label]) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={tab === id}
              className="customizer-tab"
              onClick={() => setTab(id)}
            >
              {label}
            </button>
          ))}
        </div>
        <div className="customizer-body" role="tabpanel">
          {tab === "body" ? (
            <BodyTab kits={kits} kit={kit} look={look} set={updateAppearance} />
          ) : tab === "head" ? (
            <HeadTab kits={kits} kit={kit} look={look} set={updateAppearance} />
          ) : (
            <OutfitTab kits={kits} kit={kit} look={look} set={updateAppearance} />
          )}
        </div>
        {saveError && (
          <p className="customizer-note" role="alert">
            {saveError}
          </p>
        )}
        <footer className="customizer-footer">
          <Button
            className="action-button"
            variant="surface"
            color="gray"
            onClick={() =>
              updateAppearance({ ...randomAppearance(kits), hiddenArmor: look.hiddenArmor })
            }
          >
            Randomize
          </Button>
          <Button
            className="action-button"
            variant="surface"
            color="gray"
            onClick={() => updateAppearance({ ...defaultAppearance })}
          >
            Reset
          </Button>
          <span className="customizer-footer-gap" />
          <Button onClick={done}>{first ? "Enter the game" : "Done"}</Button>
        </footer>
      </aside>
    </div>
  );
}
