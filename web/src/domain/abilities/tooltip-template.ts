// Spell tooltips from the combat data (ADR 0121): a template in the data
// (`tooltip`, its `{placeholders}` filled from the ability's own numbers),
// or a description built from the effects when the data gives none, and one
// facts block for every spell. Retuning a number changes its tooltip
// without touching the text. Pure; no DOM or engine.
//
// Whose numbers: amounts in the data are absolute, written against the
// reference pool (ADR 0094), so damage and healing show as written. An
// amount sized at run time by the caster's own health (a shield of 30% of
// the caster's maximum health) shows as a real amount at the viewing
// class's pool: the reader is the one who casts it. One sized by the
// target's health stays a percentage, since the target is not known.
import {
  ANCHORS,
  CLASSES,
  DEFAULT_HEALTH,
  type PassiveRow,
  type SpellArea,
  type SpellCondition,
  type SpellEffectData,
  UNITS,
} from "../../generated/spells.js";
import { type SpellRow, spellRow } from "../casting";
import { resourceLabel } from "../classes";
import { formatAmount } from "../numbers";
import { dispelLabel, leaves } from "../units/auras";

type Effect = SpellRow["effects"][number];
type Of<T extends Effect["type"]> = Extract<SpellEffectData, { type: T }>;

/** Who reads the tooltip: the health pool of the class casting the spell. */
export type TooltipContext = {
  readonly pool: number;
  /** The player's own cast time with their stat points (ADR 0168), for a
   * timed cast shown with the engine running; else the data's. */
  readonly castMs?: number;
};

/** The context of a class by id: its pool from the class table; the
 * default class's for a shared ability or a class the table lacks. */
export function contextFor(classId: string | null | undefined): TooltipContext {
  return {
    pool: CLASSES.find((row) => row.id === classId)?.healthPool ?? DEFAULT_HEALTH,
  };
}

// ---- Units -----------------------------------------------------------

/** `n` with its noun, plural unless exactly 1: `1 second`, `0.5 seconds`. */
function counted(n: number, one: string, many = `${one}s`) {
  return `${n} ${n === 1 ? one : many}`;
}

/** At most two decimals, without trailing zeros: 1.25, 1.5, 2. */
function decimals(value: number) {
  return String(Math.round(value * 100) / 100);
}

/** A time from milliseconds: whole minutes as minutes, anything else in
 * seconds (at most two decimals). `long` spells the unit out for prose
 * (`6 seconds`, `2 minutes`); `short` is for the facts (`6 s`, `2 min`). */
export function formatTime(ms: number, style: "long" | "short" = "long"): string {
  if (ms >= 60_000 && ms % 60_000 === 0) {
    const minutes = ms / 60_000;
    return style === "short" ? `${minutes} min` : counted(minutes, "minute");
  }
  const seconds = Number(decimals(ms / 1000));
  return style === "short" ? `${seconds} s` : counted(seconds, "second");
}

/** A repeat from milliseconds: `every second`, `every 3 seconds`. */
const every = (ms: number) => (ms === 1000 ? "every second" : `every ${formatTime(ms)}`);

/** A distance from millimetres, in metres with at most one decimal: `7.5 m`. */
export function formatDistance(mm: number): string {
  return `${Math.round(mm / 100) / 10} m`;
}

/** `text` with its first letter in capitals. */
const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** Words joined as a list: `a`, `a and b`, `a, b and c`. */
function listed(words: readonly string[]) {
  return words.length < 2
    ? words.join("")
    : `${words.slice(0, -1).join(", ")} and ${words[words.length - 1]}`;
}

const distinct = <T>(values: readonly T[]) => [...new Set(values)];

// ---- Effects ---------------------------------------------------------

/** A knockback, pull, charge, leap or dash (ADR 0106): timed, not lasting. */
const isMove = (effect: Effect) =>
  ["Knockback", "Pull", "Charge", "Leap", "Dash"].includes(effect.type);

/** Whether an effect leaves an aura on the unit it reaches (the loader's
 * `EffectData::lasts`). */
function lasts(effect: Effect): boolean {
  switch (effect.type) {
    case "DamageOverTime":
    case "HealOverTime":
    case "ApplyCC":
    case "MovementSpeed":
    case "DamageDone":
    case "DamageTaken":
    case "HealingDone":
    case "HealingTaken":
    case "Shield":
    case "Immunity":
    case "Parry":
    case "Stealth":
    case "Link":
    case "ResourceRates":
    case "ModifyAbilities":
    case "Mark":
    case "Stance":
    case "Levels":
      return true;
    case "Proc":
      return effect.durationMs !== undefined;
    // A guard order's mark on the ally (Grave Wardens' Magic guard).
    case "CommandSummons":
      return effect.mark === true;
    default:
      return false;
  }
}

/** What a lasting effect leaves, in a word or two, for the facts'
 * Dispel line when a spell's auras differ in type. */
function auraNoun(effect: Effect): string {
  const signed = "percent" in effect && typeof effect.percent === "number" ? effect.percent : 0;
  switch (effect.type) {
    case "DamageOverTime":
      return "damage over time";
    case "HealOverTime":
      return "heal over time";
    case "ApplyCC":
      return "control";
    case "MovementSpeed":
      return signed < 0 ? "slow" : "speed";
    case "DamageDone":
      return signed < 0 ? "damage lowered" : "damage raised";
    case "DamageTaken":
      return signed < 0 ? "damage reduction" : "damage taken raised";
    case "HealingDone":
      return signed < 0 ? "healing lowered" : "healing raised";
    case "HealingTaken":
      return signed < 0 ? "healing reduction" : "healing taken raised";
    case "Shield":
      return "shield";
    case "Immunity":
      return "immunity";
    case "Parry":
      return "parry";
    case "Stealth":
      return "stealth";
    case "Link":
      return "link";
    case "ResourceRates":
      return "resource rates";
    case "ModifyAbilities":
      return "ability change";
    case "Proc":
      return "proc";
    case "Stance":
      return "stance";
    case "Levels":
      return "counter";
    default:
      return "mark";
  }
}

/** How long an effect lasts, if it has a time above 0. */
function durationOf(effect: Effect): number | undefined {
  const ms = "durationMs" in effect ? effect.durationMs : undefined;
  return typeof ms === "number" && ms > 0 ? ms : undefined;
}

/** Pulses an over-time effect deals: one per whole interval. */
const pulsesOf = (effect: Of<"DamageOverTime"> | Of<"HealOverTime">) =>
  Math.floor(effect.durationMs / effect.tickIntervalMs);

/** A shield's amount (ADR 0103) at the reader's pool: its flat amount plus
 * a share of the caster's maximum health; shares of what is not known
 * (the target's health, missing health, summons, a proc's event) stay
 * percentages. */
function absorbText(effect: Of<"Shield">, context: TooltipContext): string {
  const scale = effect.scale;
  if (!scale) return formatAmount(effect.amount);
  if (scale.type === "CasterMaxHealth") {
    return formatAmount(effect.amount + Math.floor((context.pool * scale.percent) / 100));
  }
  const share =
    scale.type === "TargetMaxHealth"
      ? `${scale.percent}% of the target's maximum health`
      : scale.type === "CasterMissingHealth"
        ? `${scale.percent}% of your missing health`
        : scale.type === "PerSummon"
          ? `${formatAmount(Math.floor((context.pool * scale.percentPer) / 100))} per summon consumed, up to ${formatAmount(Math.floor((context.pool * scale.maxPercent) / 100))} more`
          : `${scale.percent}% of the amount that triggered it`;
  return effect.amount > 0 ? `${formatAmount(effect.amount)} plus ${share}` : share;
}

/** When damage breaks a control, from its data (ADR 0118); damage over
 * time's own share when it has one (the user's decision 2026-12-21). */
function breaksText(breaks: Of<"ApplyCC">["breaks"]): string {
  switch (breaks.type) {
    case "Never":
      return "damage does not break it";
    case "AnyDamage":
      return breaks.periodicPercent
        ? `any direct hit breaks it, and so does damage over time worth ${breaks.periodicPercent}% of maximum health`
        : "any damage breaks it";
    case "Threshold": {
      const reached =
        breaks.graceMs > 0
          ? `after the first ${formatTime(breaks.graceMs, "short")}, damage worth ${breaks.percent}% of maximum health breaks it`
          : `damage worth ${breaks.percent}% of maximum health breaks it`;
      return breaks.periodicPercent
        ? `${reached} (${breaks.periodicPercent}% from damage over time alone)`
        : reached;
    }
  }
}

/** The diminishing returns kind of a control or a displacement (ADR 0098). */
function drOf(effect: Effect): string | undefined {
  if (effect.type === "ApplyCC") return effect.dr;
  if (effect.type === "Knockback" || effect.type === "Pull") return "Displacement";
  return undefined;
}

/** A move's distance, when it has one. */
function distanceOf(effect: Effect): number | undefined {
  switch (effect.type) {
    case "Knockback":
    case "Pull":
    case "Leap":
    case "Dash":
    case "Teleport":
      return effect.distanceMm !== undefined && effect.distanceMm > 0
        ? effect.distanceMm
        : undefined;
    default:
      return undefined;
  }
}

/** A dispel type as prose names it (ADR 0105): the type, or that nothing
 * dispels it. */
const dispelWord = (type: string) => (type === "None" ? "undispellable" : type);

/** A unit's name from the registry (ADR 0110), or its id. */
const unitName = (id: string) => UNITS.find((unit) => unit.id === id)?.name ?? id;

/** The unit a `Summon` raises, from the registry (ADR 0110). */
const summoned = (effect: Effect) =>
  effect.type === "Summon" ? UNITS.find((unit) => unit.id === effect.unit) : undefined;

/** A percentage `{percent}` reads, with its sign: a modifier's, a consumed
 * aura's or a stealth's movement change (ADR 0112). */
function percentOf(effect: Effect | SpellEffectData): number | undefined {
  switch (effect.type) {
    case "MovementSpeed":
    case "DamageDone":
    case "DamageTaken":
    case "HealingDone":
    case "HealingTaken":
    case "ConsumeAura":
      return effect.percent;
    case "Mark":
      return effect.percent || undefined;
    case "DamageOverTime":
      return effect.healthPercent;
    case "Stealth":
      return effect.speedPercent !== 0 ? effect.speedPercent : undefined;
    default:
      return undefined;
  }
}

/** An area as a phrase (ADR 0100): how many of whom, and where. */
export function areaText(area: SpellArea, relay?: SpellRow["relay"]): string {
  const noun =
    area.affects === "Enemies"
      ? counted(area.maxTargets, "enemy", "enemies")
      : area.affects === "Allies"
        ? counted(area.maxTargets, "ally", "allies")
        : counted(area.maxTargets, "unit");
  const who = area.maxTargets === 1 ? noun : `up to ${noun}`;
  const shape = area.shape;
  const aim = (to: "Facing" | "Target") =>
    to === "Facing" ? "in front of you" : "toward the target";
  switch (shape.type) {
    case "AroundCaster":
      // Relayed through a companion, the area is round it (ADR 0111:
      // Bristling Howl, Pack Oath while the hound stands).
      return relay
        ? `${who} within ${formatDistance(shape.radiusMm)} of your ${unitName(relay.unit)}`
        : `${who} within ${formatDistance(shape.radiusMm)} of you`;
    case "AroundTarget":
      return `${who} within ${formatDistance(shape.radiusMm)} of the target`;
    case "AtPoint":
      return `${who} within ${formatDistance(shape.radiusMm)} of the point`;
    case "AroundAnchors":
      return `${who} within ${formatDistance(shape.radiusMm)} of one of your Tears`;
    case "AroundSummon":
      return `${who} within ${formatDistance(shape.radiusMm)} of your ${unitName(shape.unit)}`;
    case "Cone":
      return `${who} in a ${shape.angleDegrees}° cone ${formatDistance(shape.radiusMm)} long ${aim(shape.aim)}`;
    case "Line":
      return `${who} in a line ${formatDistance(shape.lengthMm)} long and ${formatDistance(shape.widthMm)} wide ${aim(shape.aim)}`;
    case "Chain":
      return `${who}, jumping up to ${formatDistance(shape.jumpRadiusMm)} from one to the next`;
  }
}

/** A cast gate's target health threshold (through `Any` and `All`):
 * `TargetHealthAbove` or `TargetHealthBelow`'s percent, the first found. */
function thresholdOf(
  conditions: readonly SpellCondition[],
  type: "TargetHealthAbove" | "TargetHealthBelow",
): number | undefined {
  for (const condition of conditions) {
    if (condition.type === type) return condition.percent;
    if (condition.type === "Any" || condition.type === "All") {
      const inner = thresholdOf(condition.conditions, type);
      if (inner !== undefined) return inner;
    }
  }
  return undefined;
}

/** A class resource gain the spell's aura turns on (ADR 0108: a rule's
 * `while_aura` or `from_aura` naming it): `5 Momentum`. */
function auraGainOf(spell: SpellRow): string | undefined {
  const row = CLASSES.find((entry) => entry.id === spell.class);
  for (const resource of row?.resources ?? []) {
    const gain = resource.auraGains?.find((entry) => entry.ability === spell.id);
    if (gain) return `${formatAmount(gain.amount)} ${resourceLabel(resource.id)}`;
  }
  return undefined;
}

/** The anchor kind (ADR 0117) of the spell's class it opens, uses or
 * raises the cap of, with whether it raises it. */
function anchorOf(spell: SpellRow) {
  const opened = spell.effects.find((e) => e.type === "OpenAnchor");
  const kind = opened?.type === "OpenAnchor" ? opened.anchor : spell.anchor?.kind;
  const own = ANCHORS.filter((row) => row.class === spell.class);
  if (kind) {
    const row = own.find((anchor) => anchor.id === kind);
    return row ? { row, raised: false } : undefined;
  }
  const row = own.find((anchor) => anchor.capRaisedBy.some((r) => r.ability === spell.id));
  return row ? { row, raised: true } : undefined;
}

/** A class resource gain as the spell is cast or strikes (ADR 0108): `10 Flux`. */
function castGainOf(spell: SpellRow): string | undefined {
  const row = CLASSES.find((entry) => entry.id === spell.class);
  for (const resource of row?.resources ?? []) {
    const gain = resource.castGains?.find((entry) => entry.ability === spell.id);
    if (gain) return `${formatAmount(gain.amount)} ${resourceLabel(resource.id)}`;
  }
  return undefined;
}

/** A class resource gain each pulse of its heal over time gives
 * (`OnHealTick` naming it): `2 Life Essence`. */
function tickGainOf(spell: SpellRow): string | undefined {
  const row = CLASSES.find((entry) => entry.id === spell.class);
  for (const resource of row?.resources ?? []) {
    const gain = resource.tickGains?.find((entry) => entry.ability === spell.id);
    if (gain) return `${formatAmount(gain.amount)} ${resourceLabel(resource.id)}`;
  }
  return undefined;
}

/** How often something pulses: `each second`, `every 2 seconds`. */
const eachTime = (ms: number) => (ms === 1000 ? "each second" : `every ${formatTime(ms)}`);

/** A conditional branch's amount: its damage, else its healing. */
function branchAmount(branch: readonly SpellEffectData[]): string | undefined {
  for (const type of ["Damage", "Heal", "Shield"] as const) {
    const amounts = branch.flatMap((e) => (e.type === type ? [e.amount] : []));
    if (amounts.length) return formatAmount(amounts.reduce((a, b) => a + b, 0));
  }
  // Else its resource gain, named (a builder's Dread, Moonless Hour's).
  const gain = branch.find((e) => e.type === "GainResource");
  if (gain?.type === "GainResource")
    return `${formatAmount(gain.amount)} ${resourceLabel(gain.resource)}`;
  // Else its crowd control's time (Clutching Dead's longer stun).
  const control = branch.find((e) => e.type === "ApplyCC");
  return control?.type === "ApplyCC" ? formatTime(control.durationMs) : undefined;
}

/** An amount of a resource, its name singular for one (`1 Soul`). */
function amountOf(amount: number, resource: string): string {
  const label = resourceLabel(resource);
  return `${formatAmount(amount)} ${amount === 1 && label.endsWith("s") ? label.slice(0, -1) : label}`;
}

/** What a purge's priority tier takes, one and many (ADR 0105). */
const PURGE_TIERS: Record<Of<"Purge">["priority"][number], readonly [string, string]> = {
  Shields: ["shield", "shields"],
  HealsOverTime: ["heal over time", "heals over time"],
  Buffs: ["buff", "buffs"],
};

/** The order a purge takes them in (ADR 0105; random by default). */
const PURGE_ORDER: Record<NonNullable<Of<"Purge">["order"]>, string> = {
  Random: "at random",
  Newest: "newest first",
  Oldest: "oldest first",
};

/** Words joined as alternatives: `a`, `a or b`, `a, b or c`. */
function listedOr(words: readonly string[]) {
  return words.length < 2
    ? words.join("")
    : `${words.slice(0, -1).join(", ")} or ${words[words.length - 1]}`;
}

/** A purge's count, types, what it takes (its priority tiers, in order)
 * and its order: `1 Magic buff at random`, `2 Magic shields or buffs, in
 * that order, newest first`, `every Magic shield at random`. */
function purgeText(effect: Of<"Purge">): string {
  const many = effect.max !== undefined && effect.max !== 1;
  const what = listedOr(effect.priority.map((tier) => PURGE_TIERS[tier][many ? 1 : 0]));
  const types = effect.types.map(dispelWord).join(" or ");
  const count = effect.max === undefined ? "every" : String(effect.max);
  const ranked = effect.priority.length > 1 ? ", in that order," : "";
  return `${count} ${types} ${what}${ranked} ${PURGE_ORDER[effect.order ?? "Random"]}`;
}

/** The damage categories of a blow, a conditional's branches included. */
function categoriesOf(effect: Effect): readonly string[] {
  if (effect.type === "Damage" || effect.type === "DamageOverTime") return effect.categories;
  if (effect.type === "Mark") return effect.categories ?? [];
  if (effect.type === "Conditional")
    return distinct([...effect.then, ...effect.else].flatMap(categoriesOf));
  return [];
}

/** The radius of an area's shape, if it has one. */
function radiusOf(spell: SpellRow): number | undefined {
  const shape = spell.area?.shape;
  if (shape && "radiusMm" in shape) return shape.radiusMm;
  return spell.groundRadiusMm ?? undefined;
}

// ---- Placeholders ----------------------------------------------------

type Reader = (spell: SpellRow, context: TooltipContext) => string | undefined;
type EffectReader = (
  effect: Effect,
  spell: SpellRow,
  context: TooltipContext,
) => string | undefined;

/** The ability's own numbers (never indexed). */
const ABILITY: Record<string, Reader> = {
  /** Range in metres: `6 m`; from a minimum range, `8–25 m` (ADR 0106). */
  range: (spell) =>
    spell.rangeMm <= 0
      ? undefined
      : spell.minRangeMm > 0
        ? `${formatDistance(spell.minRangeMm).slice(0, -2)}–${formatDistance(spell.rangeMm)}`
        : formatDistance(spell.rangeMm),
  /** Cast or channel time, in words as the text's other times: `1.5 seconds`. */
  cast: (spell, { castMs = spell.castMs }) => (spell.castMs > 0 ? formatTime(castMs) : undefined),
  /** Cooldown: `6 seconds`, `2 minutes`. */
  cooldown: (spell) => (spell.cooldownMs > 0 ? formatTime(spell.cooldownMs) : undefined),
  /** Resource cost with the resource's name from the data: `10 Mana`. */
  cost: (spell) =>
    spell.cost > 0 && spell.resource !== "None"
      ? `${formatAmount(spell.cost)} ${resourceLabel(spell.resource)}`
      : undefined,
  /** Spell school (ADR 0107). */
  school: (spell) => spell.school ?? undefined,
  /** Charges held (ADR 0114): `2 charges`. */
  charges: (spell) => (spell.charges !== undefined ? counted(spell.charges, "charge") : undefined),
  /** A channel's pulses (ADR 0115): `5 pulses`. */
  pulses: (spell) => (spell.channel ? counted(spell.channel.pulses, "pulse") : undefined),
  /** A channel's walking speed (ADR 0115), only on one cast while moving:
   * `70%`. */
  move: (spell) =>
    spell.channel && spell.castWhileMoving ? `${spell.channel.movePercent}%` : undefined,
  /** The area's radius: `5 m`. */
  radius: (spell) => {
    const radius = radiusOf(spell);
    return radius !== undefined ? formatDistance(radius) : undefined;
  },
  /** The area's cap: `3`. */
  cap: (spell) => (spell.area ? String(spell.area.maxTargets) : undefined),
  /** The area as a phrase: `up to 3 enemies within 5 m of the point`. */
  area: (spell) => (spell.area ? areaText(spell.area, spell.relay) : undefined),
  /** A cast gate's target health thresholds (ADR 0098): `80%`. */
  above: (spell) => {
    const percent = thresholdOf(spell.conditions, "TargetHealthAbove");
    return percent !== undefined ? `${percent}%` : undefined;
  },
  below: (spell) => {
    const percent = thresholdOf(spell.conditions, "TargetHealthBelow");
    return percent !== undefined ? `${percent}%` : undefined;
  },
  /** A class resource gain its aura turns on: `5 Momentum`. */
  aura_gain: (spell) => auraGainOf(spell),
  /** The cooldown after a use in combat (ADR 0112): `2 minutes`. */
  combat_cooldown: (spell) =>
    spell.combatCooldownMs ? formatTime(spell.combatCooldownMs) : undefined,
  /** A toggle's cooldown once its stealth ends (ADR 0146): `2 seconds`. */
  toggle_cooldown: (spell) =>
    spell.toggle?.cooldownMs ? formatTime(spell.toggle.cooldownMs) : undefined,
  /** A lasting zone's time (ADR 0102): `6 seconds`. */
  zone: (spell) => (spell.area?.zoneMs ? formatTime(spell.area.zoneMs) : undefined),
  /** The percent of the first zone rule effect with one, without its
   * sign: `25%`. */
  zone_percent: (spell) => {
    for (const effect of spell.area?.zoneEffects ?? []) {
      const percent = percentOf(effect);
      if (percent !== undefined) return `${Math.abs(percent)}%`;
    }
    return undefined;
  },
  /** A finisher's refund (the user's decision 2026-12-14):
   * `1 Energy per 4 Dread spent`. */
  refund: (spell) => {
    const refund = spell.spendAll?.refund;
    if (!spell.spendAll || !refund) return undefined;
    return `${formatAmount(refund.amount)} ${resourceLabel(refund.resource)} per ${formatAmount(refund.per)} ${resourceLabel(spell.spendAll.resource)} spent`;
  },
  /** The summons it eats (ADR 0110): `3`, or `all`. */
  consume: (spell) => {
    const consume = spell.summons?.consume;
    return consume === "all" ? "all" : consume ? String(consume) : undefined;
  },
  /** A telegraph's delay before it acts (ADR 0102): `0.5 seconds`. */
  delay: (spell) => (spell.area?.delayMs ? formatTime(spell.area.delayMs) : undefined),
  /** How many more of its class's units its aura lets the caster hold
   * (ADR 0110): `2`. */
  cap_raise: (spell) => {
    for (const unit of UNITS)
      for (const raise of unit.capRaisedBy ?? [])
        if (raise.ability === spell.id && unit.class === spell.class) return String(raise.add);
    return undefined;
  },
  /** How long an anchor of its kind hangs (ADR 0117): `15 seconds`. */
  anchor_life: (spell) => {
    const anchor = anchorOf(spell);
    return anchor ? formatTime(anchor.row.lifetimeMs) : undefined;
  },
  /** How many anchors of its kind its caster holds: `2`; on an ability
   * raising the cap, the raised cap: `3`. */
  anchor_cap: (spell) => {
    const anchor = anchorOf(spell);
    if (!anchor) return undefined;
    const add = anchor.raised
      ? anchor.row.capRaisedBy
          .filter((raise) => raise.ability === spell.id)
          .reduce((sum, raise) => sum + raise.add, 0)
      : 0;
    return String(anchor.row.cap + add);
  },
  /** How near its anchor must be: `20 m`. */
  anchor_within: (spell) =>
    spell.anchor && spell.anchor.withinMm > 0 ? formatDistance(spell.anchor.withinMm) : undefined,
  /** A class resource gain as it is cast: `10 Flux`. */
  cast_gain: (spell) => castGainOf(spell),
  /** A lasting zone's first rule damage (ADR 0102): `1,200`. */
  zone_damage: (spell) => {
    const damage = spell.area?.zoneEffects?.find((e) => e.type === "Damage");
    return damage?.type === "Damage" ? formatAmount(damage.amount) : undefined;
  },
  /** How often a lasting zone's `Tick` rules act: `each second`. */
  zone_each: (spell) =>
    spell.area?.zoneIntervalMs ? eachTime(spell.area.zoneIntervalMs) : undefined,
  /** A lasting zone's first rule slow, without its sign: `40%`. */
  zone_slow: (spell) => {
    const slow = spell.area?.zoneEffects?.find((e) => e.type === "MovementSpeed" && e.percent < 0);
    return slow?.type === "MovementSpeed" ? `${Math.abs(slow.percent)}%` : undefined;
  },
  /** The class resource that turns a passive ability's auras on (ADR
   * 0108): `80 Flux`. */
  threshold: (spell) => {
    const row = CLASSES.find((entry) => entry.id === spell.class);
    const held = row?.passives.find((passive) => passive.threshold?.ability === spell.id);
    return held?.threshold
      ? `${formatAmount(held.threshold.atLeast)} ${resourceLabel(held.threshold.resource)}`
      : undefined;
  },
  /** A strain's spreading (ADR 0116): `every 3 seconds within 5 m, on at
   * most 3 enemies at once`. */
  spread: (spell) =>
    spell.spread
      ? `${every(spell.spread.everyMs)} within ${formatDistance(spell.spread.radiusMm)}, on at most ${counted(spell.spread.maxHosts, "enemy", "enemies")} at once`
      : undefined,
  /** The most time a spread copy keeps: `5 seconds`. */
  copy: (spell) => (spell.spread?.copyMaxMs ? formatTime(spell.spread.copyMaxMs) : undefined),
  /** The health a cast costs (ADR 0108): `1,800 health`. */
  health_cost: (spell) =>
    spell.healthCost ? `${formatAmount(spell.healthCost)} health` : undefined,
  /** A lasting zone's first rule heal (ADR 0102): `750`. */
  zone_heal: (spell) => {
    const heal = spell.area?.zoneEffects?.find((e) => e.type === "Heal");
    return heal?.type === "Heal" ? formatAmount(heal.amount) : undefined;
  },
  /** How long a lasting zone's first rule slow lasts once laid (after its
   * bearer leaves): `1 second`. */
  zone_linger: (spell) => {
    const slow = spell.area?.zoneEffects?.find(
      (e) => e.type === "MovementSpeed" && e.percent < 0 && e.durationMs > 0,
    );
    return slow?.type === "MovementSpeed" ? formatTime(slow.durationMs) : undefined;
  },
  /** How long a lasting zone's first rule crowd control lasts: `3 seconds`. */
  zone_control: (spell) => {
    const control = spell.area?.zoneEffects?.find((e) => e.type === "ApplyCC");
    return control?.type === "ApplyCC" ? formatTime(control.durationMs) : undefined;
  },
  /** How far a lasting zone's first rule move takes a unit: `3 m`. */
  zone_pull: (spell) => {
    const move = spell.area?.zoneEffects?.find(
      (e) => (e.type === "Pull" || e.type === "Knockback") && (e.distanceMm ?? 0) > 0,
    );
    return move?.type === "Pull" || move?.type === "Knockback"
      ? formatDistance(move.distanceMm ?? 0)
      : undefined;
  },
  /** The dispel type of what a lasting zone lays, the ability's: `Magic`. */
  zone_dispel: (spell) =>
    spell.dispel && spell.area?.zoneEffects?.some((e) => lasts(e as Effect))
      ? dispelWord(spell.dispel)
      : undefined,
  /** How near its companion a relayed ability's target may be (ADR 0111):
   * `15 m`. */
  relay: (spell) => (spell.relay?.rangeMm ? formatDistance(spell.relay.rangeMm) : undefined),
  /** A class resource gain each pulse of its heal over time gives (ADR
   * 0108): `2 Life Essence`. */
  tick_gain: (spell) => tickGainOf(spell),
};

/** An effect's numbers: `{name.N}` reads effect N; bare `{name}` the first
 * effect with the value, or for amounts (`SUMMED`) the sum of them all. */
const EFFECT: Record<string, EffectReader> = {
  damage: (e) => (e.type === "Damage" ? formatAmount(e.amount) : undefined),
  heal: (e) => (e.type === "Heal" ? formatAmount(e.amount) : undefined),
  /** A shield's absorb at the reader's pool (ADR 0103). */
  absorb: (e, _spell, context) => (e.type === "Shield" ? absorbText(e, context) : undefined),
  /** Damage categories: `Shadow`, `Physical and Shadow`; a conditional's
   * blows' too. */
  category: (e) => {
    const categories = categoriesOf(e);
    return categories.length ? listed(categories) : undefined;
  },
  /** Damage or healing over time, in all. */
  total: (e) =>
    e.type === "DamageOverTime" || e.type === "HealOverTime"
      ? formatAmount(e.amount * pulsesOf(e))
      : e.type === "Mark" && e.amount
        ? formatAmount(e.amount)
        : undefined,
  /** Damage or healing per pulse of an over-time effect. */
  per_tick: (e) =>
    e.type === "DamageOverTime" || e.type === "HealOverTime" ? formatAmount(e.amount) : undefined,
  /** How often it pulses: `each second`, `every 2 seconds`. */
  each: (e) =>
    e.type === "DamageOverTime" || e.type === "HealOverTime"
      ? eachTime(e.tickIntervalMs)
      : undefined,
  duration: (e) => {
    const ms = durationOf(e);
    return ms !== undefined ? formatTime(ms) : undefined;
  },
  /** A percentage, without its sign: `50%`; a stealth's movement change
   * too. */
  percent: (e) => {
    const percent = percentOf(e);
    return percent !== undefined ? `${Math.abs(percent)}%` : undefined;
  },
  /** A control's kind: `stun`. */
  control: (e) => (e.type === "ApplyCC" ? e.category.toLowerCase() : undefined),
  /** Its diminishing returns kind (ADR 0098): `Stun`, `Displacement`. */
  dr: (e) => drOf(e),
  /** When damage breaks a control (ADR 0118). */
  breaks: (e) => (e.type === "ApplyCC" ? breaksText(e.breaks) : undefined),
  /** An interrupt's lockout: `2 seconds`. */
  lockout: (e) => (e.type === "Interrupt" ? formatTime(e.lockoutMs) : undefined),
  /** A move's distance: `8 m`. */
  distance: (e) => {
    const mm = distanceOf(e);
    return mm !== undefined ? formatDistance(mm) : undefined;
  },
  /** An aura's dispel type (ADR 0105): its own, else the ability's (the
   * loader allows it only on an effect that leaves an aura). */
  dispel: (e, spell) => {
    const type = e.dispel ?? spell.dispel;
    return type ? dispelWord(type) : undefined;
  },
  /** A resource gain, or the one a proc grants: `15 Momentum`. */
  gain: (e) => {
    const gain =
      e.type === "GainResource"
        ? e
        : e.type === "Proc"
          ? e.effects.find((inner) => inner.type === "GainResource")
          : undefined;
    return gain?.type === "GainResource"
      ? `${formatAmount(gain.amount)} ${resourceLabel(gain.resource)}`
      : undefined;
  },
  /** A change to resource gains (`ResourceRates`), without its sign: `100%`. */
  rate: (e) =>
    e.type === "ResourceRates" && e.gainPercent !== 0 ? `${Math.abs(e.gainPercent)}%` : undefined,
  /** A purge's count, types, tiers and order: `1 Magic buff at random`. */
  purge: (e) => (e.type === "Purge" ? purgeText(e) : undefined),
  /** A conditional's amount when its condition holds, and otherwise. */
  then: (e) => (e.type === "Conditional" ? branchAmount(e.then) : undefined),
  else: (e) => (e.type === "Conditional" ? branchAmount(e.else) : undefined),
  /** A finisher's growth per point spent (ADR 0108), an over-time
   * effect's in all: `60 per Dread spent`. */
  per_spent: (e, spell) => {
    if (!spell.spendAll) return undefined;
    const per =
      e.type === "Damage" || e.type === "Heal"
        ? e.perSpent
        : e.type === "DamageOverTime"
          ? (e.perSpent ?? 0) * pulsesOf(e)
          : undefined;
    return per
      ? `${formatAmount(per)} per ${resourceLabel(spell.spendAll.resource)} spent`
      : undefined;
  },
  /** A finisher's control steps (ADR 0108): `4 seconds at 70 Dread and 5
   * seconds at 100 Dread`. */
  steps: (e, spell) => {
    const spend = spell.spendAll;
    return e.type === "ApplyCC" && e.perSpentSteps?.length && spend
      ? listed(
          e.perSpentSteps.map(
            (step) =>
              `${formatTime(e.durationMs + step.addMs)} at ${formatAmount(step.atLeast)} ${resourceLabel(spend.resource)}`,
          ),
        )
      : undefined;
  },
  /** A regeneration change (`ResourceRates`), without its sign: `50%`. */
  regen: (e) =>
    e.type === "ResourceRates" && e.regenPercent !== 0 ? `${Math.abs(e.regenPercent)}%` : undefined,
  /** A teleport's distance from its target: `1.5 m`. */
  offset: (e) =>
    (e.type === "Teleport" || e.type === "TeleportTarget") && e.offsetMm
      ? formatDistance(e.offsetMm)
      : undefined,
  /** A link's share of each blow moved to another unit (ADR 0113): `30%`. */
  redirect: (e) => (e.type === "Link" && e.redirect ? `${e.redirect.percent}%` : undefined),
  /** A stealth's numbers (ADR 0112): who sees the bearer, the grace before
   * damage taken breaks it, and its time drawn in combat. */
  detection: (e) =>
    e.type === "Stealth" && e.detectionMm > 0 ? formatDistance(e.detectionMm) : undefined,
  grace: (e) => (e.type === "Stealth" && e.graceMs > 0 ? formatTime(e.graceMs) : undefined),
  combat_duration: (e) =>
    e.type === "Stealth" && e.combatDurationMs > 0 ? formatTime(e.combatDurationMs) : undefined,
  /** A summoned unit's lifetime (ADR 0110): `8 seconds`. */
  lifetime: (e) => {
    const unit = summoned(e);
    return unit && unit.lifetimeMs > 0 ? formatTime(unit.lifetimeMs) : undefined;
  },
  /** A mirror's share of its owner's damage it repeats (ADR 0111): `40%`. */
  mirror: (e) => {
    const unit = summoned(e);
    return unit?.mirrorPercent !== undefined ? `${unit.mirrorPercent}%` : undefined;
  },
  /** A summoned unit's leash, or a link's (ADR 0113): `25 m`. */
  leash: (e) => {
    if (e.type === "Link")
      return e.leash && e.leash.rangeMm > 0 ? formatDistance(e.leash.rangeMm) : undefined;
    const unit = summoned(e);
    return unit && unit.leashMm > 0 ? formatDistance(unit.leashMm) : undefined;
  },
  /** How long a link's ends may stay past its leash: `3 seconds`. */
  leash_time: (e) =>
    e.type === "Link" && e.leash && e.leash.breakMs > 0 ? formatTime(e.leash.breakMs) : undefined,
  /** The share of the blow that fired a proc its shield takes (`scale =
   * Trigger`, ADR 0114): `20%`. */
  share: (e) => {
    const shield = procShield(e);
    return shield?.scale?.type === "Trigger" ? `${shield.scale.percent}%` : undefined;
  },
  /** The most a stacking shield holds, its own or a proc's: `20% of the
   * bearer's maximum health`. */
  stack_cap: (e) => {
    const shield = procShield(e);
    return shield?.maxPercent !== undefined
      ? `${shield.maxPercent}% of the bearer's maximum health`
      : undefined;
  },
  /** How far a proc's `to` looks for its unit, or a link's share and
   * echo reach from the struck or healed unit: `12 m`. */
  reach: (e) =>
    e.type === "Proc" && e.rangeMm
      ? formatDistance(e.rangeMm)
      : e.type === "Link" && e.reachMm
        ? formatDistance(e.reachMm)
        : undefined,
  /** How long what a proc lays lasts: its first lasting effect's time. */
  proc_duration: (e) => {
    if (e.type !== "Proc") return undefined;
    for (const inner of e.effects) {
      const ms = durationOf(inner);
      if (ms !== undefined) return formatTime(ms);
    }
    return undefined;
  },
  /** An ability change's splash (ADR 0114): `50% of its damage to up to 2
   * more enemies within 3 m of its target`. */
  splash: (e) =>
    e.type === "ModifyAbilities" && e.splash
      ? `${e.splash.percent}% of its damage to up to ${counted(e.splash.maxTargets, "more enemy", "more enemies")} within ${formatDistance(e.splash.radiusMm)} of its target`
      : undefined,
  /** How many a summon raises, or the most an order commands (ADR 0110):
   * `2`. */
  count: (e) =>
    e.type === "Summon"
      ? String(e.count)
      : e.type === "CommandSummons" && e.max !== undefined
        ? String(e.max)
        : undefined,
  /** What each unit a summon raises costs: `1 Soul`. */
  summon_cost: (e) =>
    e.type === "Summon" && e.cost ? amountOf(e.cost.amount, e.cost.resource) : undefined,
  /** The fewest an area's summon raises when it picks anyone: `2`. */
  least: (e) => (e.type === "Summon" && e.minTotal ? String(e.minTotal) : undefined),
  /** How much faster ordered units swing: `50%`. */
  swing: (e) => (e.type === "CommandSummons" && e.swingPercent ? `${e.swingPercent}%` : undefined),
  /** How near the target a unit must stand: a condition's or an order's
   * `5 m`. */
  within: (e) => {
    if (e.type === "CommandSummons" && e.withinMm) return formatDistance(e.withinMm);
    if (e.type === "Conditional" && e.condition.type === "SummonWithin")
      return formatDistance(e.condition.withinMm);
    return undefined;
  },
  /** What a damage's count scaling adds for each listed aura on the
   * target (ADR 0098): `900`. */
  per_aura: (e) => (e.type === "Damage" && e.scale ? formatAmount(e.scale.perAura) : undefined),
  /** An ability change's spreading (ADR 0116): `every 1 second within 8 m`. */
  jump: (e) => {
    if (e.type !== "ModifyAbilities" || !e.spread) return undefined;
    const parts = [
      e.spread.everyMs ? every(e.spread.everyMs) : undefined,
      e.spread.radiusMm ? `within ${formatDistance(e.spread.radiusMm)}` : undefined,
    ].filter((part) => part !== undefined);
    return parts.length > 0 ? parts.join(" ") : undefined;
  },
  /** An ability change's cost change, without its sign: `50%`. */
  cost_cut: (e) =>
    e.type === "ModifyAbilities" && e.costPercent ? `${Math.abs(e.costPercent)}%` : undefined,
  /** A proc's internal cooldown (ADR 0114): `6 seconds`. */
  proc_cooldown: (e) => (e.type === "Proc" && e.cooldownMs ? formatTime(e.cooldownMs) : undefined),
  /** The percent of the first effect a proc lays that has one, without
   * its sign: `20%`. */
  proc_percent: (e) => {
    if (e.type !== "Proc") return undefined;
    for (const inner of e.effects) {
      const percent = percentOf(inner);
      if (percent !== undefined) return `${Math.abs(percent)}%`;
    }
    return undefined;
  },
  /** A guard order's share of each blow its units take (ADR 0113): `40%`;
   * a companion's order by target guards an ally too (ADR 0111). */
  guard: (e) => {
    if (e.type !== "CommandSummons" || (e.order !== "Guard" && e.order !== "ByTarget"))
      return undefined;
    const unit = UNITS.find((row) => row.id === e.unit);
    return unit?.guard ? `${unit.guard.percent}%` : undefined;
  },
  /** An ability change's damage or healing change (ADR 0114), without its
   * sign: `15%`. */
  bonus: (e) =>
    e.type === "ModifyAbilities" && e.amountPercent ? `${Math.abs(e.amountPercent)}%` : undefined,
  /** An ability change's cost change, without its sign: `50%`. */
  cost_change: (e) =>
    e.type === "ModifyAbilities" && e.costPercent ? `${Math.abs(e.costPercent)}%` : undefined,
  /** A damage's leech, the share of what it deals that heals the caster
   * (ADR 0113): `50%`. */
  leech: (e) => (e.type === "Damage" && e.leechPercent ? `${e.leechPercent}%` : undefined),
  /** A link's heal echo to the other linked units: `40%`. */
  echo: (e) => (e.type === "Link" && e.echoPercent ? `${e.echoPercent}%` : undefined),
  /** The resource a shield gives back when used up (`on_depleted`):
   * `10 Blood`. */
  depleted_gain: (e) => {
    if (e.type !== "Shield") return undefined;
    const gain = e.onDepleted?.effects.find((inner) => inner.type === "GainResource");
    return gain?.type === "GainResource" ? amountOf(gain.amount, gain.resource) : undefined;
  },
  /** An ability change paying health costs in a resource (ADR 0114):
   * `1 Blood per 1% of health`. */
  pay_rate: (e) =>
    e.type === "ModifyAbilities" && e.payHealthIn
      ? `${amountOf(e.payHealthIn.perPercent, e.payHealthIn.resource)} per 1% of health`
      : undefined,
  /** A cleanse's count: `2`. */
  cleanse_max: (e) => (e.type === "Cleanse" && e.max ? String(e.max) : undefined),
  /** The percent of the first effect a shield lays used up
   * (`on_depleted`) that has one, without its sign: `30%`. */
  depleted_percent: (e) => {
    if (e.type !== "Shield") return undefined;
    for (const inner of e.onDepleted?.effects ?? []) {
      const percent = percentOf(inner);
      if (percent !== undefined) return `${Math.abs(percent)}%`;
    }
    return undefined;
  },
  /** How long the first lasting effect a shield lays used up lasts:
   * `3 seconds`. */
  depleted_time: (e) => {
    if (e.type !== "Shield") return undefined;
    for (const inner of e.onDepleted?.effects ?? []) {
      const ms = durationOf(inner as Effect);
      if (ms !== undefined) return formatTime(ms);
    }
    return undefined;
  },
  /** What a cleanse heals for each effect it removes (`on_each`): `900`. */
  cleanse_heal: (e) => {
    if (e.type !== "Cleanse") return undefined;
    const heal = e.onEach?.flatMap((each) => each.effects).find((inner) => inner.type === "Heal");
    return heal?.type === "Heal" ? formatAmount(heal.amount) : undefined;
  },
  /** The resource a cleanse gives for each effect it removes (`on_each`):
   * `5 Cadence`. */
  cleanse_gain: (e) => {
    if (e.type !== "Cleanse") return undefined;
    const gain = e.onEach
      ?.flatMap((each) => each.effects)
      .find((inner) => inner.type === "GainResource");
    return gain?.type === "GainResource" ? amountOf(gain.amount, gain.resource) : undefined;
  },
  /** The share of their time left the effects a cleanse moves keep:
   * `50%`. */
  transfer: (e) =>
    e.type === "Cleanse" && e.transferPercent ? `${e.transferPercent}%` : undefined,
  /** The cooldown an ability change sets: `4 seconds`. */
  cooldown_to: (e) =>
    e.type === "ModifyAbilities" && e.cooldownMs !== undefined
      ? formatTime(e.cooldownMs)
      : undefined,
};

/** A shield an effect is, or the first one a proc lays. */
function procShield(effect: Effect): Extract<Effect, { type: "Shield" }> | undefined {
  if (effect.type === "Shield") return effect;
  if (effect.type !== "Proc") return undefined;
  for (const inner of effect.effects) if (inner.type === "Shield") return inner;
  return undefined;
}

/** Bare amounts that add up over every effect with one. */
const SUMMED: Record<string, (e: Effect) => number | undefined> = {
  damage: (e) => (e.type === "Damage" ? e.amount : undefined),
  heal: (e) => (e.type === "Heal" ? e.amount : undefined),
  total: (e) =>
    e.type === "DamageOverTime" || e.type === "HealOverTime"
      ? e.amount * pulsesOf(e)
      : e.type === "Mark"
        ? e.amount || undefined
        : undefined,
};

/** Every placeholder name a template may use (ADR 0121; the loader's list
 * in `crates/arena-sim/src/tooltip.rs`). */
export const PLACEHOLDER_NAMES: readonly string[] = [
  ...Object.keys(ABILITY),
  ...Object.keys(EFFECT),
];

/** A bare effect placeholder's value: a sum, the categories of every
 * blow, the first lasting effect's time (else a move's), or the first. */
function bare(name: string, spell: SpellRow, context: TooltipContext): string | undefined {
  // Damage and healing over time never add up (the loader refuses it too).
  if (
    name === "total" &&
    spell.effects.some((e) => e.type === "DamageOverTime") &&
    spell.effects.some((e) => e.type === "HealOverTime")
  )
    throw new Error(`${spell.id}: {total} mixes damage and healing over time; name one`);
  const sum = SUMMED[name];
  if (sum) {
    const amounts = spell.effects.map(sum).filter((n): n is number => n !== undefined);
    return amounts.length ? formatAmount(amounts.reduce((a, b) => a + b, 0)) : undefined;
  }
  if (name === "category") {
    const all = distinct(spell.effects.flatMap(categoriesOf));
    return all.length ? listed(all) : undefined;
  }
  if (name === "dispel" && spell.dispel) return dispelWord(spell.dispel);
  const ordered =
    name === "duration"
      ? [...spell.effects.filter((e) => !isMove(e)), ...spell.effects.filter(isMove)]
      : spell.effects;
  for (const effect of ordered) {
    const value = EFFECT[name](effect, spell, context);
    if (value !== undefined) return value;
  }
  return undefined;
}

/** One placeholder's value: `name` or `name.N` (effect N, from 1). Throws
 * on an unknown name, an index on an ability placeholder, or an index past
 * the effects; undefined when the spell lacks the value. */
function placeholder(token: string, spell: SpellRow, context: TooltipContext) {
  const [name, digits] = token.split(".");
  if (ABILITY[name]) {
    if (digits !== undefined)
      throw new Error(`${spell.id}: {${token}}: ${name} is the ability's, not an effect's`);
    return ABILITY[name](spell, context);
  }
  if (!EFFECT[name]) throw new Error(`${spell.id}: unknown tooltip placeholder {${token}}`);
  if (digits === undefined) return bare(name, spell, context);
  const effect = spell.effects[Number(digits) - 1];
  if (!/^[1-9][0-9]*$/.test(digits) || !effect)
    throw new Error(`${spell.id}: {${token}} names no effect of the spell`);
  return EFFECT[name](effect, spell, context);
}

/** `template` with each `{name}` or `{name.N}` replaced by the spell's
 * value. Throws on an unknown placeholder or one the spell has no value
 * for, as the loader refuses them, so a template that no longer fits its
 * data fails the tests rather than showing a blank. */
export function fillTooltip(
  template: string,
  spell: SpellRow,
  context: TooltipContext = contextFor(spell.class),
): string {
  // Braces only pair around a placeholder, as the loader checks.
  if (/[{}]/.test(template.replace(/\{[^{}]*\}/g, "")))
    throw new Error(`${spell.id}: a tooltip brace without its pair`);
  return template.replace(/\{([^{}]*)\}/g, (_, token: string) => {
    const value = placeholder(token, spell, context);
    if (value === undefined) throw new Error(`${spell.id}: no value for {${token}}`);
    return value;
  });
}

// ---- A description from the effects ---------------------------------

/** A control's verb: `Stuns`. */
const CONTROL_VERBS: Record<Of<"ApplyCC">["category"], string> = {
  Stun: "Stuns",
  Incapacitate: "Incapacitates",
  Fear: "Fears",
  Silence: "Silences",
  Root: "Roots",
  Disarm: "Disarms",
};

/** A percentage change: `raised by 20%` or `lowered by 30%`. */
const change = (percent: number) =>
  `${percent < 0 ? "lowered" : "raised"} by ${Math.abs(percent)}%`;

/** One sentence for an effect, or none for those a template must explain. */
/** An amount with a finisher's growth (ADR 0108) and a count scaling
 * (ADR 0098): `4,200, plus 900 for each of your Blight and Hobble on the
 * target, at most 5,700`. */
function grown(
  amount: number,
  spell: SpellRow,
  extra: { perSpent?: number; scale?: Of<"Damage">["scale"] },
): string {
  const parts: string[] = [];
  if (extra.perSpent && spell.spendAll) {
    const per = `${formatAmount(extra.perSpent)} per ${resourceLabel(spell.spendAll.resource)} spent`;
    parts.push(amount > 0 ? `${formatAmount(amount)} plus ${per}` : per);
  } else {
    parts.push(formatAmount(amount));
  }
  if (extra.scale) {
    const names = listed(extra.scale.auras.map((key) => spellRow(key).name));
    parts.push(
      `plus ${formatAmount(extra.scale.perAura)} for each of your ${names} on the target, at most ${formatAmount(extra.scale.max)}`,
    );
  }
  return parts.join(", ");
}

/** What an immunity keeps off (ADR 0104). */
const IMMUNE_TO: Record<Of<"Immunity">["to"][number], string> = {
  Damage: "damage",
  Harmful: "harmful effects",
  Control: "crowd control",
  RootsAndSlows: "roots and slows",
  InterruptsAndSilences: "interrupts and silences",
  Displacement: "displacement",
};

/** One sentence for an effect, or none for those a template must explain. */
function sentence(effect: Effect, spell: SpellRow, context: TooltipContext): string | undefined {
  const lasting = (ms: number) => ` for ${formatTime(ms)}`;
  switch (effect.type) {
    case "Damage":
      return `Deals ${grown(effect.amount, spell, effect)} ${listed(effect.categories)} damage.`;
    case "Heal":
      return `Heals for ${grown(effect.amount, spell, effect)}.`;
    case "DamageOverTime":
      return `Deals ${formatAmount(effect.amount * pulsesOf(effect))} ${listed(effect.categories)} damage over ${formatTime(effect.durationMs)}${effect.perSpent && spell.spendAll ? `, plus ${formatAmount(effect.perSpent)} a pulse per ${resourceLabel(spell.spendAll.resource)} spent` : ""}.`;
    case "HealOverTime":
      return `Heals for ${formatAmount(effect.amount * pulsesOf(effect))} over ${formatTime(effect.durationMs)}.`;
    case "ApplyCC":
      return `${CONTROL_VERBS[effect.category]}${lasting(effect.durationMs)}; ${breaksText(effect.breaks)}.`;
    case "MovementSpeed":
      return `Movement speed ${change(effect.percent)}${lasting(effect.durationMs)}.`;
    case "DamageDone":
      return `Damage dealt ${change(effect.percent)}${lasting(effect.durationMs)}.`;
    case "DamageTaken":
      return `Damage taken ${change(effect.percent)}${lasting(effect.durationMs)}.`;
    case "HealingDone":
      return `Healing done ${change(effect.percent)}${lasting(effect.durationMs)}.`;
    case "HealingTaken":
      return `Healing taken ${change(effect.percent)}${lasting(effect.durationMs)}.`;
    case "Shield":
      return `Absorbs ${absorbText(effect, context)} damage${lasting(effect.durationMs)}.`;
    case "Interrupt":
      return `Interrupts a cast and locks out its school for ${formatTime(effect.lockoutMs)}.`;
    case "Immunity": {
      const what = [
        ...effect.to.map((to) => IMMUNE_TO[to]),
        ...(effect.category ? [`${effect.category} damage`] : []),
      ];
      return `Immune to ${what.length ? listed(what) : "nothing"}${lasting(effect.durationMs)}.`;
    }
    case "Parry":
      return `Parries weapon blows from the front${lasting(effect.durationMs)}.`;
    case "Stealth":
      return "Enters stealth.";
    case "Link":
      return `Links you to the target${effect.durationMs ? lasting(effect.durationMs) : ""}.`;
    case "GainResource":
      return `Gains ${formatAmount(effect.amount)} ${resourceLabel(effect.resource)}.`;
    case "Cleanse": {
      const what = [
        ...effect.types.map(dispelWord),
        ...(effect.categories ?? []).map((category) => `${category} damage over time`),
        ...(effect.rootsAndSlows ? ["roots and slows"] : []),
      ];
      return what.length ? `Removes ${listed(what)} effects.` : "Removes harmful effects.";
    }
    case "Purge":
      return `Purges ${listed(effect.types.map(dispelWord))} buffs.`;
    case "BreakShields":
      return "Breaks every absorb shield.";
    case "Knockback":
      return `Knocks back ${formatDistance(effect.distanceMm)}.`;
    case "Pull":
      return `Pulls up to ${formatDistance(effect.distanceMm)}.`;
    case "Charge":
      return "Charges to the target.";
    case "Leap":
    case "Dash": {
      const mm = distanceOf(effect);
      return `${effect.type === "Leap" ? "Leaps" : "Dashes"}${mm !== undefined ? ` ${formatDistance(mm)}` : ""}.`;
    }
    case "Teleport":
      return "Teleports.";
    case "Summon":
      return `Summons ${effect.count} × ${unitName(effect.unit)}.`;
    case "CommandSummons":
      return `Commands your ${unitName(effect.unit)}.`;
    case "RemoveControls":
      return `Breaks ${listed(effect.controls.map((control) => control.toLowerCase()))} effects.`;
    case "ModifyAbilities":
      return `Changes your abilities${lasting(effect.durationMs)}.`;
    case "ReduceCooldown":
      return `${effect.reset ? "Resets" : "Shortens"} the cooldown of ${listed(effect.abilities.map((key) => spellRow(key).name))}.`;
    case "Conditional": {
      const then = effect.then.map((e) => sentence(e, spell, context)).filter(Boolean);
      const otherwise = effect.else.map((e) => sentence(e, spell, context)).filter(Boolean);
      if (!then.length && !otherwise.length) return undefined;
      return [
        then.length ? `When its condition holds: ${then.join(" ")}` : "",
        otherwise.length ? `Otherwise: ${otherwise.join(" ")}` : "",
      ]
        .filter(Boolean)
        .join(" ");
    }
    default:
      // Procs and the rarer rules need words a template gives.
      return undefined;
  }
}

/** A spell described from its data alone, for one without a template: a
 * sentence per effect the filler knows, then its area, a telegraph's delay
 * and a zone it leaves (ADR 0102). */
export function describeSpell(
  spell: SpellRow,
  context: TooltipContext = contextFor(spell.class),
): string {
  const parts = spell.effects
    .map((effect) => sentence(effect, spell, context))
    .filter((text): text is string => text !== undefined);
  if (spell.area) {
    const delay = spell.area.delayMs ? ` after ${formatTime(spell.area.delayMs)}` : "";
    parts.push(`Reaches ${areaText(spell.area, spell.relay)}${delay}.`);
    if (spell.area.zoneMs) parts.push(`Leaves a zone for ${formatTime(spell.area.zoneMs)}.`);
  }
  return parts.join(" ");
}

// ---- Openers, rules and facts -----------------------------------------

/** Whether a spell does nothing but open anchors (ADR 0117: Score the
 * Air) or raise a wall (ADR 0232): its area only names the point, so it
 * shows no radius or area. */
export function opensAnchorOnly(spell: SpellRow): boolean {
  return (
    spell.effects.length > 0 &&
    spell.effects.every((e) => e.type === "OpenAnchor" || e.type === "RaiseWall")
  );
}

/** How a ground spell is aimed, from the data (ADR 0101): "Ground target,
 * radius 5 m" ("Ground target" for one that only opens an anchor);
 * undefined for a spell cast at a unit or itself. */
export function groundTargetText(spell: SpellRow): string | undefined {
  if (spell.target !== "Ground" || spell.groundRadiusMm === null) return undefined;
  return opensAnchorOnly(spell)
    ? "Ground target"
    : `Ground target, radius ${formatDistance(spell.groundRadiusMm)}`;
}

/** Who a two-sided spell is cast at (ADR 0106): "Enemy or friendly
 * target"; undefined for a spell of one side. */
export function sidesText(spell: SpellRow): string | undefined {
  if (spell.target === "EnemyOrFriendly") return "Enemy or friendly target";
  if (spell.target === "EnemyOrFriendlyNotSelf") return "Enemy or friendly target, not yourself";
  return undefined;
}

/** A spell's cooldown rules from the data (ADR 0114): "Leaves Test
 * Quickdraw on cooldown for at least 3 s. Refunds its cost if the target
 * dies within 1 s."; undefined for a spell with none. Its charges are in
 * the Cooldown fact. */
export function cooldownRulesText(spell: SpellRow): string | undefined {
  const parts: string[] = [];
  if (spell.sharedCooldown) {
    const names = spell.sharedCooldown.abilities.map((key) => spellRow(key).name).join(", ");
    parts.push(
      `Leaves ${names} on cooldown for at least ${formatTime(spell.sharedCooldown.ms, "short")}`,
    );
  }
  if (spell.refundOnKill) {
    parts.push(
      `Refunds its cost if the target dies within ${formatTime(spell.refundOnKill.withinMs, "short")}`,
    );
  }
  return parts.length ? `${parts.join(". ")}.` : undefined;
}

/** A spell's whole description: its filled template (or how it is aimed and
 * a description from its effects), then its cooldown rules. A template says
 * who and where itself, and the facts give the area. */
export function spellDescription(
  spell: SpellRow,
  context: TooltipContext = contextFor(spell.class),
): string {
  const opener = groundTargetText(spell) ?? sidesText(spell);
  const body = spell.tooltip
    ? fillTooltip(spell.tooltip, spell, context)
    : describeSpell(spell, context);
  const rules = cooldownRulesText(spell);
  return [opener && !spell.tooltip ? `${opener}.` : "", body, rules ?? ""]
    .filter(Boolean)
    .join(" ");
}

/** A passive's text (ADR 0121): its own, or for one that only bears a
 * passive ability of its name (Brimming), that ability's tooltip filled;
 * undefined for a test passive with neither. */
export function passiveText(passive: Pick<PassiveRow, "text" | "ability">): string | undefined {
  if (passive.text !== undefined) return passive.text;
  return passive.ability ? spellDescription(spellRow(passive.ability)) : undefined;
}

export type SpellFact = { readonly label: string; readonly value: string };

/** What a cast costs (ADR 0108): resource, health and a finisher's spend,
 * each with its name from the data; `None` when free. */
export function costText(spell: SpellRow): string {
  const parts: string[] = [];
  if (spell.cost > 0 && spell.resource !== "None") parts.push(amountOf(spell.cost, spell.resource));
  if (spell.healthCost) parts.push(`${formatAmount(spell.healthCost)} health`);
  if (spell.spendAll)
    parts.push(
      `all ${resourceLabel(spell.spendAll.resource)} (at least ${formatAmount(spell.spendAll.min)})`,
    );
  return parts.length ? capital(parts.join(" + ")) : "None";
}

/** The Cast fact: how long a cast takes (`time`, "1.5 s" or "Instant"), and
 * whether it is off the global cooldown, from the data. */
export function castText(spell: SpellRow, time: string): string {
  if (spell.passive) return "Passive";
  return spell.gcd === "Off" ? `${time}, off the global cooldown` : time;
}

/** The facts block every spell tooltip shows, in one order: cost, cast,
 * cooldown, range and school, then for those that have them its area, the
 * dispel types of the auras it leaves and its diminishing returns. */
export function spellFacts(spell: SpellRow): SpellFact[] {
  const time = spell.channel
    ? `Channel ${formatTime(spell.castMs, "short")}, ${counted(spell.channel.pulses, "pulse")}`
    : spell.castMs > 0
      ? formatTime(spell.castMs, "short")
      : "Instant";
  let cooldown = spell.cooldownMs > 0 ? formatTime(spell.cooldownMs, "short") : "None";
  if (spell.charges !== undefined) cooldown += ` · ${counted(spell.charges, "charge")}`;
  // A toggle waits its own time once it ends, in place of the others (ADR 0146).
  if (spell.toggle) cooldown = `${formatTime(spell.toggle.cooldownMs, "short")} once it ends`;
  else if (spell.combatCooldownMs !== undefined)
    cooldown += `, ${formatTime(spell.combatCooldownMs, "short")} in combat`;
  const range =
    spell.target === "Self" || spell.rangeMm <= 0
      ? "Self"
      : (ABILITY.range(spell, { pool: 0 }) ?? "Self");
  const facts: SpellFact[] = [
    { label: "Cost", value: costText(spell) },
    { label: "Cast", value: castText(spell, time) },
    { label: "Cooldown", value: cooldown },
    { label: "Range", value: range },
    { label: "School", value: spell.school ?? "None" },
  ];
  if (spell.area && !opensAnchorOnly(spell))
    facts.push({ label: "Area", value: capital(areaText(spell.area, spell.relay)) });
  // Every aura names its type (ADR 0105): the effects' own, else the
  // ability's.
  // Every effect, a conditional branch's included; an aura a proc lays
  // counts too (Sun Tithe's Magic shield).
  const effects = leaves(spell.effects);
  const laid = effects.flatMap((e) => (e.type === "Proc" ? leaves(e.effects) : []));
  const auras = [...effects, ...laid].filter(lasts);
  const typed = auras
    .map((e) => ({ effect: e, type: e.dispel ?? spell.dispel }))
    .filter((entry): entry is { effect: Effect; type: NonNullable<typeof entry.type> } =>
      Boolean(entry.type),
    );
  const dispels = distinct(typed.map((entry) => entry.type));
  // One type for all: just the type. Several: each with what it covers
  // ("Magic (immunity), Cannot be dispelled (slow)"), so an undispellable
  // slow is not read as the whole spell's.
  if (dispels.length === 1) facts.push({ label: "Dispel", value: dispelLabel(dispels[0]) });
  else if (dispels.length > 1)
    facts.push({
      label: "Dispel",
      value: dispels
        .map((type) => {
          const covers = distinct(
            typed.filter((entry) => entry.type === type).map((entry) => auraNoun(entry.effect)),
          );
          return `${dispelLabel(type)} (${covers.join(" and ")})`;
        })
        .join(", "),
    });
  const kinds = distinct(effects.map(drOf).filter((kind): kind is string => kind !== undefined));
  if (kinds.length) facts.push({ label: "Diminishing returns", value: kinds.join(", ") });
  return facts;
}
