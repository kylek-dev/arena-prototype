//! One unit of the arena, [`Combatant`]: its state, and what can be read
//! from it alone (pace, cooldowns, resources, validity).

use super::*;

/// A cast intent held until the caster's GCD or active cast ends (ADR 0058).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BufferedCast {
    pub spell: SpellId,
    pub target: Option<usize>,
    /// The point of a ground spell (ADR 0101), `None` for every other.
    pub point: Option<Position>,
    /// How far the wall it raises is turned (ADR 0232), 0 for a cast at no
    /// point.
    pub turn: u16,
}

/// Authoritative in-progress timed cast on a [`Combatant`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActiveCastState {
    pub spell: SpellId,
    pub target: Option<usize>,
    /// The point of a ground spell (ADR 0101), or where a channel whose
    /// pulses stay put began (ADR 0115); `None` for every other.
    pub point: Option<Position>,
    pub remaining_ticks: u32,
    pub total_ticks: u32,
}

/// A fighter's resources (ADR 0094): one value per resource of its class,
/// in the order the class file lists them ([`crate::spells::ClassKit::resources`]),
/// at most [`MAX_RESOURCES`]. Stored inline, so a fighter never allocates
/// for them; slots past `len` are always 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Resources {
    pub(super) len: u8,
    pub(super) values: [u32; MAX_RESOURCES],
}

impl Resources {
    /// `values` in slot order, or `None` if there are more than
    /// [`MAX_RESOURCES`].
    pub fn from_slice(values: &[u32]) -> Option<Self> {
        if values.len() > MAX_RESOURCES {
            return None;
        }
        let mut out = Self {
            len: values.len() as u8,
            values: [0; MAX_RESOURCES],
        };
        out.values[..values.len()].copy_from_slice(values);
        Some(out)
    }

    /// `class`'s resources at their starting values.
    pub fn start(class: Class) -> Self {
        let resources = &class_kit(class).resources;
        let mut out = Self {
            len: u8::try_from(resources.len()).expect("validation caps a class's resources"),
            values: [0; MAX_RESOURCES],
        };
        for (value, resource) in out.values.iter_mut().zip(resources) {
            *value = resource.start;
        }
        out
    }

    pub fn as_slice(&self) -> &[u32] {
        &self.values[..usize::from(self.len)]
    }

    pub fn as_mut_slice(&mut self) -> &mut [u32] {
        &mut self.values[..usize::from(self.len)]
    }

    pub const fn len(&self) -> usize {
        self.len as usize
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Every value set to 0 (a vacant hub slot's fighter).
    pub fn emptied(self) -> Self {
        Self {
            len: self.len,
            values: [0; MAX_RESOURCES],
        }
    }

    /// Whether these are `class`'s resources: one value per resource of
    /// the class, each within its maximum.
    pub fn is_valid(&self, class: Class) -> bool {
        let kits = &class_kit(class).resources;
        self.len() == kits.len()
            && self
                .as_slice()
                .iter()
                .zip(kits)
                .all(|(&value, kit)| value <= kit.max)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Combatant {
    /// The fighter's class (ADR 0095), fixed when it is seated: its health
    /// pool, its resources and its kit, the only spells it may cast.
    pub class: Class,
    pub position: Position,
    pub height: i32,
    pub vertical_velocity: i32,
    /// Actual ground displacement at takeoff; no air steering or speed stacking.
    pub momentum: Position,
    /// Health, `0..=` its class's pool (ADR 0094: 32-bit, pools in the tens
    /// of thousands).
    pub health: u32,
    /// Every resource of the fighter's class, each `0..=` its maximum.
    pub resources: Resources,
    /// Remaining ticks on the global cooldown.
    pub gcd_remaining: u32,
    /// Interrupt lockouts (ADR 0107): ticks left on each spell school an
    /// interrupt locked. A locked school's spells cannot be cast; other
    /// schools and schoolless abilities can.
    pub lockouts: Lockouts,
    /// Remaining personal cooldown ticks indexed by [`SpellId::index`], one
    /// per spell of the combat data ([`SpellId::count`]).
    pub cooldowns: Vec<u32>,
    /// In-progress timed cast, if any.
    pub active_cast: Option<ActiveCastState>,
    /// Cast intent waiting for the GCD or the active cast to end, if any.
    pub buffered_cast: Option<BufferedCast>,
    /// Heading as a binary angle: 65536 units per turn, 0 faces −Z and
    /// angles grow counter-clockwise seen from above (a yaw about +Y). Every
    /// value is valid; no rule reads it yet, but it is authoritative state
    /// that snapshots relay to other players.
    pub facing: u16,
    /// Timed buffs and debuffs on this fighter (ADR 0064).
    pub auras: Auras,
    /// Diminishing returns on crowd control and displacement landed on this
    /// fighter, per DR kind (ADR 0098).
    pub diminishing: Diminishing,
    /// Ticks until the fighter's weapon may swing again (ADR 0099): 0 is
    /// ready, a swing sets its class's full swing time, and it counts down
    /// every tick. Always 0 for a class without a weapon.
    pub swing_remaining: u32,
    /// The enemy the fighter's weapon swings at (ADR 0099): its player's
    /// auto attack is on at it, following [`ActorInput::selected`], or a
    /// summon's AI chose it. Only a class with a weapon engages; the fallen
    /// engage nobody.
    pub engaged: Option<Engaged>,
    /// The telegraphs and ground zones this fighter's casts left (ADR
    /// 0102), at most [`crate::zones::MAX_FIGHTER_AREAS`] and one per spell,
    /// in the order they landed. They outlive a fallen caster, as its
    /// auras on others do.
    pub areas: Vec<GroundArea>,
    /// Its ground anchors (ADR 0117), at most
    /// [`crate::anchors::MAX_FIGHTER_ANCHORS`], oldest first. Everyone sees
    /// them.
    pub anchors: Vec<crate::anchors::Anchor>,
    /// The wall it raised (ADR 0232), rising or standing. Everyone sees it;
    /// it outlives a fallen caster.
    pub wall: Option<crate::walls::Wall>,
    /// A timed move in progress (ADR 0106): a knockback or pull on it, or
    /// its own charge, leap or dash. Its own walking and jumping wait.
    pub motion: Option<ForcedMotion>,
    /// Its resources' timing (ADR 0108): the hold on each waiting decay,
    /// and its beat.
    pub tempo: Tempo,
    /// What makes it a summon (ADR 0110); `None` for a player's fighter.
    pub unit: Option<crate::summons::Unit>,
    /// What the rules remember of it (ADR 0114): procs' internal
    /// cooldowns and units fired on, free casts spent, refunds waiting on
    /// a kill, capped gains this second. Hashed, never in a snapshot.
    pub ledger: crate::procs::Ledger,
    /// Its player's stat points (ADR 0168): none for a summon or a dummy.
    pub stats: crate::stats::StatPoints,
}

impl Combatant {
    /// A fresh standing fighter of the default class ([`Class::DEFAULT`])
    /// at `position` with full health and resources.
    pub fn new(position: Position, facing: u16) -> Self {
        Self::of_class(Class::DEFAULT, position, facing)
    }

    /// A fresh standing fighter of `class` at `position` with full health
    /// and its class's starting resources.
    pub fn of_class(class: Class, position: Position, facing: u16) -> Self {
        Self {
            class,
            position,
            height: 0,
            vertical_velocity: 0,
            momentum: Position { x: 0, z: 0 },
            health: max_health(class),
            resources: Resources::start(class),
            gcd_remaining: 0,
            lockouts: Lockouts::EMPTY,
            cooldowns: vec![0; SpellId::count()],
            active_cast: None,
            buffered_cast: None,
            facing,
            auras: Auras::EMPTY,
            diminishing: Diminishing::EMPTY,
            swing_remaining: 0,
            engaged: None,
            areas: Vec::new(),
            anchors: Vec::new(),
            wall: None,
            motion: None,
            tempo: Tempo::start(class),
            unit: None,
            ledger: crate::procs::Ledger::default(),
            stats: crate::stats::StatPoints::NONE,
        }
    }

    /// A fresh summon of `kind` for `owner` (a player of `class`) rising
    /// at `position` facing `facing` on `tick` (ADR 0110): its kind's full
    /// health, no resources, nothing cooling down.
    pub fn summoned(
        kind: crate::spells::SummonId,
        owner: usize,
        class: Class,
        (position, facing): (Position, u16),
        tick: u64,
    ) -> Self {
        Self {
            health: kind.unit().max_health,
            resources: Resources::default(),
            tempo: Tempo::IDLE,
            unit: Some(crate::summons::Unit::new(kind, owner, tick)),
            ..Self::of_class(class, position, facing)
        }
    }

    /// The class kit it plays by: its class's, or for a summon none (ADR
    /// 0110: no spells, resources, passives or weapon).
    pub fn class_kit(&self) -> &'static crate::spells::ClassKit {
        if self.unit.is_some() {
            &crate::summons::UNIT_KIT
        } else {
            class_kit(self.class)
        }
    }

    /// Its walking speed in percent: its auras', times a summon's own
    /// speed (ADR 0110).
    pub fn speed_percent(&self) -> i32 {
        self.speed_percent_of(self.auras.speed_percent())
    }

    /// [`Self::speed_percent`] for a step along `axes` while the fighters
    /// stand at `places`: a slow may hold only steps away from its caster
    /// (ADR 0231).
    pub(super) fn speed_percent_along(&self, axes: Axes, places: &[Position]) -> i32 {
        let along = Position {
            x: axes.x.into(),
            z: axes.z.into(),
        };
        let origin = Position { x: 0, z: 0 };
        self.speed_percent_of(self.auras.speed_percent_when(|caster, half_angle| {
            along != origin
                && places
                    .get(caster)
                    .and_then(|&from| super::movement::flee(from, self.position))
                    .is_some_and(|(_, away)| crate::area::in_arc(origin, away, along, half_angle))
        }))
    }

    fn speed_percent_of(&self, auras: i32) -> i32 {
        let speed = match self.unit {
            Some(unit) => auras * unit.kind.unit().speed_percent / 100,
            None => auras,
        };
        // A channel cast while moving may slow its caster (ADR 0115).
        match self.channel().map(|channel| channel.move_percent) {
            Some(percent) if percent < 100 => speed * percent as i32 / 100,
            _ => speed,
        }
    }

    /// Its speed in percent for a step it chooses along `axes` while looking
    /// `facing`: slower backwards (ADR 0174). A summon's own mind picks its
    /// steps, at one pace.
    pub fn pace_percent(&self, axes: Axes, facing: u16) -> i32 {
        self.paced_at(self.speed_percent(), axes, facing)
    }

    /// [`Self::pace_percent`] while the fighters stand at `places`
    /// ([`Self::speed_percent_along`]).
    pub(super) fn pace_percent_along(&self, axes: Axes, facing: u16, places: &[Position]) -> i32 {
        self.paced_at(self.speed_percent_along(axes, places), axes, facing)
    }

    fn paced_at(&self, speed: i32, axes: Axes, facing: u16) -> i32 {
        let rules = crate::data::CombatData::embedded().rules();
        let still = axes.x == 0 && axes.z == 0;
        let backwards = !still
            && self.unit.is_none()
            && crate::area::in_arc(
                Position { x: 0, z: 0 },
                facing.wrapping_add(1 << 15),
                Position {
                    x: axes.x.into(),
                    z: axes.z.into(),
                },
                crate::area::half_angle_from_degrees(rules.backward_arc_degrees),
            );
        if backwards {
            speed * rules.backward_percent as i32 / 100
        } else {
            speed
        }
    }

    /// The channel it is casting, if any (ADR 0115).
    pub fn channel(&self) -> Option<&'static crate::spells::Channel> {
        self.active_cast
            .and_then(|cast| cast.spell.spell().channel.as_ref())
    }

    /// Its channel while casting another spell would end it (ADR 0115):
    /// one with more than the cast buffer left. In its last
    /// `cast_buffer_ms` a channel blocks like a cast, so a press then is
    /// held until it completes.
    pub fn breakable_channel(&self) -> Option<ActiveCastState> {
        self.active_cast.filter(|cast| {
            cast.spell.spell().channel.is_some()
                && cast.remaining_ticks > u32::from(max_cast_buffer_ticks())
        })
    }

    /// Whether enemies cannot target it (ADR 0104): an untargetable
    /// immunity, a move that makes it so (a dash's flight, ADR 0106), or
    /// an untargetable unit (a shade, ADR 0111).
    pub fn untargetable(&self) -> bool {
        self.auras.immunity().untargetable
            || self.motion.is_some_and(|motion| motion.untargetable)
            || self.unit.is_some_and(|unit| unit.kind.unit().untargetable)
    }

    /// Whether no one, ally or enemy, may target or pick it (ADR 0111):
    /// an untargetable unit (a shade).
    pub fn untargetable_by_all(&self) -> bool {
        self.unit.is_some_and(|unit| unit.kind.unit().untargetable)
    }

    /// Whether `spell`'s own movement lets this fighter cast it now
    /// (ADR 0106): a movement ability a root stops is refused while
    /// rooted, and a charge, leap or dash while a timed move still carries
    /// the fighter; teleports and swaps are not (unless their data says a
    /// root stops them).
    pub fn movement_gate(&self, spell: SpellId) -> Result<(), Rejection> {
        if self.health == 0 {
            return Ok(());
        }
        let rules = spell.spell();
        if rules.blocked_by_root() && self.auras.controls().has(Control::Root) {
            return Err(Rejection::Rooted);
        }
        if matches!(rules.caster_move(), Some(SpellEffect::SelfMove { .. }))
            && self.motion.is_some()
        {
            return Err(Rejection::Moving);
        }
        Ok(())
    }

    /// Position, height and momentum: the part `crate::motion` moves.
    pub const fn motion(&self) -> crate::motion::Motion {
        crate::motion::Motion {
            position: self.position,
            height: self.height,
            vertical: self.vertical_velocity,
            momentum: self.momentum,
        }
    }

    pub const fn set_motion(&mut self, motion: crate::motion::Motion) {
        self.position = motion.position;
        self.height = motion.height;
        self.vertical_velocity = motion.vertical;
        self.momentum = motion.momentum;
    }

    /// Ticks until `spell` may be cast again for its cooldown. A spell
    /// with charges (ADR 0114) keeps in its slot the time until every
    /// charge is back; it waits only while none is left.
    pub fn cooldown_remaining(&self, spell: SpellId) -> u32 {
        let debt = self.cooldowns[spell.index()];
        // A buff that lets it go without its cooldown leaves it ready.
        if debt == 0 || crate::procs::skips_cooldown(&self.auras, spell, 0) {
            return 0;
        }
        let def = spell.spell();
        match def.charges {
            0 => debt,
            charges => debt.saturating_sub((charges - 1).saturating_mul(def.cooldown_ticks)),
        }
    }

    /// The ticks `spell`'s charges still owe before all are back (ADR
    /// 0114); for a spell without charges, its cooldown.
    pub fn cooldowns_owed(&self, spell: SpellId) -> u32 {
        self.cooldowns[spell.index()]
    }

    /// The charges of `spell` this fighter holds now (ADR 0114); 0 for a
    /// spell without charges.
    pub fn charges(&self, spell: SpellId) -> u32 {
        let def = spell.spell();
        let per = def.cooldown_ticks.max(1);
        def.charges
            .saturating_sub(self.cooldowns[spell.index()].div_ceil(per))
    }

    /// Starts `spell`'s cooldown after a cast whose cooldown came out at
    /// `fresh` ticks: a spell with charges adds it to what its charges
    /// still need (ADR 0114).
    pub(super) fn store_cooldown(&mut self, spell: SpellId, fresh: u32) {
        let slot = &mut self.cooldowns[spell.index()];
        *slot = match spell.spell().charges {
            0 => fresh,
            _ => slot.saturating_add(fresh),
        };
    }

    /// Makes `spell` wait at least `ticks` (ADR 0114: a shared cooldown);
    /// a spell with charges then has none left for that long.
    pub(super) fn hold_cooldown(&mut self, spell: SpellId, ticks: u32) {
        let def = spell.spell();
        let held = def
            .charges
            .saturating_sub(1)
            .saturating_mul(def.cooldown_ticks)
            .saturating_add(ticks);
        let slot = &mut self.cooldowns[spell.index()];
        *slot = (*slot).max(held);
    }

    /// This fighter's class's health pool, or a summon's kind's.
    pub fn max_health(&self) -> u32 {
        match self.unit {
            Some(unit) => unit.kind.unit().max_health,
            None => max_health(self.class),
        }
    }

    /// The spells this fighter may cast: its class's kit (ADR 0095).
    pub fn kit(&self) -> &'static [SpellId] {
        &self.class_kit().spells
    }

    /// Whether `spell` is in this fighter's kit.
    pub fn knows(&self, spell: SpellId) -> bool {
        self.class_kit().knows(spell)
    }

    /// `spell` as this fighter casts it: its definition with the class's
    /// passives applied (ADR 0098; today only casting while moving changes
    /// the definition, damage passives apply as it resolves). Its
    /// `cast_ticks` are the base, before the build's cast speed (ADR
    /// 0164): [`Self::cast_ticks`] is the time a cast takes.
    pub fn spell(&self, spell: SpellId) -> Spell {
        let mut def = spell.definition();
        if self.class_kit().passives.casts_while_moving(spell) {
            def.can_cast_while_moving = true;
        }
        // Its auras that modify the spell (ADR 0114).
        crate::procs::modified(&mut def, &self.auras);
        def
    }

    /// [`Self::spell`] as a cast started now plays it, with stealth's own
    /// rules of an ability (ADR 0112): instant while stealthed, and a
    /// cooldown of its own in combat. Its `cast_ticks` are still the base.
    pub(super) fn spell_now(&self, spell: SpellId) -> Spell {
        let mut def = self.spell(spell);
        if def.instant_in_stealth && crate::stealth::is_stealthed(&self.auras) {
            def.cast_ticks = 0;
        }
        if let Some(ticks) = def.combat_cooldown_ticks
            && self.tempo.in_combat()
        {
            def.cooldown_ticks = ticks;
        }
        def
    }

    /// Its casting timers with nothing running, at the speed of its build
    /// (ADR 0168), its class's passives (ADR 0098) and its counters (ADR
    /// 0231): the one place they join the rules.
    pub(super) fn casting_speed(&self) -> CombatState {
        let rules = crate::data::CombatData::embedded().rules();
        let mut combat = CombatState::new();
        let levels = crate::levels::cast_speed_percent(&self.auras);
        combat.set_haste_percentage(self.stats.haste_percentage(rules) + levels);
        combat.set_gcd_multiplier_percentage(self.class_kit().passives.gcd_percent());
        combat.set_cast_speed_permille(self.stats.cast_speed_permille(rules));
        combat.set_level_cast_speed_permille(levels * 10);
        combat
    }

    /// A full normal global cooldown of this fighter, in ticks: with its
    /// build's cast speed (ADR 0168) and its class's passives.
    pub fn gcd_ticks(&self) -> u32 {
        self.casting_speed().normal_gcd_ticks()
    }

    /// How long a cast of `spell` this fighter started now would take, in
    /// ticks: shortened by its build's cast speed (ADR 0168), 0 when it
    /// would be instant, a channel its whole length.
    pub fn cast_ticks(&self, spell: SpellId) -> u32 {
        self.casting_speed().cast_ticks_for(&self.spell_now(spell))
    }

    /// How much of `resource` this fighter holds (0 if its class lacks it).
    pub fn resource(&self, resource: Resource) -> u32 {
        self.class_kit()
            .slot(resource)
            .and_then(|slot| self.resources.as_slice().get(slot).copied())
            .unwrap_or(0)
    }

    /// Sets `resource` to `value` (clamped to its maximum); does nothing if
    /// the fighter's class lacks it.
    pub fn set_resource(&mut self, resource: Resource, value: u32) {
        let kit = self.class_kit();
        if let Some(slot) = kit.slot(resource)
            && let Some(current) = self.resources.as_mut_slice().get_mut(slot)
        {
            *current = value.min(kit.resources[slot].max);
        }
    }

    /// Every resource as a map, for `casting` to check and charge costs.
    pub(super) fn resource_map(&self) -> BTreeMap<Resource, u32> {
        self.class_kit()
            .resources
            .iter()
            .map(|kit| kit.resource)
            .zip(self.resources.as_slice().iter().copied())
            .collect()
    }

    /// Writes back what `casting` left in a map from [`Self::resource_map`];
    /// returns the resources that went down.
    pub(super) fn store_resource_map(&mut self, map: &BTreeMap<Resource, u32>) -> Vec<Resource> {
        let mut took = Vec::new();
        for (slot, kit) in self.class_kit().resources.iter().enumerate() {
            if let Some(value) = self.resources.as_mut_slice().get_mut(slot) {
                let left = map.get(&kit.resource).copied().unwrap_or(0).min(kit.max);
                let left = self.auras.kept(kit.resource, *value, left);
                if left < *value {
                    took.push(kit.resource);
                }
                *value = left;
            }
        }
        took
    }

    pub const fn is_casting(&self) -> bool {
        self.active_cast.is_some()
    }

    /// Whether an interrupt has any of its schools locked (ADR 0107).
    pub fn is_locked_out(&self) -> bool {
        !self.lockouts.is_empty()
    }

    /// Ends a timed cast that will not complete (cancelled, moved out of,
    /// failed a re-check, interrupted or killed). Only completed casts keep
    /// their GCD, so a cast that started one refunds it (ADR 0048, 2026-11-26
    /// amendment). Casting blocks every other spell, so the whole running GCD
    /// is the cast's; an off-GCD cast leaves an earlier spell's GCD alone.
    /// A buffered spell is dropped with it.
    /// A channel keeps its GCD (ADR 0115): it acted before it ended.
    pub fn end_cast_early(&mut self) -> Option<ActiveCastState> {
        let cast = self.active_cast.take()?;
        self.buffered_cast = None;
        let def = cast.spell.spell();
        if !matches!(def.gcd, GcdType::OffGcd) && def.channel.is_none() {
            self.gcd_remaining = 0;
        }
        Some(cast)
    }

    /// Ticks until `spell` is no longer blocked by the active cast, the GCD
    /// or its own cooldown, counted from the new-intent phase: an active cast
    /// with `r` remaining ticks completes `r` ticks later, freeing that tick's
    /// intents, and a GCD or cooldown of `g` reaches zero `g` ticks later.
    /// Off-GCD spells ignore the GCD.
    pub fn ticks_until_free(&self, spell: SpellId) -> u32 {
        self.ticks_until_free_of_cooldown(spell)
            .max(self.cooldown_remaining(spell))
    }

    /// [`Self::ticks_until_free`] without its cooldown (ADR 0114: a free
    /// cast).
    pub(super) fn ticks_until_free_of_cooldown(&self, spell: SpellId) -> u32 {
        // A channel another cast may end does not hold a spell (ADR 0115).
        let cast = match self.breakable_channel() {
            Some(_) => 0,
            None => self.active_cast.map_or(0, |cast| cast.remaining_ticks),
        };
        let gcd = if matches!(spell.definition().gcd, GcdType::OffGcd) {
            0
        } else {
            self.gcd_remaining
        };
        cast.max(gcd)
    }

    /// [`Self::is_valid`] for a summon (ADR 0110): its kind's health, no
    /// resources, resource timing, cooldowns, lock, cast or areas (it casts
    /// nothing), its swing within its kind's time, the fallen bearing
    /// nothing, and its own state valid.
    fn is_valid_unit(&self, unit: crate::summons::Unit, roster_len: usize) -> bool {
        if !unit.is_valid(roster_len) {
            return false;
        }
        let def = unit.kind.unit();
        let dr = &crate::data::CombatData::embedded()
            .rules()
            .diminishing_returns;
        self.health <= def.max_health
            // Only a player has stat points (ADR 0168).
            && self.stats == crate::stats::StatPoints::NONE
            && self.resources.is_empty()
            && self.tempo == Tempo::IDLE
            && self.gcd_remaining == 0
            && self.lockouts.is_empty()
            && self.cooldowns.len() == SpellId::count()
            && self.cooldowns.iter().all(|&ticks| ticks == 0)
            && self.active_cast.is_none()
            && self.buffered_cast.is_none()
            && self.areas.is_empty()
            && self.anchors.is_empty()
            && self.wall.is_none()
            && self.swing_remaining <= def.swing_ticks
            && self
                .engaged
                .is_none_or(|engaged| self.health > 0 && engaged.actor < roster_len)
            && self.auras.is_valid(roster_len)
            && self.auras.thresholds_hold(def.max_health)
            && (self.health > 0 || self.auras.is_empty())
            && self.auras.absorb_total() <= shield_cap(def.max_health)
            && self.diminishing.is_valid(dr)
            && (self.health > 0 || self.diminishing.is_empty())
            && self
                .motion
                .is_none_or(|motion| self.health > 0 && motion.is_valid(roster_len))
            && self.ledger.is_valid(roster_len)
    }

    /// Canonical combatant state invariant check shared by `Arena::restore`
    /// and wire-protocol snapshot decoding.
    pub fn is_valid(&self, roster_len: usize) -> bool {
        if let Some(unit) = self.unit {
            return self.is_valid_unit(unit, roster_len);
        }
        // A seat plays only a playable class (ADR 0095).
        if !class_kit(self.class).playable
            || self.health > self.max_health()
            || !self.stats.is_valid()
            || !self.resources.is_valid(self.class)
            || !self.tempo.is_valid(self.class)
        {
            return false;
        }
        // One cooldown per spell of the combat data.
        if self.cooldowns.len() != SpellId::count() {
            return false;
        }
        // A swing timer runs within its class's swing time (ADR 0099).
        let swing = class_kit(self.class)
            .auto_attack
            .map_or(0, |attack| attack.swing_ticks);
        if self.swing_remaining > swing {
            return false;
        }
        // An engagement needs a weapon, a living fighter and an actor in
        // the roster (an enemy: checked with the roster, `valid_fighters`).
        if let Some(engaged) = self.engaged
            && (swing == 0 || self.health == 0 || engaged.actor >= roster_len)
        {
            return false;
        }
        // The fallen carry no auras and no diminishing returns.
        if !self.auras.is_valid(roster_len)
            || !self.auras.thresholds_hold(self.max_health())
            || (self.health == 0 && !self.auras.is_empty())
        {
            return false;
        }
        // Its shields hold at most their cap together (ADR 0103).
        if self.auras.absorb_total() > shield_cap(self.max_health()) {
            return false;
        }
        let dr = &crate::data::CombatData::embedded()
            .rules()
            .diminishing_returns;
        if !self.diminishing.is_valid(dr) || (self.health == 0 && !self.diminishing.is_empty()) {
            return false;
        }
        // A lock lies only on the school of a timed spell of its kit (only
        // its own casts are interrupted), for no longer than the data's
        // longest time (ADR 0107).
        let longest = crate::data::ticks(crate::data::MAX_TIME_MS);
        for (school, ticks) in self.lockouts.active() {
            if ticks > longest || !lockable(self.kit(), school) {
                return false;
            }
        }
        if let Some(cast) = self.active_cast {
            let def = cast.spell.definition();
            if self.health == 0
                || !self.knows(cast.spell)
                || def.cast_ticks == 0
                || !valid_cast_total(self.class_kit(), &def, cast.total_ticks)
                || cast.remaining_ticks == 0
                || cast.remaining_ticks > cast.total_ticks
                || cast.target.is_some_and(|t| t >= roster_len)
                || !valid_cast_point(cast.spell, cast.target, cast.point)
            {
                return false;
            }
        }
        if let Some(buffered) = self.buffered_cast
            && (self.health == 0
                || !self.knows(buffered.spell)
                || buffered.target.is_some_and(|t| t >= roster_len)
                || !valid_point(buffered.spell, buffered.target, buffered.point))
        {
            return false;
        }
        // A timed move (ADR 0106) on the living only.
        if self
            .motion
            .is_some_and(|motion| self.health == 0 || !motion.is_valid(roster_len))
        {
            return false;
        }
        // What the rules remember of it (ADR 0114).
        if !self.ledger.is_valid(roster_len) {
            return false;
        }
        // Its telegraphs and zones (ADR 0102), of spells it knows.
        crate::zones::valid_areas(&self.areas, roster_len, |spell| self.knows(spell))
            // Its anchors (ADR 0117), flaring only for spells it knows.
            && crate::anchors::valid_anchors(&self.anchors, |spell| self.knows(spell))
            // Its wall (ADR 0232), of a spell it knows.
            && self
                .wall
                .is_none_or(|wall| wall.is_valid(|spell| self.knows(spell)))
    }
}

impl Combatant {
    /// Whether a press of `spell` now would end this fighter's own stealth
    /// of it (ADR 0146: a toggle in its stealth) rather than cast it; bots
    /// leave such a press alone. `actor` is this fighter's index.
    pub fn toggles_off(&self, actor: usize, spell: SpellId) -> bool {
        spell.spell().toggle.is_some() && own_stealth_age(self, actor, spell).is_some()
    }
}
