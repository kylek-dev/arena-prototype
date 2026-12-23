/**
 * Dev-only sheet of the stone kit (ADR 0185): `npm run dev`, then open
 * http://127.0.0.1:8000/dev/ui-kit.html. Every piece of styles/kit.css in
 * its states, each control labelled with the state it is meant to show;
 * hover, pressed and focus are the real pseudo-classes, so point at them or
 * force them in the browser's tools (`data-force` names which). Not part of
 * the production build.
 */
import "@fontsource-variable/alegreya/wght.css";
import "@fontsource/marcellus/400.css";
import { Button, Tabs, Theme } from "@radix-ui/themes";
import "@radix-ui/themes/styles.css";
import type { ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { ItemIcon } from "../src/features/rewards/ItemIcon";
import "../src/features/rewards/rewards.css";
import "../src/styles/global.css";
import "../src/ui/dock.css";
import { TooltipCard } from "../src/ui/Tooltip";

const STATES = ["normal", "hover", "active", "focus-visible", "disabled"] as const;
const force = (state: string) => (state === "normal" || state === "disabled" ? undefined : state);
const SLOTS = [
  ["common", "dye-moss"],
  ["uncommon", "dye-cerulean"],
  ["rare", "dye-gilded"],
  ["epic", "banner-griffin"],
] as const;

function Row({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div style={{ display: "grid", gridTemplateColumns: "92px 1fr", alignItems: "center" }}>
      <small>{name}</small>
      <div style={{ display: "flex", gap: 12, alignItems: "center" }}>{children}</div>
    </div>
  );
}

createRoot(document.getElementById("lab")!).render(
  <Theme
    id="overlay-theme"
    className="overlay-theme"
    appearance="dark"
    accentColor="gold"
    grayColor="slate"
    radius="medium"
    panelBackground="solid"
    style={{ minHeight: "100vh", background: "var(--pal-stone-2)" }}
  >
    <section
      className="dock-window kit-panel"
      style={{ width: 780, height: "auto", margin: 20, gap: 16, display: "grid", padding: 26 }}
    >
      <Row name="State">
        {STATES.map((state) => (
          <small key={state} style={{ width: 118 }}>
            {state === "active" ? "pressed" : state === "focus-visible" ? "focus" : state}
          </small>
        ))}
      </Row>
      <Row name="Button, 24 px">
        {STATES.map((state) => (
          <span key={state} style={{ width: 118 }}>
            <Button
              size="1"
              variant="soft"
              color="gray"
              className="kit-button"
              data-force={force(state)}
              disabled={state === "disabled"}
            >
              Forge
            </Button>
          </span>
        ))}
      </Row>
      <Row name="Button, 36 px">
        {STATES.map((state) => (
          <button
            key={state}
            type="button"
            className="kit-button"
            data-force={force(state)}
            disabled={state === "disabled"}
            style={{ width: 118, height: 36 }}
          >
            Accept
          </button>
        ))}
      </Row>
      <Row name="Ornate, 48 px">
        {STATES.map((state) => (
          <button
            key={state}
            type="button"
            className="kit-button kit-ornate"
            data-force={force(state)}
            disabled={state === "disabled"}
            style={{ width: 118, height: 48 }}
          >
            Enter
          </button>
        ))}
      </Row>
      <Row name="List row">
        {STATES.map((state) => (
          <button
            key={state}
            type="button"
            className="kit-button kit-choice"
            data-force={force(state)}
            disabled={state === "disabled"}
            style={{ width: 118, height: 48 }}
          >
            Title
          </button>
        ))}
      </Row>
      <Row name="Text field">
        <input className="kit-field" placeholder="Search" style={{ width: 180, height: 34 }} />
        <input className="kit-field" defaultValue="Griffin" style={{ width: 180, height: 34 }} />
        <input
          className="kit-field"
          defaultValue="Focused"
          data-force="focus-visible"
          style={{ width: 180, height: 34 }}
        />
      </Row>
      <Row name="Slots">
        <button type="button" className="bag-slot kit-slot empty" style={{ width: 40, height: 40, flex: "none" }} />
        {SLOTS.map(([rarity, id]) => (
          <button
            key={id}
            type="button"
            className={`bag-slot kit-slot rarity-${rarity}`}
            style={{ width: 40, height: 40, flex: "none" }}
          >
            <ItemIcon item={{ id, kind: id.startsWith("dye") ? "dye" : "banner" }} />
          </button>
        ))}
        {(["hover", "focus-visible"] as const).map((state) => (
          <button
            key={state}
            type="button"
            className="bag-slot kit-slot rarity-epic"
            data-force={state}
            style={{ width: 40, height: 40, flex: "none" }}
          >
            <ItemIcon item={{ id: "banner-griffin", kind: "banner" }} />
          </button>
        ))}
        <button
          type="button"
          className="infusion-choice kit-slot rarity-legendary"
          aria-pressed="true"
        >
          <ItemIcon item={{ id: "glow-hollow-star", kind: "weapon_glow" }} />
        </button>
        <small>empty, four rarities, hover, focus, chosen</small>
      </Row>
      <Row name="Tabs">
        <section
          className="dock-window kit-panel kit-tabbed"
          style={{ width: 560, height: 70, marginTop: 44 }}
        >
          <Tabs.Root defaultValue="a" style={{ width: 560 }}>
            <Tabs.List size="1" className="kit-tabs">
              <Tabs.Trigger value="a" className="kit-tab">
                Active, focus
              </Tabs.Trigger>
              <Tabs.Trigger value="b" className="kit-tab">
                Inactive
              </Tabs.Trigger>
              <Tabs.Trigger value="c" className="kit-tab" data-force="hover">
                Hover
              </Tabs.Trigger>
            </Tabs.List>
          </Tabs.Root>
        </section>
      </Row>
      <Row name="Tooltip">
        <div className="tooltip kit-tooltip" style={{ width: 300 }}>
          <TooltipCard
            title={<span className="rarity-epic item-name">Griffin Banner</span>}
            description="A banner to fly as your own."
            footer="Epic banner"
          />
        </div>
        <div className="tooltip kit-tooltip">Your dyes and banners.</div>
      </Row>
      <Row name="Bar">
        <div className="rewards-bar kit-bar">
          <span style={{ width: "62%" }} />
        </div>
        <div className="rewards-bar kit-bar" style={{ height: 20 }}>
          <span style={{ width: "62%" }} />
        </div>
      </Row>
      <Row name="Divider">
        <div className="kit-divided" style={{ flex: 1, height: 8 }} />
      </Row>
    </section>
  </Theme>,
);
