import { createStore } from "./store";

/**
 * Whether the local player's weapon rests on the back (presentation only, not
 * saved and not part of the combat input). Fighters start with it sheathed; the
 * keybind toggles it and using an ability draws it.
 */
export const sheathed = createStore(true);
export const toggleSheath = () => sheathed.set(!sheathed.get());
export const drawWeapon = () => sheathed.set(false);
