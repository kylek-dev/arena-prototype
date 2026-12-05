import { parseKits } from "../domain/appearance";
import { ENGINE_MODULE, type GpuProbe, chooseRenderer } from "../domain/renderer";
import { characterKits } from "../state/appearance";
export async function loadEngine() {
  if (!("WebAssembly" in window)) throw new Error("WebAssembly is unavailable.");
  const assetResponse = await fetch(new URL("assets/character.json", document.baseURI));
  if (!assetResponse.ok)
    throw new Error("Asset configuration is missing. Run scripts/build-web.sh.");
  const assetConfig = await assetResponse.json();
  // Builds before BaseFemale only recorded availability; those were BaseMale.
  window.arenaShell.characterModel =
    assetConfig.available === true
      ? typeof assetConfig.model === "string"
        ? assetConfig.model
        : "base-male"
      : undefined;
  // Customizable kits must be known before the engine starts so the first
  // model it loads already wears the saved look.
  const kits = parseKits(assetConfig.kits);
  characterKits.set(kits);
  const gpu = (navigator as Navigator & { gpu?: GpuProbe }).gpu;
  const renderer = await chooseRenderer(location.search, gpu);
  window.arenaShell.renderer = renderer;
  console.info(`Pitborn renderer: ${renderer}`);
  const url = new URL(ENGINE_MODULE[renderer], document.baseURI).href;
  const { default: init } = await import(/* @vite-ignore */ url);
  await init();
}
