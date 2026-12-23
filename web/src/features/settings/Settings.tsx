import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { matches } from "../../domain/search";
import { SearchField } from "../../ui/SearchField";
import { SettingSearch } from "./controls";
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
  /** `query` is the search the section is shown for, if any. */
  render: (query: string) => ReactNode;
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
        render: (query) => <BindingsEditor query={query} />,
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

/** The settings that a search finds, in every section, under their
 * sections' names. A section none of whose settings show is hidden by the
 * stylesheet. */
function Found({ query, open }: { query: string; open: (section: string) => void }) {
  const list = useRef<HTMLDivElement>(null);
  const [none, setNone] = useState(false);
  useLayoutEffect(() => {
    setNone(!list.current?.querySelector(".setting-row, .binding-row"));
  }, [query]);
  return (
    <div className="settings-found" ref={list}>
      {none && (
        <p className="search-nothing" role="status">
          No setting matches “{query}”.
        </p>
      )}
      {SECTIONS.map((section) => {
        const all = matches(query, section.label);
        return (
          <section key={section.id} aria-label={section.label}>
            <button type="button" className="settings-found-title" onClick={() => open(section.id)}>
              {section.label}
            </button>
            <SettingSearch.Provider value={all ? "" : query}>
              {section.render(all ? "" : query)}
            </SettingSearch.Provider>
          </section>
        );
      })}
    </div>
  );
}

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
  const [search, setSearch] = useState("");
  const query = search.trim();
  const section = SECTIONS.find((s) => s.id === id) ?? SECTIONS[0];
  const choose = (next: string) => {
    lastSection = next;
    setId(next);
    setSearch("");
  };
  return (
    <div className="settings">
      <nav className="settings-nav" aria-label="Settings sections">
        <SearchField
          label="Search settings"
          placeholder="Search"
          value={search}
          onChange={setSearch}
        />
        {GROUPS.map((group) => (
          <div key={group.title} className="settings-nav-group">
            {group.sections.length > 1 && <h3>{group.title}</h3>}
            <div className="settings-nav-list">
              {group.sections.map((s) => (
                <button
                  key={s.id}
                  type="button"
                  id={`settings-tab-${s.id}`}
                  aria-current={!query && s.id === section.id ? "true" : undefined}
                  aria-controls="settings-panel"
                  className="settings-tab kit-pick"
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
          <h3 id="settings-heading">{query ? "Search results" : section.label}</h3>
          <p>{query ? "Choose a section's name to open it." : section.description}</p>
        </header>
        <div className="settings-scroll" key={query ? "found" : section.id}>
          {query ? <Found query={query} open={choose} /> : section.render("")}
        </div>
      </section>
    </div>
  );
}
