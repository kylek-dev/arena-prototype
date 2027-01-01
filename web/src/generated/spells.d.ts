// Generated from assets/data by crates/arena-sim/tests/spell_tables.rs (ARENA_WRITE_GENERATED=1 cargo test -p arena-sim --test spell_tables). Do not edit.

/** Every spell's stable id, in spell index order. */
export type SpellKey =
  | "sweeping_cut"
  | "crowd_pleaser"
  | "roar_of_the_stands"
  | "millwheel"
  | "decapitate"
  | "pommel_crack"
  | "skull_ringer"
  | "fistful_of_sand"
  | "heel_cutter"
  | "broadside"
  | "champions_guard"
  | "grit"
  | "victors_draught"
  | "headlong"
  | "vaulting_strike"
  | "unchained"
  | "serrated_draw"
  | "guardbreaker"
  | "champions_challenge"
  | "twinfang_cut"
  | "quiet_severance"
  | "hollow_rend"
  | "moonless_hour"
  | "umbral_double"
  | "twilight_reel"
  | "dusk_verdict"
  | "severed_word"
  | "hiltfall"
  | "shroud_the_eyes"
  | "nightburst"
  | "crescent_toss"
  | "pinned_shadows"
  | "become_the_dark"
  | "crossed_blades"
  | "feast_of_fear"
  | "shadeslip"
  | "draw_the_veil"
  | "moonrun"
  | "gloomscar"
  | "shade_pact"
  | "pall_of_night"
  | "anvil_blow"
  | "chainsweep"
  | "searbrand"
  | "molten_vigil"
  | "crucible_blow"
  | "sundown"
  | "chainbite"
  | "anvilfall"
  | "kiln_flash"
  | "shackle_wrap"
  | "hobbling_chain"
  | "chain_haul"
  | "slagskin"
  | "tempered_hide"
  | "ember_mend"
  | "chainvault"
  | "kindled_stride"
  | "slagburn"
  | "scour"
  | "burn_clean"
  | "rescue_chain"
  | "hearthring"
  | "sun_tithe"
  | "white_heat"
  | "pallid_bolt"
  | "soulwither"
  | "requiem_spike"
  | "reapers_crescent"
  | "gravetide"
  | "unleash_the_starved"
  | "carrion_bloom"
  | "hush_of_the_grave"
  | "clutching_dead"
  | "dread_visitation"
  | "choir_of_the_unburied"
  | "weight_of_years"
  | "gravemire"
  | "sealed_phylactery"
  | "ossuary_mantle"
  | "stitch_the_vessel"
  | "ashen_flight"
  | "funeral_march"
  | "hollow_brand"
  | "rend_the_ward"
  | "grave_wardens"
  | "hollow_host"
  | "bile_needle"
  | "toxic_dart"
  | "caustic_rupture"
  | "plague_bell"
  | "fume_flask"
  | "mercy_dose"
  | "throat_needle"
  | "rigor_dart"
  | "slumber_phial"
  | "choke_spores"
  | "numbroot_dart"
  | "resin_bloom"
  | "mithridate"
  | "waxed_coat"
  | "theriac"
  | "censer_vault"
  | "quicksilver_tonic"
  | "wasting_ague"
  | "lye_wash"
  | "purging_salts"
  | "quarantine_shroud"
  | "riftcaller_rift_bolt"
  | "score_the_air"
  | "sundering_lance"
  | "seam_collapse"
  | "seamrend"
  | "ashfall_breach"
  | "fold_shut"
  | "unthread"
  | "pocket_fold"
  | "elsewhere"
  | "soundless_rift"
  | "stretched_mile"
  | "repulse_seam"
  | "misplace"
  | "interstice"
  | "warp_mantle"
  | "reknit"
  | "stepthrough"
  | "frictionless"
  | "pare_away"
  | "crossing_seam"
  | "bent_haven"
  | "brimming"
  | "seedbloom"
  | "heartwood_mend"
  | "pack_oath"
  | "lichen_mantle"
  | "stand_over"
  | "briarcut"
  | "gnawing_brambles"
  | "sharp_bark"
  | "bowl_over"
  | "drowsing_pollen"
  | "bristling_howl"
  | "send_the_hound"
  | "heaving_roots"
  | "sink_to_the_roots"
  | "mossguard"
  | "sap_draught"
  | "trade_ground"
  | "loping_stride"
  | "gnaw_away"
  | "draw_out_the_venom"
  | "sheltering_canopy"
  | "harry_bite"
  | "vital_offering"
  | "crimson_font"
  | "red_wellspring"
  | "communion_of_blood"
  | "clotting_ward"
  | "opened_artery"
  | "vein_hook"
  | "arterial_surge"
  | "bursting_vessels"
  | "curdle"
  | "heartseize"
  | "bloodless_swoon"
  | "vertigo_bloom"
  | "leaden_veins"
  | "congealing_pool"
  | "ichor_carapace"
  | "coagulant_skin"
  | "reclaim_the_spilled"
  | "threadwalk"
  | "quickened_pulse"
  | "thinned_blood"
  | "shoulder_the_wound"
  | "kinbond"
  | "exchanged_hearts"
  | "lilting_rill"
  | "mounting_swell"
  | "brimwater"
  | "floodtide_canticle"
  | "breakwater_veil"
  | "drawn_ashore"
  | "saltlash"
  | "drowned_note"
  | "sunken_bell"
  | "shoalsleep_air"
  | "saltmouth"
  | "dragging_eddy"
  | "spindrift_ring"
  | "rolling_breaker"
  | "sink_beneath"
  | "nacre_mantle"
  | "freshet"
  | "wavecrest_glide"
  | "flowing_stride"
  | "clearwater_rinse"
  | "clearing_refrain"
  | "hollow_of_the_wave"
  | "pulse"
  | "rift_bolt"
  | "quell"
  | "mend"
  | "haft_strike"
  | "blight"
  | "wellspring"
  | "clout"
  | "slumber"
  | "dread"
  | "hush"
  | "thornbind"
  | "wrench"
  | "hobble"
  | "quicken"
  | "fervor"
  | "mark_of_ruin"
  | "bulwark"
  | "test_verdict"
  | "test_mercy"
  | "test_tend"
  | "test_melee_sap"
  | "test_nova"
  | "test_burst"
  | "test_cone"
  | "test_sweep"
  | "test_line"
  | "test_lance"
  | "test_chain"
  | "test_brand"
  | "test_reap"
  | "test_mend_ring"
  | "test_tithe"
  | "test_succor"
  | "test_ground_blast"
  | "test_ground_mend"
  | "test_ground_snare"
  | "test_ground_flare"
  | "test_ground_mire"
  | "test_ground_font"
  | "test_ground_eddy"
  | "test_ward"
  | "test_clot_ward"
  | "test_hide"
  | "test_sear"
  | "test_reopen"
  | "test_bled_thin"
  | "test_challenge"
  | "test_guardbreak"
  | "test_tithe_ward"
  | "test_venom"
  | "test_cleave"
  | "test_bash"
  | "test_pin"
  | "test_vanish"
  | "test_seal"
  | "test_interstice"
  | "test_antidote"
  | "test_unchain"
  | "test_guard"
  | "test_hex"
  | "test_gash"
  | "test_renew"
  | "test_rinse"
  | "test_salts"
  | "test_lye"
  | "test_pare"
  | "test_shoulder"
  | "test_shove"
  | "test_haul"
  | "test_rescue"
  | "test_vortex"
  | "test_rush"
  | "test_vault"
  | "test_ashen"
  | "test_blink"
  | "test_step"
  | "test_shadestep"
  | "test_misplace"
  | "test_crossing"
  | "test_hollow"
  | "test_chainvault"
  | "test_kick"
  | "test_command"
  | "test_sever"
  | "test_feast"
  | "test_offering"
  | "test_sink"
  | "test_brimming"
  | "test_crucible"
  | "test_raise"
  | "test_hands"
  | "test_unleash"
  | "test_wardens"
  | "test_ossuary"
  | "test_clutch"
  | "test_call_hound"
  | "test_send"
  | "test_relay_mend"
  | "test_bowl"
  | "test_oath"
  | "test_trade"
  | "test_rise"
  | "test_gnaw"
  | "test_umbral"
  | "test_bloom"
  | "test_veil"
  | "test_shroud"
  | "test_ambush"
  | "test_dusk"
  | "test_kinbond"
  | "test_communion"
  | "test_shade_pact"
  | "test_stand_over"
  | "test_hearts"
  | "test_vein_hook"
  | "test_threadwalk"
  | "test_retort"
  | "test_drill"
  | "test_quarantine"
  | "test_rally"
  | "test_bell"
  | "test_quickdraw"
  | "test_lunge"
  | "test_reflexes"
  | "test_millwheel"
  | "test_floodtide"
  | "test_wake"
  | "test_draught"
  | "test_fever"
  | "test_rupture"
  | "test_toll"
  | "test_score"
  | "test_collapse"
  | "test_rift"
  | "test_rend"
  | "test_hold"
  | "test_startle"
  | "test_swoon"
  | "test_howl"
  | "test_flask"
  | "test_iron_ward"
  | "test_shatter"
  | "test_wound"
  | "test_reel"
  | "test_shadow_ward"
  | "test_strike"
  | "test_wither"
  | "test_kindled"
  | "test_omens"
  | "test_omen_gift"
  | "test_omen"
  | "test_omen_bolt"
  | "test_omen_brand"
  | "test_omen_tithe"
  | "test_scald"
  | "test_scald_blow"
  | "test_scald_sweep"
  | "test_knell"
  | "test_coldeye"
  | "test_boneward"
  | "test_scorch"
  | "test_vigil"
  | "test_vent"
  | "test_rot"
  | "test_spike"
  | "test_shard"
  | "test_dread"
  | "test_dirge"
  | "test_temper"
  | "test_gloam"
  | "test_pallor"
  | "test_cut"
  | "test_stoke"
  | "test_scute"
  | "test_lookout"
  | "test_tether"
  | "test_maw"
  | "test_pike"
  | "test_mire"
  | "test_wall"
  | "break_free";

export type DamageCategory =
  | "Physical"
  | "Shadow"
  | "Poison"
  | "Blood"
  | "Nature"
  | "Pet"
  | "Radiant"
  | "Arcane"
  | "Water";
/** When damage breaks a control (ADR 0118): never, on any blow, or once the
 * unit has taken `percent` of its health after the first `graceMs`. With
 * `periodicPercent`, damage over time breaks it only once it has struck that
 * share of the unit's health (the user's decision 2026-12-21). */
export type ControlBreaks =
  | { readonly type: "Never" }
  | { readonly type: "AnyDamage"; readonly periodicPercent?: number }
  | {
      readonly type: "Threshold";
      readonly percent: number;
      readonly graceMs: number;
      readonly periodicPercent?: number;
    };
export type ControlKind = "Stun" | "Incapacitate" | "Fear" | "Silence" | "Root" | "Disarm";
/** A diminishing returns kind (ADR 0098): controls of one kind share a
 * counter; "Displacement" is knockbacks, pulls and enemy teleports. */
export type DrKind = ControlKind | "Displacement";
/** What an ability is still usable through (ADR 0104): a control that
 * stops casts, or "Lockout": an interrupt's lock on any school, its own
 * included (ADR 0107). */
export type Hindrance = "Stun" | "Incapacitate" | "Fear" | "Silence" | "Lockout";
/** An aura's dispel type (ADR 0105); "None": nothing dispels it. A buff
 * is "Magic" or "None". */
export type DispelType = "Magic" | "Poison" | "Curse" | "Bleed" | "None";

/** A count scaling (ADR 0098): `perAura` more for each of `auras` (ability
 * ids) that has the caster's aura on the target, at most `max` in all. */
export type AmountScale = {
  readonly perAura: number;
  readonly auras: readonly SpellKey[];
  readonly max: number;
};

/** What a buff gives one ability it names by itself (ADR 0231). */
export interface AbilityChange {
  readonly ability: SpellKey;
  readonly instant?: true;
  readonly amountPercent?: number;
  readonly costPercent?: number;
  /** It neither waits for its cooldown nor starts it. */
  readonly noCooldown?: true;
  /** Its `conditions` need not hold. */
  readonly noConditions?: true;
  readonly splash?: { readonly radiusMm: number; readonly maxTargets: number; readonly percent: number; readonly bearing?: SpellKey };
}

/** A cast gate or a `Conditional` effect's test (ADR 0098). */
export type SpellCondition =
  | { readonly type: "TargetHealthAbove" | "TargetHealthBelow"; readonly percent: number }
  | { readonly type: "TargetHasAura" | "TargetLacksAura"; readonly ability: SpellKey; readonly own: boolean }
  | { readonly type: "CasterHasAura"; readonly ability: SpellKey }
  | { readonly type: "TargetStunned" | "TargetLostControl" | "TargetSlowedOrRooted" }
  /* Stealth (ADR 0112): the caster is stealthed; the caster stands in the
   * target's rear half (not a cast gate). */
  | { readonly type: "CasterStealthed" | "CasterBehind" | "IsCastTarget" }
  /* The caster bears a modifier of this ability (ADR 0114); only a
   * `Conditional`'s own condition. */
  | { readonly type: "Empowered" }
  | { readonly type: "CasterSummons"; readonly unit: string; readonly atLeast: number; readonly atMost?: number }
  /* How much of a resource the caster holds; an effect's reads it before
   * the cast pays. */
  | { readonly type: "CasterResource"; readonly resource: string; readonly atLeast: number; readonly atMost?: number }
  | { readonly type: "SummonWithin"; readonly unit: string; readonly withinMm: number }
  | { readonly type: "Any" | "All"; readonly conditions: readonly SpellCondition[] };

/** Effects a shield fires on its caster or its bearer when damage drains it
 * (`onDepleted`) or an effect strips it (`onRemoved`), ADR 0103. */
export type ShieldTrigger = {
  readonly to: "Caster" | "Bearer";
  readonly effects: readonly SpellEffectData[];
};

/** One effect as the class file writes it; times in milliseconds. */
export type SpellEffectData = (
  | {
      readonly type: "Damage";
      readonly amount: number;
      readonly categories: readonly DamageCategory[];
      readonly scale?: AmountScale;
      /** Added per point a finisher spends (ADR 0108). */
      readonly perSpent?: number;
      /** Its own school, over the ability's (ADR 0107). */
      readonly school?: string;
      /** Percent of the damage dealt that heals the caster (ADR 0113). */
      readonly leechPercent?: number;
    }
  | {
      readonly type: "Heal";
      readonly amount: number;
      readonly scale?: AmountScale;
      readonly perSpent?: number;
    }
  | {
      readonly type: "DamageOverTime";
      readonly amount: number;
      readonly durationMs: number;
      readonly tickIntervalMs: number;
      readonly categories: readonly DamageCategory[];
      /** Added to each pulse per point a finisher spends (ADR 0108). */
      readonly perSpent?: number;
      readonly school?: string;
      /** Never takes the last health (ADR 0108). */
      readonly nonLethal?: true;
      /** Each pulse is this percent of its bearer's maximum health, in
       * place of `amount` (ADR 0231). */
      readonly healthPercent?: number;
    }
  | {
      readonly type: "HealOverTime";
      readonly amount: number;
      readonly durationMs: number;
      readonly tickIntervalMs: number;
    }
  | {
      readonly type: "ApplyCC";
      readonly category: ControlKind;
      readonly durationMs: number;
      /** Timed from the landing of the move it rides with (ADR 0106). */
      readonly afterMove?: true;
      /** A finisher's steps: spending at least `atLeast` adds `addMs`, the highest step reached (ADR 0108). */
      readonly perSpentSteps?: readonly { readonly atLeast: number; readonly addMs: number }[];
      /** When damage breaks it: its category's default or its own (ADR 0118). */
      readonly breaks: ControlBreaks;
      /** The diminishing returns kind it counts towards (ADR 0098). */
      readonly dr: DrKind;
    }
  | {
      /** Another ability's aura, as that ability lands it (ADR 0118). */
      readonly type: "ApplyAura";
      readonly ability: SpellKey;
      readonly effect: number;
    }
  | {
      readonly type: "MovementSpeed";
      readonly percent: number;
      readonly durationMs: number;
      /** Only for steps away from its caster, in an arc this wide (ADR
       * 0231). */
      readonly fleeingDegrees?: number;
    }
  | {
      readonly type: "DamageDone" | "DamageTaken";
      readonly percent: number;
      readonly durationMs: number;
      /** Only blows of this category count (ADR 0103). */
      readonly category?: DamageCategory;
      /** Blows to (done) or from (taken) the aura's caster do not count. */
      readonly exceptCaster?: boolean;
      /** A `DamageDone` that leaves this ability's blows alone (Seamrend
       * and Fold Shut). */
      readonly exceptAbility?: SpellKey;
      /** A `DamageTaken`'s own school, over the ability's (ADR 0107 as
       * amended in Sunwarden step a: Crucible Blow's Radiant debuff). */
      readonly school?: string;
    }
  | {
      readonly type: "HealingDone";
      readonly percent: number;
      readonly durationMs: number;
      /** `percent` more per full `everyPercent` of health missing, at most
       * `maxPercent` (ADR 0103). */
      readonly missingHealth?: {
        readonly everyPercent: number;
        readonly percent: number;
        readonly maxPercent: number;
      };
    }
  | {
      readonly type: "HealingTaken";
      readonly percent: number;
      readonly durationMs: number;
      /** Longest a spread copy lasts (slice 1.13). */
      readonly spreadMaxMs?: number;
    }
  | {
      readonly type: "Shield";
      readonly amount: number;
      readonly durationMs: number;
      readonly scale?:
        | { readonly type: "CasterMaxHealth" | "TargetMaxHealth" | "CasterMissingHealth"; readonly percent: number }
        | { readonly type: "PerSummon"; readonly percentPer: number; readonly maxPercent: number }
        /** Percent of the amount of the event that fired its proc (ADR 0114). */
        | { readonly type: "Trigger"; readonly percent: number };
      /** "Add" tops the caster's shield up; absent, a recast starts it over. */
      readonly stack?: "Add";
      /** The most it holds, in percent of the bearer's maximum health. */
      readonly maxPercent?: number;
      readonly onDepleted?: ShieldTrigger;
      readonly onRemoved?: ShieldTrigger;
    }
  | {
      readonly type: "Cleanse";
      readonly types: readonly DispelType[];
      readonly categories?: readonly DamageCategory[];
      readonly rootsAndSlows?: true;
      /** false: it leaves crowd control (roots excepted with rootsAndSlows). */
      readonly includeControl?: false;
      readonly max?: number;
      readonly order?: "Random" | "Newest" | "Oldest";
      readonly transferPercent?: number;
      /** A transfer that moves healing reductions too (never a plain
       * cleanse). */
      readonly includeHealingReduction?: true;
      readonly onEach?: readonly ShieldTrigger[];
    }
  | {
      readonly type: "Purge";
      /** The buff types it takes (a buff is "Magic" or "None"). */
      readonly types: readonly DispelType[];
      readonly priority: readonly ("Shields" | "HealsOverTime" | "Buffs")[];
      readonly max?: number;
      readonly order?: "Random" | "Newest" | "Oldest";
      readonly onEach?: readonly ShieldTrigger[];
    }
  | {
      /** Breaks every absorb shield on the target, whatever its dispel
       * type: not a dispel (ADR 0105). */
      readonly type: "BreakShields";
    }
  | { readonly type: "RefreshAura"; readonly ability: SpellKey }
  | {
      /** Takes the caster's auras of `ability` off the target and deals the
       * damage their pulses had left at once, at `percent` of it (ADR
       * 0116). */
      /** A debuff other effects look for; with an amount it deals that and
       * `percent` of its caster's damage meanwhile as it ends (ADR 0231). */
      readonly type: "Mark";
      readonly durationMs: number;
      readonly amount?: number;
      readonly percent?: number;
      readonly categories?: readonly DamageCategory[];
      /** What a dispel of it gives its caster. */
      readonly onDispel?: readonly SpellEffectData[];
    }
  | {
      readonly type: "ConsumeAura";
      readonly ability: SpellKey;
      readonly percent: number;
    }
  | {
      /** An event trigger (ADR 0114): an aura for `durationMs`, or without
       * one a passive ability's always-on proc. */
      readonly type: "Proc";
      readonly on:
        | "OnHitTaken"
        | "OnDamageDealt"
        | "OnParry"
        | "OnControlLanded"
        | "OnInterrupt"
        | "OnPetHit"
        | "OnExpire"
        | "OnBeat"
        | "OnAllyLow";
      readonly durationMs?: number;
      /** Who its effects reach (absent: its bearer). */
      readonly to?: "Other" | "LowestHealthAlly" | "LowestHealthAllyNotSelf";
      readonly rangeMm?: number;
      /** `OnAllyLow`: the share of health the ally falls below. */
      readonly belowPercent?: number;
      readonly abilities?: readonly SpellKey[];
      readonly category?: DamageCategory;
      readonly units?: readonly string[];
      readonly order?: "Free" | "Attack" | "Guard" | "Hold";
      /** Not pulses of damage over time. */
      readonly direct?: true;
      readonly whileAura?: SpellKey;
      readonly unlessAura?: SpellKey;
      /** Its internal cooldown. */
      readonly cooldownMs?: number;
      /** How often an event fires it (absent: always). */
      readonly chancePercent?: number;
      /** Once per other unit for each aura. */
      readonly oncePerUnit?: true;
      readonly effects: readonly SpellEffectData[];
    }
  | {
      /** A buff changing its bearer's abilities (ADR 0114): those named or
       * tagged, or every one when it names neither. */
      readonly type: "ModifyAbilities";
      readonly durationMs: number;
      readonly abilities?: readonly SpellKey[];
      readonly tags?: readonly string[];
      readonly resource?: string;
      readonly instant?: true;
      readonly amountPercent?: number;
      readonly costPercent?: number;
      readonly cooldownMs?: number;
      readonly splash?: { readonly radiusMm: number; readonly maxTargets: number; readonly percent: number; readonly bearing?: SpellKey };
      readonly payHealthIn?: { readonly resource: string; readonly perPercent: number };
      /** A faster pulse or a longer reach for its abilities' spreading
       * (ADR 0116). */
      readonly spread?: { readonly everyMs?: number; readonly radiusMm?: number };
      /** A choice: what each ability it names gets by itself (ADR 0231). */
      readonly each?: readonly AbilityChange[];
    }
  | {
      /** Shortens or ends cooldowns (ADR 0114). */
      readonly type: "ReduceCooldown";
      readonly abilities: readonly SpellKey[];
      readonly byMs?: number;
      readonly reset?: true;
    }
  | { readonly type: "GainResource"; readonly resource: string; readonly amount: number }
  | {
      readonly type: "ResourceRates";
      readonly resource: string;
      readonly durationMs: number;
      readonly gainPercent: number;
      readonly regenPercent: number;
      readonly pauseDecay: boolean;
      /** Costs and decay leave at least this much (ADR 0231). */
      readonly minHeld?: number;
    }
  /* One pulse of the caster's damage over time at once (ADR 0231). */
  | { readonly type: "TickAura"; readonly ability: SpellKey }
  /* A stance: on until cast again (ADR 0231). */
  | { readonly type: "Stance" }
  | {
      /** A counter with levels (ADR 0231): each list holds one percent a
       * level; the aura's amount is its points, `perLevel` a level. */
      readonly type: "Levels";
      readonly max: number;
      readonly perLevel: number;
      /** Gone this long after its last gain (absent: never). */
      readonly durationMs?: number;
      readonly castSpeedPercent?: readonly number[];
      readonly damageDonePercent?: readonly number[];
      readonly shieldPercent?: readonly number[];
      /** What abilities get besides at the highest level. */
      readonly top?: readonly AbilityChange[];
    }
  | { readonly type: "Interrupt"; readonly lockoutMs: number }
  | {
      readonly type: "Immunity";
      readonly durationMs: number;
      /** What the bearer is immune to (ADR 0104). */
      readonly to: readonly ("Damage" | "Harmful" | "Control" | "RootsAndSlows" | "Displacement")[];
      /** Immune to damage of this one category. */
      readonly category?: DamageCategory;
      readonly untargetable?: true;
      readonly cannotCast?: true;
      readonly cannotMove?: true;
      readonly pausePeriodic?: true;
      readonly cancelOnRecast?: true;
      readonly endsOnHostile?: true;
    }
  | { readonly type: "Parry"; readonly durationMs: number; readonly arcDegrees: number }
  | {
      readonly type: "Stealth";
      /** Drawn out of combat; absent: until broken (ADR 0112). */
      readonly durationMs?: number;
      /** Drawn in combat. */
      readonly combatDurationMs: number;
      /** Enemies within this see and may target the bearer. */
      readonly detectionMm: number;
      /** Damage taken this soon does not break it. */
      readonly graceMs: number;
      /** Movement change in percent (negative slows). */
      readonly speedPercent: number;
    }
  | {
      readonly type: "Link";
      /** Absent: until broken (ADR 0113). */
      readonly durationMs?: number;
      /** It breaks when its ends stay farther apart than this for this long. */
      readonly leash?: { readonly rangeMm: number; readonly breakMs: number };
      /** The caster's link of this ability is on one unit at a time. */
      readonly onePerCaster?: true;
      /** A share of every blow on the bearer moved to another unit. */
      readonly redirect?: {
        readonly percent: number;
        readonly stage: "BeforeReductions" | "AfterReductions";
        readonly to: "Caster" | "Companion";
      };
      /** Blows split evenly across the linked units in reach. */
      readonly share?: true;
      /** Percent of the caster's heals that echo to the other linked units. */
      readonly echoPercent?: number;
      readonly reachMm?: number;
      /** Healing past full flows across the bond. */
      readonly overheal?: true;
    }
  | { readonly type: "SwapHealth"; readonly mode: "Values" | "Percent" }
  | {
      readonly type: "RemoveControls";
      readonly controls: readonly ControlKind[];
      readonly slows?: true;
    }
  | { readonly type: "RemovePeriodicDamage"; readonly category?: DamageCategory }
  /* Movement (ADR 0106): a timed move has a speed or a duration. */
  | {
      readonly type: "Knockback";
      readonly from: "Caster" | "Centre" | "Facing";
      readonly distanceMm: number;
      readonly speedMmPerS?: number;
      readonly durationMs?: number;
    }
  | {
      readonly type: "Pull";
      readonly to: "Caster" | "CasterFront" | "Centre";
      readonly distanceMm: number;
      readonly stopMm?: number;
      readonly speedMmPerS?: number;
      readonly durationMs?: number;
    }
  | {
      readonly type: "Charge";
      readonly stopMm?: number;
      readonly speedMmPerS?: number;
      readonly durationMs?: number;
      /** false: usable while rooted. */
      readonly blockedByRoot?: false;
    }
  | {
      readonly type: "Leap" | "Dash";
      /** A leap's: the ground point, the movement direction or the target
       * (ADR 0111). */
      readonly to?: "Point" | "Movement" | "Target";
      readonly stopMm?: number;
      /** ADR 0111: the caster's companion leaps. */
      readonly by?: "Companion";
      readonly distanceMm?: number;
      readonly standing?: "Backward";
      readonly speedMmPerS?: number;
      readonly durationMs?: number;
      readonly blockedByRoot?: false;
      readonly untargetable?: true;
    }
  | {
      readonly type: "Teleport";
      readonly to: "Point" | "Forward" | "BehindTarget" | "BesideTarget" | "Companion" | "Anchor";
      readonly distanceMm?: number;
      readonly offsetMm?: number;
      /** true: refused while rooted. */
      readonly blockedByRoot?: true;
    }
  | {
      readonly type: "TeleportTarget";
      readonly offsetMm: number;
      /** ADR 0117: onto the newest anchor the ability finds. */
      readonly to?: "Anchor";
    }
  | {
      /** Opens one of the caster's ground anchors (ADR 0117). */
      readonly type: "OpenAnchor";
      readonly anchor: string;
      readonly at: "Point" | "Caster" | "Target";
    }
  | {
      /** Raises a wall across the aim at the point (ADR 0232). */
      readonly type: "RaiseWall";
      readonly widthMm: number;
      readonly heightMm: number;
      readonly riseMs: number;
      readonly durationMs: number;
      /** Damage that breaks it; 0 for one nothing breaks. */
      readonly health: number;
      readonly blocksWalking: boolean;
      readonly blocksSight: boolean;
    }
  | {
      readonly type: "Swap";
      readonly blockedByRoot?: true;
      /** ADR 0111: with the caster's companion. */
      readonly with?: "Companion";
    }
  | {
      /** Raises `count` of a unit of `UNITS` (ADR 0110). */
      readonly type: "Summon";
      readonly unit: string;
      readonly count: number;
      readonly at: "Caster" | "Target" | "Point";
      /** What each costs; one not paid for does not rise. */
      readonly cost?: { readonly resource: string; readonly amount: number };
      /** With an area, the fewest that rise in all when it picks anyone. */
      readonly minTotal?: number;
    }
  | {
      /** Orders the caster's units (ADR 0110). */
      readonly type: "CommandSummons";
      readonly unit: string;
      readonly order: "Attack" | "Guard" | "Hold" | "ByTarget";
      /** 0: until replaced (a companion's, ADR 0111). */
      readonly durationMs: number;
      readonly swingPercent?: number;
      readonly max?: number;
      /** Only units within this of the target (ADR 0111). */
      readonly withinMm?: number;
      /** A guard's mark on the ally: the guard ends once it goes. */
      readonly mark?: boolean;
    }
  | {
      readonly type: "Conditional";
      readonly condition: SpellCondition;
      readonly then: readonly SpellEffectData[];
      readonly else: readonly SpellEffectData[];
    }) & {
  /** Its own dispel type, over the ability's (ADR 0105). */
  readonly dispel?: DispelType;
};

/** One ability of the combat data (docs/ABILITIES.md); times in ms, ranges in mm. */
export type SpellRow = {
  readonly id: SpellKey;
  /** Its spell index: the wire's and the engine's number for it. */
  readonly index: number;
  readonly name: string;
  /** Its painted icon (ADR 0120): `assets/icons/spells/<icon>-{128,256}.webp`;
   * null for a test spell without one, which shows a text symbol. */
  readonly icon: string | null;
  /** The class file that defines it; null for a shared ability every
   * playable class has (ADR 0104). */
  readonly class: string | null;
  /** "FriendlyNotSelf": a friend, never the caster (ADR 0100); "Ground": a
   * point on the floor (ADR 0101); "BondPartner": the caster's bond
   * partner, whatever the cast names (ADR 0113). */
  readonly target:
    | "Enemy"
    | "Friendly"
    | "FriendlyNotSelf"
    | "EnemyOrFriendly"
    | "EnemyOrFriendlyNotSelf"
    | "Self"
    | "Ground"
    | "BondPartner";
  /** A resource of the class that defines it, or "None". */
  readonly resource: string;
  readonly cost: number;
  /** Health it costs, paid as it completes; never lethal (ADR 0108). */
  readonly healthCost?: number;
  /** A finisher: spends all of a resource, at least `min` (ADR 0108). */
  readonly spendAll?: {
    readonly resource: string;
    readonly min: number;
    readonly refund?: { readonly resource: string; readonly amount: number; readonly per: number };
  };
  /** A passive's auras, held by a threshold, never cast (ADR 0108). */
  readonly passive?: true;
  readonly castMs: number;
  readonly cooldownMs: number;
  readonly gcd: "Normal" | "Off" | "Custom";
  readonly gcdMs: number | null;
  readonly rangeMm: number;
  /** The nearest a target or point may be (ADR 0106), in mm; 0 is none. */
  readonly minRangeMm: number;
  /** A ground spell's circle radius at its point (`AtPoint`, ADR 0101), in
   * mm; null for every other spell. */
  readonly groundRadiusMm: number | null;
  readonly castWhileMoving: boolean;
  /** Its spell school (ADR 0107), an id of `SCHOOLS`; null for a
   * schoolless ability, which no lockout stops. */
  readonly school: string | null;
  /** A weapon blow (ADR 0099): a disarm stops it, a silence does not. */
  readonly weapon: boolean;
  /** The dispel type of the auras it leaves (ADR 0105), unless an effect
   * names its own; "None" when nothing dispels them; null when the data
   * names none (each aura's effect does, or it leaves none). */
  readonly dispel: DispelType | null;
  /** Crowd control, or its school's lockout, that does not stop it (ADR 0104, ADR 0107). */
  readonly usableWhile: readonly Hindrance[];
  /** Cast gates: every one must hold (ADR 0098). */
  readonly conditions: readonly SpellCondition[];
  /** What it needs or spends of the caster's units (ADR 0110). */
  readonly summons?: {
    readonly unit: string;
    readonly atLeast: number;
    /** Most consumed; "all" for every one. */
    readonly consume: number | "all";
    /** Its effects on the caster land on these units too. */
    readonly share?: true;
  };
  /** Using it keeps the caster's stealth (ADR 0112). */
  readonly keepsStealth?: true;
  /** Instant while the caster is stealthed (ADR 0112). */
  readonly instantInStealth?: true;
  /** Its cooldown when cast in combat (ADR 0112). */
  readonly combatCooldownMs?: number;
  /** Its bearer may never cancel its buffs (ADR 0146). */
  readonly noCancel?: true;
  /** Pressed again in its own stealth it leaves it, once the stealth has
   * lasted `afterMs`, then waits `cooldownMs`; its slot shows `icon` (an
   * icon another ability paints) or its own, marked active (ADR 0146). */
  readonly toggle?: {
    readonly afterMs: number;
    readonly cooldownMs: number;
    readonly icon: string | null;
  };
  /** Words that ability modifiers name it by (ADR 0114). */
  readonly tags?: readonly string[];
  /** Uses held at once, each recharging over `cooldownMs` (ADR 0114). */
  readonly charges?: number;
  /** Starts these abilities' cooldowns, at least `ms` (ADR 0114). */
  readonly sharedCooldown?: { readonly abilities: readonly SpellKey[]; readonly ms: number };
  /** Its cost comes back if its target dies this soon (ADR 0114). */
  readonly refundOnKill?: { readonly withinMs: number };
  /** Once per such aura, ignores its cooldown at a unit bearing the
   * caster's aura of this ability (ADR 0114). */
  readonly freeAtAura?: SpellKey;
  /** A channel (ADR 0115): `castMs` long, its effects acting `pulses`
   * times evenly over it, the caster walking at `movePercent` of its speed
   * (when it may walk), its area following the caster or staying where it
   * began, and `onComplete` once only after a full run. */
  readonly channel?: {
    readonly pulses: number;
    readonly movePercent: number;
    readonly follow: boolean;
    readonly onComplete: readonly SpellEffectData[];
  };
  /** A spreading strain (ADR 0116): every `everyMs` its debuffs copy
   * themselves from each enemy bearing them to the nearest other enemy
   * within `radiusMm` in sight, while fewer than `maxHosts` bear them; a
   * copy keeps at most `copyMaxMs`. */
  readonly spread?: {
    readonly everyMs: number;
    readonly radiusMm: number;
    readonly maxHosts: number;
    readonly copyMaxMs?: number;
  };
  /** Cast again while its aura has at most `withinMs` left, it adds its
   * full duration to that and gives the caster `effects`. */
  readonly renew?: { readonly withinMs: number; readonly effects: readonly SpellEffectData[] };
  /** While its aura is on an enemy, each point of `resource` its caster
   * spends on that enemy hits it again for `damage` (ADR 0231). */
  readonly onSpent?: { readonly resource: string; readonly damage: number };
  /** Cast at an enemy in the caster's ground zone of `zone`, its damage
   * also reaches others in it at `percent` (ADR 0231). */
  readonly zoneShare?: { readonly zone: SpellKey; readonly percent: number; readonly maxTargets: number };
  /** Uses the caster's ground anchors of `kind` (ADR 0117): the newest or
   * all of them within `withinMm` (0: any) of the caster or the target,
   * closing those used with `consume`, refused without one if `required`. */
  readonly anchor?: {
    readonly kind: string;
    readonly pick: "Newest" | "All";
    readonly withinMm: number;
    readonly from: "Caster" | "Target";
    readonly consume: boolean;
    readonly required: boolean;
  };
  /** Resolved through the caster's companion (ADR 0111): always, or as a
   * fallback within `rangeMm` of it. */
  readonly relay?: {
    readonly unit: string;
    readonly mode: "Always" | "Fallback";
    readonly rangeMm?: number;
  };
  /** The units its effects reach instead of the target alone (ADR 0100). */
  readonly area?: SpellArea;
  /** Its tooltip text with `{placeholders}` (ADR 0121), filled by
   * `fillTooltip`; absent: the page describes it from its effects. */
  readonly tooltip?: string;
  readonly effects: readonly SpellEffectData[];
};

/** An ability's area (ADR 0100): its shape, whose units ("Allies" has the
 * caster), the most it affects, a telegraph's delay and a lasting zone's
 * time (ADR 0102); distances in mm. */
export type SpellArea = {
  readonly shape:
    | { readonly type: "AroundCaster" | "AroundTarget" | "AtPoint" | "AroundAnchors"; readonly radiusMm: number }
    | { readonly type: "Cone"; readonly radiusMm: number; readonly angleDegrees: number; readonly aim: "Facing" | "Target" }
    | { readonly type: "Line"; readonly lengthMm: number; readonly widthMm: number; readonly aim: "Facing" | "Target" }
    | { readonly type: "Chain"; readonly jumpRadiusMm: number }
    | { readonly type: "AroundSummon"; readonly unit: string; readonly radiusMm: number };
  readonly affects: "Enemies" | "Allies" | "Both";
  readonly maxTargets: number;
  readonly delayMs?: number;
  readonly zoneMs?: number;
  /** How often a zone's `Tick` rules act (ADR 0102), for the tooltip's
   * `{zone_each}` (ADR 0121). */
  readonly zoneIntervalMs?: number;
  /** `maxTargets` caps allies and enemies apart (a `Both` zone: Bent
   * Haven). */
  readonly perSide?: boolean;
  /** Every effect of the zone's rules (ADR 0102), for the tooltip's
   * `{zone_percent}` (ADR 0121). */
  readonly zoneEffects?: readonly SpellEffectData[];
};

/** One ground anchor kind (ADR 0117); its index in `ANCHORS` is its number
 * on the wire. */
export type AnchorRow = {
  readonly id: string;
  readonly index: number;
  readonly name: string;
  /** The class file that defines it. */
  readonly class: string;
  /** How long one lasts. */
  readonly lifetimeMs: number;
  /** Most of the kind one owner holds; one more closes the oldest. */
  readonly cap: number;
  /** Abilities that raise `cap` by `add` while their aura is on the owner
   * (Seamrend's third Tear). */
  readonly capRaisedBy: readonly { readonly ability: SpellKey; readonly add: number }[];
};

/** One unit of the registry (ADR 0110); its index in `UNITS` is its number
 * on the wire. */
export type UnitRow = {
  readonly id: string;
  readonly index: number;
  readonly name: string;
  /** The class file that defines it. */
  readonly class: string;
  readonly maxHealth: number;
  readonly lifetimeMs: number;
  readonly cap: number;
  /** Farthest it strays from its owner; a mirror fades once its unit is
   * farther than this from the owner (ADR 0111). */
  readonly leashMm: number;
  /** A visual id for the client (a placeholder until it has a model). */
  readonly model: string;
  /** A persistent companion: it regrows this long after it is killed
   * (ADR 0111). */
  readonly regrowMs?: number;
  /** Enemies cannot target it (ADR 0111). */
  readonly untargetable?: true;
  /** Its share of each blow on an ally it guards (ADR 0113). */
  readonly guard?: {
    readonly percent: number;
    readonly stage: "BeforeReductions" | "AfterReductions";
    /** Only guards this near the ally take a share. */
    readonly rangeMm: number;
  };
  /** A mirror's share of its owner's damage it repeats (ADR 0111). */
  readonly mirrorPercent?: number;
  /** Abilities that raise its cap by `add` while their aura is on its
   * owner (ADR 0110): Gravetide's two more Ghouls. */
  readonly capRaisedBy?: readonly { readonly ability: string; readonly add: number }[];
};

/** One spell school (ADR 0107); its index in `SCHOOLS` is its number on
 * the wire. */
export type SchoolRow = {
  readonly id: string;
  /** Its abilities are physical or martial: never dispellable (ADR 0105). */
  readonly physical: boolean;
};

/** One resource of a class: its id, maximum and starting value. */
export type ResourceRow = {
  readonly id: string;
  readonly max: number;
  readonly start: number;
  /** Gains an ability's aura turns on (`while_aura` or `from_aura`, ADR
   * 0108): each hit taken under Grit, for example. Tooltips name them
   * (`{aura_gain}`, ADR 0121). */
  readonly auraGains?: readonly { readonly ability: SpellKey; readonly amount: number }[];
  /** Gains as one of its class's abilities is cast (`OnSpellCompleted`
   * naming it, ADR 0108): Score the Air's 10 Flux. Tooltips name them
   * (`{cast_gain}`, ADR 0121). */
  readonly castGains?: readonly { readonly ability: SpellKey; readonly amount: number }[];
  /** Gains as each pulse of one of its class's heals over time restores
   * health (`OnHealTick` naming it, ADR 0108): Seedbloom's 2 Life
   * Essence. Tooltips name them (`{tick_gain}`, ADR 0121). */
  readonly tickGains?: readonly { readonly ability: SpellKey; readonly amount: number }[];
};

/** One class (docs/ABILITIES.md, ADR 0095); `index` is its number on the wire. */
export type ClassRow = {
  readonly id: string;
  readonly index: number;
  readonly name: string;
  readonly role: "melee" | "caster" | "healer";
  /** A swatch id in docs/palette.json. */
  readonly colour: string;
  /** Its emblem's painted icon (ADR 0120): `assets/icons/spells/<emblem>-{128,256}.webp`;
   * null for a class without one, shown by its name alone. */
  readonly emblem: string | null;
  /** One sentence on who the class is, for the class picker (ADR 0097). */
  readonly summary: string;
  /** Whether a seat may play it. */
  readonly playable: boolean;
  /** A test fixture (ADR 0099): playable, but not offered in the class
   * picker. */
  readonly fixture: boolean;
  /** Kept for custom matches (slice 4.1): the custom lobby's picker
   * offers it; queues, challenges, the hub and practice do not. */
  readonly customOnly: boolean;
  readonly healthPool: number;
  readonly resources: readonly ResourceRow[];
  /** Classes whose abilities open its kit. */
  readonly includes: readonly string[];
  /** When not empty, only the included abilities carrying one of these
   * tags join the kit, and no included passive does. */
  readonly includeTags: readonly string[];
  /** The spell indices a fighter of the class may cast, in kit order. */
  readonly kit: readonly number[];
  /** What its attack input does (ADR 0125): its weapon swings, or its
   * basic spell is cast; `null` for a class whose data does not say yet. */
  readonly attack: AttackRow | null;
  /** The hands it holds a weapon in (ADR 0127), each of which may wear a
   * weapon glow (ADR 0150): `main` the right, `off` the left. */
  readonly hands: readonly ("main" | "off")[];
  /** Its passives (ADR 0098), those of the classes it includes first. */
  readonly passives: readonly PassiveRow[];
  /** Its in-game guide (ADR 0124). */
  readonly guide: ClassGuide;
};

/** A passive of a class (ADR 0098): always on, never cast. */
export type PassiveRow = {
  readonly id: string;
  readonly name: string;
  /** Its painted icon (ADR 0120): `assets/icons/spells/<icon>-{128,256}.webp`;
   * null for a test passive without one, which shows a text symbol. */
  readonly icon: string | null;
  /** What it does, in words (ADR 0121). */
  readonly text?: string;
  /** Without a `text`: the passive ability of its name whose tooltip says
   * what it does (Brimming). Neither on a test passive. */
  readonly ability?: SpellKey;
  /** Holds its `ability`'s auras while the class's `resource` is at least
   * `atLeast` (ADR 0108): Brimming at 80 Flux. Unit frames mark it on the
   * resource's bar; tooltips name it (`{threshold}`, ADR 0121). */
  readonly threshold?: { readonly resource: string; readonly atLeast: number; readonly ability: SpellKey };
  /** Grants `amount` of the class's `resource` to a spell completing
   * within `windowMs` of one of another school (ADR 0108: Call and
   * Response's beat). Unit frames mark where its spenders open on the
   * resource's bar. */
  readonly beat?: { readonly resource: string; readonly amount: number; readonly windowMs: number };
};

/** A class's attack input (ADR 0125). */
export type AttackRow =
  | {
      readonly weapon: true;
      /** The weapon attack's painted icon (`attack.icon_id`, ADR 0120),
       * shown once prepared; else the bar's symbol. */
      readonly icon?: string;
    }
  | { readonly spell: SpellKey };

/** A class's guide (ADR 0124), shortened from its class file: empty parts
 * only on a class whose kit is not built yet. */
export type ClassGuide = {
  /** Its role: where it fights and what it is best at. */
  readonly role: string;
  /** How its resources are gained and spent. */
  readonly resource: string;
  /** How to play: the opener, the burst window, the defensive trade and
   * the reset. */
  readonly opener: string;
  readonly burst: string;
  readonly defensive: string;
  readonly reset: string;
  readonly strengths: readonly string[];
  readonly weaknesses: readonly string[];
  /** How to beat it. */
  readonly counterplay: readonly string[];
  /** Checked against the kit in the data; until then it describes the kit
   * planned in the class file. */
  readonly checked: boolean;
};

export declare const DATA_VERSION: string;
export declare const DEFAULT_CLASS: string;
export declare const PLAYER_DEFAULT_CLASS: string;
export declare const MAX_AMOUNT: number;
export declare const DEFAULT_HEALTH: number;
export declare const DEFAULT_RESOURCES: readonly ResourceRow[];
export declare const STAT_RULES: {
  readonly points: number;
  readonly castSpeedPermille: number;
  readonly critPermille: number;
  readonly defensePermille: number;
  readonly ruinPermille: number;
  readonly critDamagePercent: number;
  readonly defaultBuild: {
    readonly castSpeed: number;
    readonly crit: number;
    readonly defense: number;
    readonly ruin: number;
  };
};
export declare const CLASSES: readonly ClassRow[];
export declare const SCHOOLS: readonly SchoolRow[];
export declare const SPELLS: readonly SpellRow[];
export declare const UNITS: readonly UnitRow[];
export declare const ANCHORS: readonly AnchorRow[];
