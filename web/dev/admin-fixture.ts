// The windows lab's admin panel (ADR 0194): a report as the engine sends it.
import { mapWritable } from "../src/state/map-editor";
import { onAdmin, type UnitReport } from "../src/state/proving";
import { adminTab, adminWindowVisible, type AdminTab } from "../src/state/windows";

const switches = {
  held: false,
  unhurt: true,
  endless: false,
  ready: true,
  pace: 100,
  combat: null,
};
const unit: UnitReport = {
  actor: 1,
  name: "Attacker",
  class: "gladiator",
  does: "stand",
  look: "toward",
  practice: true,
  health: 21_400,
  maxHealth: 30_000,
  resources: [{ name: "Rage", value: 35, max: 100 }],
  x: -46_000,
  z: 6_000,
  facing: 90,
  distance: 8.35,
  sight: true,
  faced: true,
  combat: 4.2,
  gcd: 0.6,
  swing: 1.8,
  cast: null,
  cooldowns: [{ name: "Shield Ram", seconds: 11.2 }],
  auras: [
    { name: "Hamper", kind: "Speed -50%", harmful: true, amount: 0, seconds: 6.4 },
    { name: "Bulwark", kind: "Shield", harmful: false, amount: 4_200, seconds: 12 },
  ],
  switches,
};
const spots = ["Origin", "Circles", "Cones", "Lanes", "Cluster", "File", "Strafer", "Attacker"];

export function showAdmin(tab: string | null, zone: boolean) {
  mapWritable.set(true);
  adminWindowVisible.set(true);
  if (tab) adminTab.set(tab as AdminTab);
  const names = ["Attacker", "Caster", "Strafer", "Ally"];
  onAdmin({
    lists: {
      name: "Proving Ground",
      spots: spots.map((name) => ({ id: name.toLowerCase(), name })),
      auras: [
        {
          class: "gladiator",
          spell: "hamper",
          effect: 1,
          name: "Hamper",
          kind: "Speed -50%",
          harmful: true,
          seconds: 8,
        },
      ],
    },
    zone,
    networked: false,
    allowed: true, floor: "basic",
    paused: false,
    speed: 100,
    placing: "dummy",
    layers: {
      bodies: false,
      facing: true,
      spell: true,
      sight: true,
      collision: false,
      velocity: false,
      backs: false,
    },
    shape: null,
    tick: 18_432,
    player: { x: 1_540, z: -7_920, height: 0, facing: 12.5, speed: 7.2, combat: 3.1, switches, health: 21_400, maxHealth: 30_000, resources: [{ name: "Energy", value: 60, max: 100 }, { name: "ComboPoints", value: 2, max: 5 }] },
    unit,
    units: names.map((name, index) => ({
      actor: index + 1,
      name,
      does: "stand",
      held: false,
    })),
    cursor: [4_210, -9_880],
    spell: {
      name: "Sweeping Cut",
      range: 10_000,
      minRange: 0,
      shape: "Cone, 10 m 90°",
      reaches: 3,
      refused: "Out of range",
    },
  });
}
