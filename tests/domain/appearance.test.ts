import { describe, expect, it } from "vitest";
import {
  chosen,
  defaultAppearance,
  eyeColors,
  graveHairColors,
  hairColors,
  hairSet,
  eyeSet,
  muscleTargets,
  skinSet,
  skinTones,
  srgb,
  swatchOf,
  parseAppearance,
  parseKits,
  parseNetworkAppearances,
  practiceAppearances,
  randomAppearance,
  renderSpec,
  resolveRosterSpecs,
  selectKit,
  type Appearance,
  tintsEyes,
  tintsSkin,
  type Kit,
} from "../../web/src/domain/appearance";

import femaleManifest from "../../assets/characters/kits/meshy-human-female/kit.json";
import maleManifest from "../../assets/characters/kits/meshy-human-male/kit.json";
import undeadFemaleManifest from "../../assets/characters/kits/meshy-undead-female/kit.json";
import undeadMaleManifest from "../../assets/characters/kits/meshy-undead-male/kit.json";
import { finishedKit, humanKit } from "./kit-fixture";

const none = { id: "none", label: "None", nodes: [], covers: [] };
const elf: Kit = {
  ...humanKit(),
  id: "elf-female",
  ancestry: "elf",
  path: "characters/kits/elf-female.glb",
  regions: ["Body_Full"],
  groups: {
    hair: [none, { id: "Race_Hair", label: "Locks", nodes: ["Race_Hair"] }],
  },
  morph: "Body_Full",
  eyes: "elf",
};
// The look of the Quaternius kits, the default before the finished kit (ADR 0053) became the only one.
const quaterniusLook: Appearance = {
  ...defaultAppearance,
  body: "female",
  groups: {
    ...defaultAppearance.groups,
    hair: "Hair_Buns",
    brows: "Eyebrows_Female",
  },
};
const visible = (spec: ReturnType<typeof renderSpec>) =>
  spec.parts.filter(([, shown]) => shown).map(([node]) => node);

// What every body's hair tints were before ADR 0181, computed from the palette and
// atlas of that time: the undead's stay these.
const graveTints: Record<string, number[]> = {
  black: [0.1, 0.09, 0.08],
  "dark-brown": [0.26, 0.17, 0.11],
  brown: [0.45, 0.3, 0.18],
  chestnut: [0.56, 0.28, 0.14],
  auburn: [0.66, 0.25, 0.12],
  ginger: [0.9, 0.45, 0.18],
  strawberry: [0.98, 0.66, 0.46],
  blonde: [0.98, 0.82, 0.5],
  platinum: [1.08, 1.04, 0.92],
  grey: [0.68, 0.68, 0.68],
  white: [1.18, 1.18, 1.18],
  crimson: [0.98, 0.29, 0.35],
  violet: [0.7, 0.4, 1.12],
  azure: [0.34, 0.7, 1.14],
  emerald: [0.32, 0.82, 0.55],
};

/** A body with the muscle (ADR 0181): the head's target follows its presets, fold and expression. */
const strongKit = (): Kit => ({
  ...finishedKit(),
  id: "meshy-human-female",
  body: "female",
  earFold: { node: "Body_Head", target: 2 },
  build: { label: "Muscle", nodes: { Body_Chest: 0, Body_Head: 9 } },
});

describe("character appearance", () => {
  it("default look shows the dressed body and hides covered skin", () => {
    const spec = renderSpec(humanKit(), quaterniusLook);
    expect(spec.kit).toEqual({
      id: "human-female",
      path: "characters/kits/human-female.glb",
      sole: -0.008,
      top: 1.78,
      ancestry: "human",
      body: "female",
    });
    expect(visible(spec)).toEqual(
      [
        "Body_Head",
        "Eyebrows_Female",
        "Hair_Buns",
        "Ranger_Belt_1",
        "Ranger_Body",
        "Ranger_Feet",
        "Ranger_Legs",
      ].sort(),
    );
    // Every node the kit can show is listed, so stale choices are hidden.
    expect(spec.parts.map(([node]) => node)).toContain("Hair_Beard");
    expect(spec.parts.map(([node]) => node)).toContain("Body_Torso");
  });

  it("removing pieces reveals exactly the regions they covered", () => {
    const look: Appearance = {
      ...quaterniusLook,
      groups: { ...quaterniusLook.groups, torso: "none", feet: "none" },
    };
    const shown = visible(renderSpec(humanKit(), look));
    expect(shown).toContain("Body_Torso");
    expect(shown).toContain("Body_Feet");
    expect(shown).not.toContain("Body_Thighs");
  });

  it("a hood hides every hairstyle but keeps brows and beard", () => {
    const look: Appearance = {
      ...quaterniusLook,
      groups: { ...quaterniusLook.groups, head: "Ranger", beard: "Hair_Beard" },
    };
    const shown = visible(renderSpec(humanKit(), look));
    expect(shown).toContain("Ranger_Hood");
    expect(shown).not.toContain("Hair_Buns");
    expect(shown).toContain("Hair_Beard");
    expect(shown).toContain("Eyebrows_Female");
  });

  it("tints and texture variants resolve per material slot", () => {
    const look: Appearance = {
      ...quaterniusLook,
      skinTone: "deep",
      hairColor: "black",
      eyes: "blue",
      variants: { Skin: "light" },
    };
    const materials = Object.fromEntries(
      renderSpec(humanKit(), look).materials.map((m) => [m.name, m]),
    );
    expect(materials.Skin.tint).toEqual(skinTones.find((c) => c.id === "deep")?.rgb);
    expect(materials.Skin.texture).toBe("characters/kits/textures/skin-light.png");
    expect(materials.Hair_2.tint).toEqual(hairColors.find((c) => c.id === "black")?.rgb);
    expect(materials.Eyes.texture).toBe("characters/kits/textures/eye-blue.png");
    expect(materials.Ranger).toEqual({
      name: "Ranger",
      tint: [1, 1, 1],
      texture: null,
    });
    // Unknown ids fall back rather than breaking the look.
    const odd = renderSpec(humanKit(), {
      ...look,
      skinTone: "x",
      eyes: "x",
    }).materials;
    expect(odd.find((m) => m.name === "Skin")?.tint).toEqual(
      skinTones.find((c) => c.id === "natural")?.rgb,
    );
    expect(odd.find((m) => m.name === "Eyes")?.texture).toContain("eye-brown");
  });

  it("finished kits tint eyes and facial hair, set face morphs and mask their own regions", () => {
    const kit = finishedKit();
    const look: Appearance = {
      ...quaterniusLook,
      ancestry: "human",
      body: "male",
      hairColor: "black",
      facialHairColor: "ginger",
      browColor: "dark-blonde",
      eyes: "green",
      groups: {
        face: "lean",
        beard: "Beard_Full",
        gloves: "Gladiator",
        pants: "Gladiator",
      },
    };
    const spec = renderSpec(kit, look);
    const tint = (name: string) => spec.materials.find((m) => m.name === name)?.tint;
    expect(tint("Eye_Iris")).toEqual(eyeColors.find((c) => c.id === "green")?.rgb);
    expect(tint("Hair_SweptBack")).toEqual(hairColors.find((c) => c.id === "black")?.rgb);
    expect(tint("Brows_Natural")).toEqual(hairColors.find((c) => c.id === "dark-blonde")?.rgb);
    expect(tint("Beard_Full")).toEqual(hairColors.find((c) => c.id === "ginger")?.rgb);
    // Every morph node gets the preset's weights, bounded to 0..1.
    expect(spec.morphs).toEqual([
      { node: "Body_Head", weights: [0, 1] },
      { node: "Brows_Natural", weights: [0, 1] },
      { node: "Hair_SweptBack", weights: [0, 1] },
    ]);
    // The first option of a group without "none" is its default (saved Quaternius brow ids do not apply);
    // a look that names no hairstyle gets the default one.
    expect(visible(spec)).toEqual(
      [
        "Hair_SweptBack",
        "Beard_Full",
        "Body_Chest",
        "Body_Feet",
        "Body_Forearms",
        "Body_Head",
        "Brows_Natural",
        "Gladiator_Gloves",
        "Gladiator_Pants",
      ].sort(),
    );
    // An unknown eye colour falls back to the kit's own; kits without presets send no morphs.
    expect(
      renderSpec(kit, { ...look, eyes: "elf" }).materials.find((m) => m.name === "Eye_Iris")?.tint,
    ).toEqual(eyeColors.find((c) => c.id === "brown")?.rgb);
    expect(renderSpec(kit, { ...look, groups: {} }).morphs[0].weights).toEqual([0, 0]);
    expect(renderSpec(humanKit(), quaterniusLook).morphs).toEqual([]);
    for (let seed = 0; seed < 12; seed += 1) {
      const random = randomAppearance([kit], () => ((seed * 37 + 11) % 97) / 97);
      expect(eyeColors.map((c) => c.id)).toContain(random.eyes);
      expect(random.facialHairColor).toBe(random.hairColor);
      expect(random.browColor).toBe(random.hairColor);
      expect(random.muscle).toBe(0);
    }
  });

  it("the default look is the finished human male with swept-back hair", () => {
    const kits = [finishedKit()];
    expect(selectKit(kits, defaultAppearance)?.id).toBe("meshy-human-male");
    // Looks saved for the retired Quaternius kits still resolve to it.
    expect(selectKit(kits, quaterniusLook)?.id).toBe("meshy-human-male");
    expect(selectKit(kits, { ...defaultAppearance, ancestry: "meshy" })?.id).toBe(
      "meshy-human-male",
    );
    const shown = visible(renderSpec(finishedKit(), defaultAppearance));
    expect(shown).toContain("Hair_SweptBack");
    expect(shown).toContain("Brows_Natural");
    expect(visible(renderSpec(finishedKit(), quaterniusLook))).not.toContain("Hair_Buns");
  });

  it("finished kits show the chosen hairstyle tinted by hair colour and hide it under a helmet", () => {
    const kit = finishedKit();
    kit.groups.head = [none, { id: "Helm", label: "Helm", nodes: ["Helm"], covers: [] }];
    const look: Appearance = {
      ...quaterniusLook,
      ancestry: "human",
      body: "male",
      hairColor: "blonde",
      facialHairColor: "black",
      groups: { hair: "Hair_SweptBack" },
    };
    const spec = renderSpec(kit, look);
    expect(visible(spec)).toContain("Hair_SweptBack");
    expect(spec.materials.find((m) => m.name === "Hair_SweptBack")?.tint).toEqual(
      hairColors.find((c) => c.id === "blonde")?.rgb,
    );
    const bald = renderSpec(kit, { ...look, groups: { hair: "none" } });
    expect(visible(bald)).not.toContain("Hair_SweptBack");
    const helmed = visible(renderSpec(kit, { ...look, groups: { ...look.groups, head: "Helm" } }));
    expect(helmed).toContain("Helm");
    expect(helmed).not.toContain("Hair_SweptBack");
  });

  it("a look with a retired hairstyle gets the one that replaced it, not a bald head", () => {
    const kits = parseKits([maleManifest, femaleManifest]);
    const look: Appearance = { ...defaultAppearance, body: "female" };
    const her = selectKit(kits, look);
    if (!her) throw new Error("no female kit");
    const worn = (hair: string) => chosen(her, { ...look, groups: { hair } }, "hair")?.id;
    for (const style of ["Braid", "Bob", "Pixie", "Bun", "Ponytail", "Crown", "LongLoose"]) {
      const now = worn(`Hair_${style}`);
      expect(her.groups.hair.find((o) => o.id === now)?.replaces).toContain(`Hair_${style}`);
    }
    expect(worn("Hair_Mohawk")).toBe("Hair_Mohawk");
    expect(worn("none")).toBe("none");
  });

  it("the shipped finished kits offer a human male and a human female with her own hairstyles", () => {
    // The manifests ship as written; the engine scales each to its race and sex's height.
    const kits = parseKits([maleManifest, femaleManifest]);
    expect(kits.map((k) => k.id)).toEqual(["meshy-human-male", "meshy-human-female"]);
    expect(selectKit(kits, defaultAppearance)?.id).toBe("meshy-human-male");
    const her = selectKit(kits, { ...defaultAppearance, body: "female" });
    expect(her?.id).toBe("meshy-human-female");
    if (!her) return;
    // The default look's hairstyle is the male's: she gets her own first style, not a bald head,
    // and keeps "None" when it is chosen. The male keeps his swept-back default.
    const first = her.groups.hair.find((o) => o.id !== "none");
    const female = { ...defaultAppearance, body: "female" };
    expect(first).toBeDefined();
    expect(visible(renderSpec(her, female))).toEqual(expect.arrayContaining(first?.nodes ?? []));
    expect(selectKit(kits, defaultAppearance)?.groups.hair.map((o) => o.id)).toContain(
      "Hair_SweptBack",
    );
    expect(visible(renderSpec(kits[0], defaultAppearance))).toContain("Hair_SweptBack");
    const bald = renderSpec(her, {
      ...female,
      groups: { ...female.groups, hair: "none" },
    });
    for (const style of her.groups.hair)
      for (const node of style.nodes) expect(visible(bald)).not.toContain(node);
    // She has no beards (the user's choice), so the customizer hides that picker.
    expect((her.groups.beard ?? []).every((o) => o.id === "none")).toBe(true);
    const styles = her.groups.hair.filter((o) => o.id !== "none");
    expect(styles.length).toBeGreaterThan(1);
    for (const style of styles) {
      const look = {
        ...defaultAppearance,
        body: "female",
        hairColor: "blonde",
      };
      const spec = renderSpec(her, {
        ...look,
        groups: { ...look.groups, hair: style.id },
      });
      for (const node of style.nodes) {
        expect(visible(spec)).toContain(node);
        expect(spec.materials.find((m) => m.name === node)?.tint).toEqual(
          hairColors.find((c) => c.id === "blonde")?.rgb,
        );
      }
    }
  });

  it("the undead kits pick a complexion and an eye glow, and keep the human's hair and faces", () => {
    const manifests = [maleManifest, femaleManifest, undeadMaleManifest, undeadFemaleManifest];
    const kits = parseKits(manifests);
    for (const body of ["male", "female"]) {
      const look = { ...defaultAppearance, body, ancestry: "undead" };
      const kit = selectKit(kits, look);
      const human = selectKit(kits, { ...look, ancestry: "human" });
      expect(kit?.id).toBe(`meshy-undead-${body}`);
      if (!kit || !human) return;
      // Complexions and glows are textures, not the human's skin tones and eye colours.
      expect(tintsSkin(kit) || tintsEyes(kit)).toBe(false);
      expect(tintsSkin(human)).toBe(true);
      expect(Object.keys(kit.groups)).toEqual(Object.keys(human.groups));
      const skin = kit.materials.Skin.variants ?? [];
      expect(skin.map((v) => v.id)).toEqual(["grave", "ashen", "frost", "sallow"]);
      expect(kit.materials.Eyes.variants?.map((v) => v.id)).toEqual([
        "grave",
        "frost",
        "ember",
        "void",
      ]);
      const texture = (spec: ReturnType<typeof renderSpec>, name: string) =>
        spec.materials.find((m) => m.name === name)?.texture;
      // The first complexion and glow are the model's own; the head follows the body's choice.
      const plain = renderSpec(kit, look);
      expect(texture(plain, "Skin")).toBeNull();
      expect(texture(plain, "Skin_Head")).toBeNull();
      expect(texture(plain, "Eyes")).toBeNull();
      const frost = renderSpec(kit, {
        ...look,
        eyes: "ember",
        variants: { Skin: "frost" },
      });
      expect(texture(frost, "Skin")).toBe(
        `characters/kits/textures/meshy-undead-${body}-skin-frost.jpg`,
      );
      expect(texture(frost, "Skin_Head")).toBe(
        `characters/kits/textures/meshy-undead-${body}-skin-head-frost.jpg`,
      );
      expect(texture(frost, "Eyes")).toBe(
        `characters/kits/textures/meshy-undead-${body}-eyes-ember.png`,
      );
      // A random undead look is one the kit offers.
      const random = randomAppearance([kit], () => 0.7);
      expect(skin.some((v) => v.id === random.variants.Skin)).toBe(true);
    }
  });

  it("sets face presets that come after a node's other morph targets, and forgets retired ones", () => {
    const kit = finishedKit();
    const face = (id: string, at: number) => ({
      id,
      label: id,
      nodes: [],
      weights: [0, 1, 2].map((n) => (n === at ? 1 : 0)),
    });
    kit.groups.face = [face("chiseled", -1), face("gentle", 0), face("noble", 2)];
    kit.morphNodes = ["Body_Head", "Eyes", "Hair_SweptBack"];
    kit.faceTargets = { Body_Head: [0, 1, 4], Eyes: [2, 3, 99] };
    kit.earFold = { node: "Body_Head", target: 2 };
    kit.groups.head = [none, { id: "Helm", label: "Helm", nodes: ["Helm"], covers: [] }];
    const weights = (groups: Appearance["groups"]) =>
      Object.fromEntries(
        renderSpec(kit, { ...defaultAppearance, groups }).morphs.map((m) => [m.node, m.weights]),
      );
    expect(weights({ face: "noble", head: "none" })).toEqual({
      Body_Head: [0, 0, 0, 0, 1],
      Eyes: [0, 0, 0, 0],
      Hair_SweptBack: [0, 0, 1],
    });
    expect(weights({ face: "gentle", head: "Helm" })).toEqual({
      Body_Head: [1, 0, 1, 0, 0],
      Eyes: [0, 0, 1, 0],
      Hair_SweptBack: [1, 0, 0],
    });
    // A look saved with a face this body no longer has shows the first, as built; the male's keeps his.
    for (const id of ["broad", "lean", "rugged"])
      expect(chosen(kit, { ...defaultAppearance, groups: { face: id } }, "face")?.id).toBe(
        "chiseled",
      );
    expect(
      chosen(finishedKit(), { ...defaultAppearance, groups: { face: "lean" } }, "face")?.id,
    ).toBe("lean");
  });

  it("folds the ears flat while a head piece is worn, and only then", () => {
    const kit = finishedKit();
    kit.groups.head = [none, { id: "Helm", label: "Helm", nodes: ["Helm"], covers: [] }];
    kit.earFold = { node: "Body_Head", target: 2 };
    const look: Appearance = {
      ...defaultAppearance,
      groups: { face: "lean", head: "none" },
    };
    const weights = (groups: Appearance["groups"]) =>
      Object.fromEntries(
        renderSpec(kit, { ...look, groups }).morphs.map((m) => [m.node, m.weights]),
      );
    // The fold is the head's target after the face presets; other nodes keep the preset alone.
    expect(weights(look.groups)).toEqual({
      Body_Head: [0, 1, 0],
      Brows_Natural: [0, 1],
      Hair_SweptBack: [0, 1],
    });
    expect(weights({ ...look.groups, head: "Helm" }).Body_Head).toEqual([0, 1, 1]);
    // Without face presets the fold is still sent; a kit without a fold sends none.
    const bare = { ...kit, morphNodes: undefined };
    expect(renderSpec(bare, { ...look, groups: { head: "Helm" } }).morphs).toEqual([
      { node: "Body_Head", weights: [0, 0, 1] },
    ]);
    expect(
      renderSpec(finishedKit(), { ...look, groups: { head: "Helm" } }).morphs[0].weights,
    ).toEqual([0, 0]);
  });

  it("selects kits by ancestry and body, falling back to the human body", () => {
    const kits = [humanKit(), humanKit("male"), elf];
    expect(selectKit(kits, { ...quaterniusLook, body: "male" })?.id).toBe("human-male");
    expect(selectKit(kits, { ...quaterniusLook, ancestry: "elf" })?.id).toBe("elf-female");
    expect(selectKit(kits, { ...quaterniusLook, ancestry: "orc", body: "male" })?.id).toBe(
      "human-male",
    );
    const spec = renderSpec(elf, {
      ...quaterniusLook,
      ancestry: "elf",
      build: 0.4,
    });
    expect(spec.morph).toEqual({ node: "Body_Full", weight: 0.4 });
    // Missing groups (no outfits on races) fall back to "none"; the human female's buns, which the
    // elf kit lacks, become the elf's own first hairstyle rather than a bald head.
    expect(visible(spec)).toEqual(["Body_Full", "Race_Hair"]);
  });

  it("looks saved before facial hair had its own colour use the hair colour", () => {
    const { facialHairColor: _dropped, ...older } = {
      ...quaterniusLook,
      hairColor: "ginger",
    };
    expect(parseAppearance(older)?.facialHairColor).toBe("ginger");
    expect(parseAppearance({ ...older, facialHairColor: "white" })?.facialHairColor).toBe("white");
    expect(parseAppearance({ ...older, facialHairColor: 7 })?.facialHairColor).toBe("ginger");
  });

  it("looks saved before brows had a colour and bodies muscle keep their brows and body", () => {
    const { browColor: _brow, muscle: _muscle, ...older } = { ...defaultAppearance };
    const saved = JSON.parse(JSON.stringify({ ...older, hairColor: "ginger" }));
    expect(parseAppearance(saved)).toMatchObject({ browColor: "ginger", muscle: 0 });
    expect(parseAppearance({ ...saved, browColor: 7 })?.browColor).toBe("ginger");
    expect(parseAppearance({ ...saved, browColor: "black" })?.browColor).toBe("black");
    const tints = renderSpec(finishedKit(), parseAppearance(saved)!).materials;
    const tint = (name: string) => tints.find((m) => m.name === name)?.tint;
    expect(tint("Brows_Natural")).toEqual(tint("Hair_SweptBack"));
    // Whole and in range whatever was stored.
    for (const [stored, muscle] of [
      [35, 35],
      [35.6, 36],
      [-4, 0],
      [900, 100],
      ["80", 0],
      [null, 0],
      [Number.NaN, 0],
    ])
      expect(parseAppearance({ ...saved, muscle: stored })?.muscle).toBe(muscle);
  });

  it("muscle sets only its own morph target, and only on a body that has it", () => {
    const kit = strongKit();
    const look = { ...defaultAppearance, body: "female", muscle: 35 };
    const spec = renderSpec(kit, { ...look, groups: { face: "broad" } });
    expect(spec.shapes).toEqual([
      { node: "Body_Chest", target: 0, weight: 0.35 },
      { node: "Body_Head", target: 9, weight: 0.35 },
    ]);
    // The head's preset and fold go their own way, never as far as the muscle.
    expect(spec.morphs[0]).toEqual({ node: "Body_Head", weights: [1, 0, 0] });
    // 0 is sent too: the slider goes back to the body as built.
    expect(renderSpec(kit, { ...look, muscle: 0 }).shapes.map((s) => s.weight)).toEqual([0, 0]);
    // The male has none, and a malformed manifest entry is no muscle rather than no body.
    expect(renderSpec(finishedKit(), look).shapes).toEqual([]);
    const nodes = { A: -1, B: 0.5, C: "1", D: 256, E: 3 } as unknown as Record<string, number>;
    expect(muscleTargets({ ...kit, build: { label: "Muscle", nodes } })).toEqual([["E", 3]]);
    expect(muscleTargets({ ...kit, build: {} as Kit["build"] })).toEqual([]);
    const random = randomAppearance([kit], () => 0.5);
    expect(random.muscle).toBe(50);
  });

  it("every colour a player could have saved still shows, on the nearest regular one", () => {
    const before = {
      hair: Object.keys(graveTints),
      eyes: ["brown", "hazel", "amber", "green", "blue", "grey", "violet"],
      skin: "porcelain fair natural olive tan bronze brown deep ebony".split(" "),
    };
    const kit = finishedKit();
    for (const id of before.hair) expect(swatchOf(hairSet(kit), id), id).toBeDefined();
    for (const id of before.eyes) expect(swatchOf(eyeSet, id), id).toBeDefined();
    for (const id of before.skin) expect(swatchOf(skinSet, id), id).toBeDefined();
    expect(["olive", "honey", "ivory"].map((id) => swatchOf(skinSet, id)?.id)).toEqual([
      "tan",
      "natural",
      "natural",
    ]);
    // A saved olive reaches the character as tan, not as the fallback for an unknown id.
    const saved = parseAppearance({ ...defaultAppearance, skinTone: "olive" })!;
    expect(renderSpec(kit, saved).materials.find((m) => m.name === "Skin")?.tint).toEqual(
      skinTones.find((c) => c.id === "tan")?.rgb,
    );
    const shown = (id: string) => swatchOf(hairSet(kit), id)?.id;
    expect(["crimson", "violet", "azure", "emerald", "black"].map(shown)).toEqual([
      "auburn",
      "dark-grey",
      "grey",
      "grey",
      "black",
    ]);
    expect(swatchOf(eyeSet, "violet")?.id).toBe("blue");
    // The aliases name swatches that exist, and never hide one.
    const undead = { ...kit, ancestry: "undead" };
    for (const set of [hairSet(kit), hairSet(undead), eyeSet, skinSet])
      for (const [from, to] of Object.entries(set.aliases)) {
        expect(set.options.map((c) => c.id)).toContain(to);
        expect(set.options.map((c) => c.id)).not.toContain(from);
      }
    // Tints stay within what the engine takes.
    for (const { rgb } of [...skinTones, ...hairColors, ...eyeColors])
      for (const c of rgb) expect(c > 0 && c < 2).toBe(true);
  });

  it("keeps porcelain, fair and natural skin exactly as before ADR 0181", () => {
    // The tints commit 1eabd597 sent the engine.
    const before = { porcelain: [1.1, 1.05, 1.03], fair: [1.04, 1, 0.96], natural: [1, 1, 1] };
    expect(skinTones.slice(0, 3).map((c) => [c.id, c.rgb])).toEqual(Object.entries(before));
    expect(skinTones.map((c) => c.label)).toEqual(
      "Porcelain Fair Natural Tan Bronze Brown Mahogany Deep Ebony".split(" "),
    );
  });

  it("offers regular colours: skin from fair to deep, no neon anywhere", () => {
    const light = (id: Parameters<typeof srgb>[0]) =>
      srgb(id).reduce((sum, c, i) => sum + c * [0.299, 0.587, 0.114][i], 0);
    const chroma = (id: Parameters<typeof srgb>[0]) =>
      Math.max(...srgb(id)) - Math.min(...srgb(id));
    const tones = skinTones.map((c) => light(c.color));
    for (let i = 1; i < tones.length; i += 1) expect(tones[i]).toBeLessThan(tones[i - 1]);
    // The spread of channels every natural colour stays under (the old ones reached 0.62).
    for (const { id, color } of [...skinTones, ...hairColors, ...eyeColors])
      expect(chroma(color), id).toBeLessThan(0.46);
  });

  it("leaves the undead's hair exactly as it was, brows with it", () => {
    const kits = parseKits([undeadMaleManifest, undeadFemaleManifest]);
    expect(graveHairColors.map((c) => c.id)).toEqual(Object.keys(graveTints));
    for (const kit of kits) {
      expect(hairSet(kit).options).toBe(graveHairColors);
      expect(kit.build).toBeUndefined();
      for (const [id, rgb] of Object.entries(graveTints)) {
        const look = {
          ...defaultAppearance,
          ancestry: "undead",
          hairColor: id,
          browColor: "white",
        };
        const spec = renderSpec(kit, { ...look, facialHairColor: id, muscle: 100 });
        expect(spec.shapes).toEqual([]);
        for (const { name, tint } of spec.materials)
          expect(tint, `${kit.id} ${name} ${id}`).toEqual(
            /^(Hair|Brows|Beard)_/.test(name) ? rgb : [1, 1, 1],
          );
      }
    }
    // A living shade chosen before turning undead shows as their nearest.
    for (const { id } of hairColors) expect(swatchOf(hairSet(kits[0]), id), id).toBeDefined();
  });

  it("the shipped human kits tint brows apart from hair", () => {
    for (const kit of parseKits([maleManifest, femaleManifest])) {
      const look = { ...defaultAppearance, hairColor: "blonde", browColor: "brown" };
      for (const { name, tint } of renderSpec(kit, look).materials)
        if (/^(Hair|Brows)_/.test(name))
          expect(tint, name).toEqual(
            hairColors.find((c) => c.id === (name.startsWith("Brows") ? "brown" : "blonde"))?.rgb,
          );
    }
  });

  it("parses stored looks defensively and keeps randomized looks valid", () => {
    expect(parseAppearance(JSON.parse(JSON.stringify(quaterniusLook)))).toEqual(quaterniusLook);
    expect(parseAppearance({ ...quaterniusLook, version: 2 })).toBeNull();
    expect(parseAppearance({ ...quaterniusLook, build: Number.NaN })).toBeNull();
    expect(parseAppearance({ ...quaterniusLook, build: 3 })?.build).toBe(1);
    const parsed = parseAppearance({
      ...quaterniusLook,
      groups: { hair: "Hair_Long", bogus: "x", torso: 3 },
    });
    expect(parsed?.groups).toEqual({ hair: "Hair_Long" });
    expect(parseKits([humanKit(), { id: 1 }, null])).toHaveLength(1);
    let seed = 1;
    const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    for (let i = 0; i < 25; i++) {
      const look = randomAppearance([humanKit(), elf], random);
      expect(parseAppearance(look)).toEqual(look);
      expect(() => renderSpec(selectKit([humanKit(), elf], look)!, look)).not.toThrow();
    }
  });

  it("generates deterministic practice looks and validates networked looks against the local catalog", () => {
    const kits = [humanKit(), humanKit("male"), elf];
    const p1 = practiceAppearances(kits);
    const p2 = practiceAppearances(kits);
    expect(p1).toHaveLength(5);
    expect(p1).toEqual(p2);

    // Practice roster resolves actor 0 (local) + 5 opponent/teammate looks.
    const practiceSpecs = resolveRosterSpecs(kits, quaterniusLook, p1, null);
    expect(practiceSpecs).toHaveLength(6);
    expect(practiceSpecs[0].kit.id).toBe("human-female");

    // Networked appearances: invalid entries and unknown kits/parts safely fall back to catalog defaults.
    const parsed = parseNetworkAppearances([
      { ...quaterniusLook, body: "male" },
      {
        ...quaterniusLook,
        ancestry: "unknown-race",
        body: "female",
        skinTone: "neon",
        groups: { hair: "Nonexistent" },
      },
      "corrupt-entry",
      null,
    ]);
    expect(parsed).toHaveLength(4);
    expect(parsed?.[2]).toBeNull();
    expect(parsed?.[3]).toBeNull();
    // A hub world's relay has one look per engine actor, any count up to 64 (ADR 0110 amended).
    expect(parseNetworkAppearances([quaterniusLook])).toHaveLength(1);
    expect(parseNetworkAppearances(Array(64).fill(null))).toHaveLength(64);
    expect(parseNetworkAppearances(Array(65).fill(null))).toBeNull();
    expect(parseNetworkAppearances([])).toBeNull();

    const netSpecs = resolveRosterSpecs(kits, quaterniusLook, p1, parsed);
    expect(netSpecs).toHaveLength(4);
    expect(netSpecs[0].kit.id).toBe("human-male");
    // Unknown ancestry falls back to the human of that body; unknown hair/skin fall back to valid
    // defaults, and missing entries to the default look (the human male).
    expect(netSpecs[1].kit.id).toBe("human-female");
    expect(netSpecs[2].kit.id).toBe("human-male");
    expect(netSpecs[3].kit.id).toBe("human-male");

    // In a hub world (ADR 0057 amended 2026-12-17) the player's own fighter,
    // local actor 0, shows the local look at once; the others stay as relayed.
    const female = { ...quaterniusLook, body: "female" };
    const liveSpecs = resolveRosterSpecs(kits, female, p1, parsed, true);
    expect(liveSpecs).toHaveLength(4);
    expect(liveSpecs[0].kit.id).toBe("human-female");
    expect(liveSpecs.slice(1).map((spec) => spec.kit.id)).toEqual(
      netSpecs.slice(1).map((spec) => spec.kit.id),
    );
    // A match shows the look relayed for the seat, whatever the local look.
    expect(resolveRosterSpecs(kits, female, p1, parsed)[0].kit.id).toBe("human-male");
  });
});
