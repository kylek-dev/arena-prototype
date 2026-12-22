import { useState, type ReactNode } from "react";
import { settingsReturn } from "../../state/layout-return";
import { BindingsEditor } from "../keybindings/BindingsEditor";
import { LayoutSettings } from "../layout-editor/LayoutSettings";
import { BarSettings } from "./BarSettings";
import { ProfileSettings } from "./ProfileSettings";
import { GraphicsSettings } from "./GraphicsSettings";
import { SoundSettings } from "./SoundSettings";
import { WeaponSettings } from "./WeaponSettings";
import { NameplateSettings } from "./NameplateSettings";
import { InterfaceSettings } from "./InterfaceSettings";

type Section = {
  id: string;
  label: string;
  description: string;
  render: () => ReactNode;
};

/** The settings window's sections, in the order and groups of its list. */
const GROUPS: { title: string; sections: Section[] }[] = [
  {
    title: "Interface",
    sections: [
      {
        id: "interface",
        label: "General",
        description: "How the whole interface looks and what it shows.",
        render: () => <InterfaceSettings />,
      },
      {
        id: "nameplates",
        label: "Nameplates",
        description: "The bars that float over other characters.",
        render: () => <NameplateSettings />,
      },
      {
        id: "bars",
        label: "Action bars",
        description: "Your spell bars, their slots and how casting feels.",
        render: () => <BarSettings />,
      },
      {
        id: "layout",
        label: "Layout",
        description: "Where every frame and bar sits on screen.",
        render: () => <LayoutSettings />,
      },
    ],
  },
  {
    title: "Controls",
    sections: [
      {
        id: "bindings",
        label: "Keybindings",
        description: "Two keys for every action. Click a key to change it.",
        render: () => <BindingsEditor />,
      },
    ],
  },
  {
    title: "Game",
    sections: [
      {
        id: "graphics",
        label: "Graphics",
        description: "Rendering quality. Saved on this device.",
        render: () => <GraphicsSettings />,
      },
      {
        id: "sound",
        label: "Sound",
        description: "How loud the game is. Saved on this device.",
        render: () => <SoundSettings />,
      },
      {
        id: "weapons",
        label: "Weapons",
        description: "Your character's cosmetic back weapon. Saved on this device.",
        render: () => <WeaponSettings />,
      },
    ],
  },
  {
    title: "Profiles",
    sections: [
      {
        id: "profiles",
        label: "Profiles",
        description: "Interface profiles saved in this browser.",
        render: () => <ProfileSettings />,
      },
    ],
  },
];
const SECTIONS = GROUPS.flatMap((g) => g.sections);

/** The section shown when the window opens again: the last one used. */
let lastSection = "interface";

/**
 * The settings window: a list of sections on the left, grouped, and the
 * chosen section on the right. Only the section's own body scrolls, inside
 * the window's frame.
 */
export function Settings() {
  const [id, setId] = useState(() => {
    // Back from the layout editor: the section it was opened from.
    const back = settingsReturn.get();
    if (back !== null) {
      settingsReturn.set(null);
      lastSection = back;
    }
    return lastSection;
  });
  const section = SECTIONS.find((s) => s.id === id) ?? SECTIONS[0];
  const choose = (next: string) => {
    lastSection = next;
    setId(next);
  };
  return (
    <div className="settings">
      <nav className="settings-nav" aria-label="Settings sections">
        {GROUPS.map((group) => (
          <div key={group.title} className="settings-nav-group">
            {group.sections.length > 1 && <h3>{group.title}</h3>}
            <div className="settings-nav-list">
              {group.sections.map((s) => (
                <button
                  key={s.id}
                  type="button"
                  id={`settings-tab-${s.id}`}
                  aria-current={s.id === section.id ? "true" : undefined}
                  aria-controls="settings-panel"
                  className="settings-tab"
                  onClick={() => choose(s.id)}
                >
                  {s.label}
                </button>
              ))}
            </div>
          </div>
        ))}
      </nav>
      <section className="settings-panel" id="settings-panel" aria-labelledby="settings-heading">
        <header className="settings-panel-heading">
          <h3 id="settings-heading">{section.label}</h3>
          <p>{section.description}</p>
        </header>
        <div className="settings-scroll" key={section.id}>
          {section.render()}
        </div>
      </section>
    </div>
  );
}
