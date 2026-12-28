/**
 * Dev-only lab for the mirror (ADR 0040): `npm run dev`, then open
 * http://127.0.0.1:8000/dev/mirror.html?gear=gladiator. The real window over
 * a fixture kit, on the Outfit tab; `?hide=head,waist` hides slots and
 * `?male` shows the male. Not part of the production build.
 */
import "../src/app/fonts";
import { Theme } from "@radix-ui/themes";
import "@radix-ui/themes/styles.css";
import { useEffect } from "react";
import { createRoot } from "react-dom/client";
import { parseHiddenArmor } from "../src/domain/armor";
import type { Kit } from "../src/domain/appearance";
import { Customizer } from "../src/features/customizer/Customizer";
import { appearance, characterKits, customizerVisible } from "../src/state/appearance";
import "../src/styles/global.css";
import { TooltipProvider } from "../src/ui/Tooltip";

const query = new URLSearchParams(location.search);
const body = query.has("male") ? "male" : "female";
const kit: Kit = {
  id: `meshy-human-${body}`,
  ancestry: "human",
  body,
  path: "characters/kits/fixture.glb",
  sole: 0,
  top: 1.8,
  license: "",
  regions: [],
  groups: {},
  materials: {},
  morph: null,
  eyes: "blue",
};
characterKits.set([kit]);
appearance.set({
  ...appearance.get(),
  body,
  hiddenArmor: parseHiddenArmor(query.get("hide")?.split(",")),
});
customizerVisible.set(true);

function Lab() {
  useEffect(() => {
    document.querySelector<HTMLElement>('[role="tab"]:nth-child(3)')?.click();
  }, []);
  return <Customizer />;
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
    <TooltipProvider>
      <Lab />
    </TooltipProvider>
  </Theme>,
);
