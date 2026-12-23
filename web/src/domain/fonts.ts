/** The pairs of fonts the interface can wear: titles, then text. The
 * stylesheet (styles/base.css) names each by its id in `data-font`. */
export const FONTS = [
  { id: "marcellus", label: "Marcellus and Alegreya" },
  { id: "cinzel", label: "Cinzel and Alegreya Sans" },
  { id: "metamorphous", label: "Metamorphous and Spectral" },
  { id: "inter", label: "Inter · plain" },
] as const;
export type Font = (typeof FONTS)[number]["id"];
export const DEFAULT_FONT: Font = "marcellus";
