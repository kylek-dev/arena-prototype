import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { defaultAppearance } from "../../web/src/domain/appearance";
import { Customizer } from "../../web/src/features/customizer/Customizer";
import { GameMenu } from "../../web/src/features/menu/GameMenu";
import { useStation } from "../../web/src/runtime/stations";
import { TooltipProvider } from "../../web/src/ui/Tooltip";
import {
  APPEARANCE_KEY,
  appearance,
  characterKits,
  customizerVisible,
  ownLookLive,
  preview,
  loadAppearance,
  readAppearance,
  readPreview,
  initialPreview,
  PREVIEW_PITCH_LIMIT,
  PREVIEW_LEVEL_PITCH,
  remoteAppearances,
} from "../../web/src/state/appearance";
import { blocksGameplay, engine, setPanel } from "../../web/src/state/session";
import { finishedKit, humanKit } from "../domain/kit-fixture";
import { snapshot } from "./fixtures";

beforeEach(() => {
  localStorage.clear();
  characterKits.set([humanKit(), humanKit("male")]);
  appearance.set({ ...defaultAppearance });
  customizerVisible.set(false);
  preview.set(initialPreview());
  setPanel(null);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  remoteAppearances.set(null);
  ownLookLive.set(false);
});

const open = () => {
  customizerVisible.set(true);
  return render(<Customizer />, { wrapper: TooltipProvider });
};

it("opens at the mirror in the hub and closes with Done", () => {
  engine.set({
    ...snapshot(),
    hub: true,
    station: { near: "mirror", within: ["mirror"], hovered: null },
  });
  render(<Customizer />, { wrapper: TooltipProvider });
  act(() => void useStation("mirror"));
  const panel = screen.getByRole("complementary", { name: "Appearance" });
  expect(within(panel).queryByRole("button", { name: "Enter the arena" })).toBeNull();
  expect(blocksGameplay()).toBe(true);
  expect(readPreview()).toEqual([1, 0, 0, PREVIEW_LEVEL_PITCH]);
  fireEvent.click(screen.getByRole("button", { name: "Face" }));
  fireEvent.click(screen.getByRole("button", { name: "Turn right" }));
  expect(readPreview()[2]).toBe(1);
  expect(readPreview()[1]).toBeCloseTo(Math.PI / 4);
  fireEvent.click(screen.getByRole("button", { name: "Done" }));
  expect(customizerVisible.get()).toBe(false);
  expect(blocksGameplay()).toBe(false);
  expect(readPreview()[0]).toBe(0);
});

it("the menu offers no character screen without installed kits", () => {
  characterKits.set([]);
  setPanel("menu");
  render(<GameMenu />);
  expect(screen.queryByRole("button", { name: "Customize character" })).toBeNull();
});

it("lists the default (male) body first whatever order the kits ship in", () => {
  // The build lists kit folders by name, so the female kit comes first.
  const male = finishedKit();
  characterKits.set([{ ...male, id: "meshy-human-female", body: "female" }, male]);
  open();
  const bodies = within(screen.getByRole("radiogroup", { name: "Body type" })).getAllByRole(
    "radio",
  );
  expect(bodies.map((b) => b.textContent)).toEqual(["Male", "Female"]);
});

it("shows player-facing names and updates the saved look and engine spec", () => {
  customizerVisible.set(true);
  render(<Customizer />);
  const [first] = readAppearance() as [number, string];
  fireEvent.click(
    within(screen.getByRole("radiogroup", { name: "Body type" })).getByRole("radio", {
      name: "Male",
    }),
  );
  const [second, json] = readAppearance() as [number, string];
  expect(second).toBeGreaterThan(first);
  expect(JSON.parse(json).kit.path).toBe("characters/kits/human-male.glb");
  expect(readAppearance()[0]).toBe(second);

  fireEvent.click(screen.getByRole("tab", { name: "Head" }));
  const hair = screen.getByRole("radiogroup", { name: "Hairstyle" });
  expect(within(hair).queryByText(/Hair_/)).toBeNull();
  fireEvent.click(within(hair).getByRole("radio", { name: "Long" }));
  fireEvent.click(screen.getByRole("radio", { name: "Black" }));
  fireEvent.click(
    within(screen.getByRole("radiogroup", { name: "Eyes" })).getByRole("radio", { name: "Blue" }),
  );
  expect(appearance.get()).toMatchObject({
    groups: expect.objectContaining({ hair: "Hair_Long" }),
    hairColor: "black",
    eyes: "blue",
  });

  fireEvent.click(screen.getByRole("tab", { name: "Outfit" }));
  fireEvent.click(screen.getByRole("button", { name: "Unequip all" }));
  const parts = JSON.parse((readAppearance() as [number, string])[1]).parts as [string, boolean][];
  expect(parts.filter(([, shown]) => shown).map(([n]) => n)).toContain("Body_Torso");
  fireEvent.click(screen.getByRole("button", { name: "Ranger set" }));
  expect(appearance.get().groups).toMatchObject({
    torso: "Ranger",
    legs: "Ranger",
    head: "none",
  });
  fireEvent.click(screen.getByRole("button", { name: "Reset" }));
  expect(appearance.get()).toEqual(defaultAppearance);
});

it("finished kits choose a face, an eye colour and a separate facial hair colour", () => {
  characterKits.set([finishedKit()]);
  appearance.set({ ...defaultAppearance, ancestry: "human", body: "male" });
  customizerVisible.set(true);
  render(<Customizer />);
  fireEvent.click(screen.getByRole("tab", { name: "Head" }));
  const choose = (group: string, name: string) =>
    fireEvent.click(
      within(screen.getByRole("radiogroup", { name: group })).getByRole("radio", { name }),
    );
  choose("Face", "Broad");
  choose("Eye color", "Green");
  // The beard follows the hair colour until it has been given its own.
  choose("Hair color", "Black");
  expect(appearance.get()).toMatchObject({
    hairColor: "black",
    facialHairColor: "black",
    eyes: "green",
    groups: expect.objectContaining({ face: "broad" }),
  });
  expect(appearance.get().browColor).toBe("black");
  choose("Facial hair color", "Ginger");
  choose("Eyebrow color", "Dark brown");
  choose("Hair color", "Blonde");
  expect(appearance.get()).toMatchObject({
    hairColor: "blonde",
    facialHairColor: "ginger",
    browColor: "dark-brown",
  });
  // A colour retired since it was saved shows as the nearest, still saved as it was.
  act(() => appearance.set({ ...appearance.get(), hairColor: "crimson", eyes: "violet" }));
  const checked = (group: string) =>
    within(screen.getByRole("radiogroup", { name: group })).getByRole("radio", { checked: true });
  expect(checked("Hair color").getAttribute("aria-label")).toBe("Auburn");
  expect(checked("Eye color").getAttribute("aria-label")).toBe("Blue");
  const spec = JSON.parse((readAppearance() as [number, string])[1]);
  expect(spec.morphs).toEqual([
    { node: "Body_Head", weights: [1, 0] },
    { node: "Brows_Natural", weights: [1, 0] },
    { node: "Hair_SweptBack", weights: [1, 0] },
  ]);
  // Eye color is a tint on these kits, not a texture list.
  expect(screen.queryByRole("radiogroup", { name: "Eyes" })).toBeNull();
});

it("shapes the body with a muscle slider only where the kit has the muscle", () => {
  const male = finishedKit();
  const female = {
    ...male,
    id: "meshy-human-female",
    body: "female",
    build: { label: "Muscle", nodes: { Body_Chest: 0 } },
  };
  characterKits.set([male, female]);
  open();
  expect(screen.queryByRole("slider")).toBeNull();
  fireEvent.click(screen.getByRole("radio", { name: "Female" }));
  const slider = screen.getByRole("slider", { name: "Muscle" }) as HTMLInputElement;
  expect([slider.min, slider.max, slider.step, slider.value]).toEqual(["0", "100", "1", "0"]);
  const spec = () => JSON.parse((readAppearance() as [number, string])[1]);
  expect(spec().shapes).toEqual([{ node: "Body_Chest", target: 0, weight: 0 }]);
  // Each step of a drag reaches the engine and the saved look; the number shows beside the name.
  for (const value of ["20", "65"]) fireEvent.change(slider, { target: { value } });
  expect(spec().shapes[0].weight).toBe(0.65);
  expect(JSON.parse(localStorage.getItem(APPEARANCE_KEY) ?? "").muscle).toBe(65);
  expect(within(slider.parentElement as HTMLElement).getByText("65")).toBeTruthy();
  // Another body keeps the value but not the shape.
  fireEvent.click(screen.getByRole("radio", { name: "Male" }));
  expect(screen.queryByRole("slider")).toBeNull();
  expect(spec().shapes).toEqual([]);
  expect(appearance.get().muscle).toBe(65);
});

it("hides the facial hair picker on a body without beards", () => {
  const male = finishedKit();
  const { Beard_Full: _beard, ...materials } = male.materials;
  characterKits.set([
    {
      ...male,
      id: "meshy-human-female",
      body: "female",
      groups: {
        ...male.groups,
        beard: [{ id: "none", label: "None", nodes: [] }],
      },
      materials,
    },
  ]);
  appearance.set({ ...defaultAppearance, ancestry: "human", body: "female" });
  customizerVisible.set(true);
  render(<Customizer />);
  fireEvent.click(screen.getByRole("tab", { name: "Head" }));
  expect(screen.getByRole("radiogroup", { name: "Hairstyle" })).toBeTruthy();
  expect(screen.queryByRole("radiogroup", { name: "Facial hair" })).toBeNull();
  expect(screen.queryByRole("radiogroup", { name: "Facial hair color" })).toBeNull();
});

it("offers the undead ancestry with complexions and eye glows instead of skin tones and eye colours", () => {
  const human = finishedKit();
  const { Eye_Iris: _iris, ...humanMaterials } = human.materials;
  const variants = (prefix: string, ids: string[]) =>
    ids.map((id, i) => ({
      id,
      label: id[0].toUpperCase() + id.slice(1),
      texture: i ? `characters/kits/textures/${prefix}-${id}.jpg` : null,
    }));
  const undead = {
    ...human,
    id: "meshy-undead-male",
    ancestry: "undead",
    materials: {
      ...humanMaterials,
      Skin: { variants: variants("skin", ["grave", "ashen"]) },
      Skin_Head: {
        follows: "Skin",
        variants: variants("head", ["grave", "ashen"]),
      },
      Eyes: { variants: variants("eyes", ["grave", "ember"]) },
      Brows_Natural: { tint: "hair" as const },
    },
    eyes: "grave",
  };
  characterKits.set([human, undead]);
  appearance.set({ ...defaultAppearance, ancestry: "human" });
  open();
  fireEvent.click(screen.getByRole("radio", { name: "Undead" }));
  expect(appearance.get().ancestry).toBe("undead");
  expect(screen.queryByRole("radiogroup", { name: "Skin tone" })).toBeNull();
  fireEvent.click(
    within(screen.getByRole("radiogroup", { name: "Complexion" })).getByRole("radio", {
      name: "Ashen",
    }),
  );
  expect(appearance.get().variants.Skin).toBe("ashen");
  fireEvent.click(screen.getByRole("tab", { name: "Head" }));
  expect(screen.queryByRole("radiogroup", { name: "Eye color" })).toBeNull();
  // Their hair keeps its own shades, brows with it.
  expect(screen.queryByRole("radiogroup", { name: "Eyebrow color" })).toBeNull();
  const hair = within(screen.getByRole("radiogroup", { name: "Hair color" }));
  expect(hair.getByRole("radio", { name: "Crimson" })).toBeTruthy();
  expect(hair.queryByRole("radio", { name: "Light brown" })).toBeNull();
  fireEvent.click(
    within(screen.getByRole("radiogroup", { name: "Eye glow" })).getByRole("radio", {
      name: "Ember",
    }),
  );
  expect(appearance.get().eyes).toBe("ember");
  expect(screen.getByRole("radiogroup", { name: "Hairstyle" })).toBeTruthy();
});

it("dragging the preview turns the character without selecting text", () => {
  open();
  const stage = screen.getByText(/Drag to turn/).parentElement as HTMLElement;
  // fireEvent returns false when the handler prevented the default (text selection, native drag).
  expect(fireEvent.pointerDown(stage, { clientX: 100, pointerId: 1 })).toBe(false);
  // The same way round as the ordinary camera: right is a smaller yaw.
  fireEvent.pointerMove(stage, { clientX: 150, pointerId: 1 });
  expect(preview.get().yaw).toBeCloseTo(-0.5);
  fireEvent.pointerUp(stage, { pointerId: 1 });
  fireEvent.pointerMove(stage, { clientX: 300, pointerId: 1 });
  expect(preview.get().yaw).toBeCloseTo(-0.5);
  // Dragging down tilts the camera to look down, as the ordinary orbit does;
  // it stops at the same limit.
  fireEvent.pointerDown(stage, { clientX: 300, clientY: 100, pointerId: 2 });
  fireEvent.pointerMove(stage, { clientX: 300, clientY: 200, pointerId: 2 });
  expect(preview.get().yaw).toBeCloseTo(-0.5);
  expect(preview.get().pitch).toBeCloseTo(PREVIEW_LEVEL_PITCH + 0.4);
  expect(readPreview()[3]).toBeCloseTo(PREVIEW_LEVEL_PITCH + 0.4);
  fireEvent.pointerMove(stage, { clientX: 300, clientY: 5000, pointerId: 2 });
  expect(preview.get().pitch).toBe(PREVIEW_PITCH_LIMIT);
  fireEvent.pointerMove(stage, { clientX: 300, clientY: -5000, pointerId: 2 });
  expect(preview.get().pitch).toBe(-PREVIEW_PITCH_LIMIT);
  fireEvent.pointerUp(stage, { pointerId: 2 });
  // The view buttons keep their normal clicks.
  expect(fireEvent.pointerDown(screen.getByRole("button", { name: "Face" }))).toBe(true);
});

it("in a hub world the player's own fighter takes a body change at once, a match keeps the relayed look", () => {
  // A hub world's relay (ADR 0057): the player (local actor 0) as the
  // server last heard them, and someone else.
  const male = { ...defaultAppearance, body: "male" };
  appearance.set(male);
  remoteAppearances.set([male, male]);
  ownLookLive.set(true);
  customizerVisible.set(true);
  render(<Customizer />);
  const kits = () =>
    (
      JSON.parse((readAppearance() as [number, string])[1]).specs as {
        kit: { path: string };
      }[]
    ).map((spec) => spec.kit.path);
  expect(kits()).toEqual(["characters/kits/human-male.glb", "characters/kits/human-male.glb"]);
  fireEvent.click(
    within(screen.getByRole("radiogroup", { name: "Body type" })).getByRole("radio", {
      name: "Female",
    }),
  );
  // No reload and no round trip: the next frame shows the new body; the
  // other player stays as relayed.
  expect(kits()).toEqual(["characters/kits/human-female.glb", "characters/kits/human-male.glb"]);
  // A match shows the look the seat locked on joining.
  ownLookLive.set(false);
  expect(kits()).toEqual(["characters/kits/human-male.glb", "characters/kits/human-male.glb"]);
});

it("hides and shows armor by slot, keeps it through Randomize, and tells the engine", () => {
  history.replaceState(null, "", "/?gear=gladiator");
  characterKits.set([finishedKit()]);
  appearance.set({ ...defaultAppearance, ancestry: "human", body: "male" });
  customizerVisible.set(true);
  render(<Customizer />);
  fireEvent.click(screen.getByRole("tab", { name: "Outfit" }));
  // The head is chosen first; another socket shows its piece in its place.
  expect(screen.getByRole("heading", { name: "Pitwarden Helm" })).toBeTruthy();
  const sent = () => JSON.parse((readAppearance() as [number, string])[1]).hidden_gear;
  fireEvent.click(screen.getByRole("button", { name: "Hide" }));
  fireEvent.click(screen.getByRole("button", { name: "Hide waist" }));
  fireEvent.click(screen.getByRole("button", { name: "Waist: Pitwarden War Belt" }));
  expect(screen.getByRole("heading", { name: "Pitwarden War Belt" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Show" })).toBeTruthy();
  expect(sent()).toEqual(["head", "waist"]);
  expect(loadAppearance(localStorage).hiddenArmor).toEqual(["head", "waist"]);
  fireEvent.click(screen.getByRole("button", { name: "Randomize" }));
  expect(sent()).toEqual(["head", "waist"]);
  fireEvent.click(screen.getByRole("button", { name: "Show all" }));
  expect(sent()).toEqual([]);
  fireEvent.click(screen.getByRole("button", { name: "Hide all" }));
  expect(sent()).toHaveLength(9);
  history.replaceState(null, "", "/");
});
