//! Events into effects: what a blow, an aura, a cast, a move or a summon
//! starts.

use arena_sim::arena::{Despawn, Interrupter, Position, Source};
use arena_sim::auras::AuraEffect;
use arena_sim::spells::{SpellEffect, SpellId, SpellType};
use bevy::prelude::*;

use crate::spell_vfx::effects::{self, Effects, Flash, Of, Projectile, Streak, push_capped};
use crate::spell_vfx::frame_build::hash;
use crate::spell_vfx::registry::{Look, Registry};
use crate::spell_vfx::{skin, tow};
use crate::{Practice, lightning, world};

/// What a hit or heal from `source` on `target` draws (ADR 0122): the
/// caster's flash for an instant spell, the lightning beam, then the blow
/// ([`strike`]); a pulse over time only its smaller impact, when the look
/// asks; a weapon swing its class's swing look ([`weapon_blow`]). The
/// world draws nothing here.
pub(crate) fn on_blow(practice: &mut Practice, actor: usize, target: usize, source: Source) {
    if source == Source::AutoAttack {
        weapon_blow(practice, actor, Some(target));
        return;
    }
    let Some(spell) = source.spell() else {
        return;
    };
    let look = Registry::embedded().look(spell);
    // What an aura brought along strikes: with each pulse, and with each
    // further blow of that aura's (a spent Soul's bite). No gesture of its
    // caster's.
    if look.brings.is_some() {
        practice.vfx.bites.push((actor, target, spell));
        if let Some(impact) = look.parts.impact
            && practice.shows(target)
        {
            let pulse = matches!(source, Source::Periodic(_));
            let scale = if pulse { impact.periodic } else { 1.0 };
            let seed = seed(practice.arena.tick(), actor, target, spell);
            (practice.vfx).impact(target, Of::Spell(spell), scale, seed);
            if !pulse {
                land(practice, actor, target, spell);
            }
        }
        return;
    }
    // A pulse of a lasting zone (Pack Oath, Crimson Font, Ashfall Breach,
    // Fume Flask: an instant spell whose own effects neither hit nor heal,
    // so no `CastCompleted` shows it) is its cast's only gesture on its
    // first pulse; every later one bursts like a pulse over time, with no
    // flash or gesture from its caster each second.
    let later_pulse = zone_pulse(spell) && !first_pulse(practice, actor, spell);
    if matches!(source, Source::Periodic(_)) || later_pulse {
        // The pulse a blow calls for (Marrow Shard on Soulwither) is seen as
        // that blow lands, in its look, not before it has crossed.
        if !later_pulse && practice.vfx.echo((actor, target), |by| calls(by, spell)) {
            return;
        }
        if let Some(impact) = look.parts.impact
            && impact.periodic > 0.0
            && practice.shows(target)
        {
            let seed = seed(practice.arena.tick(), actor, target, spell);
            practice
                .vfx
                .impact(target, Of::Spell(spell), impact.periodic, seed);
            if tolls(spell) {
                let tolled = |found: &mut effects::Found| found.tolled = true;
                practice.vfx.also(target, spell, tolled);
            }
            // Each fall of a zone is a blow to the ear; damage over time
            // is not.
            if later_pulse {
                land(practice, actor, target, spell);
            }
        }
        return;
    }
    flash(practice, actor, spell);
    if look.parts.beam.is_some()
        && actor != target
        && practice.shows(actor)
        && practice.shows(target)
    {
        let tick = practice.arena.tick();
        practice.push_zap(lightning::Zap::new(actor, target, tick));
    }
    strike(practice, actor, target, spell);
}

/// Whether a blow of `by` makes the aura of `aura` hurt once more.
fn calls(by: SpellId, aura: SpellId) -> bool {
    let calls =
        |leaf: &&SpellEffect| matches!(leaf, SpellEffect::TickAura { spell } if *spell == aura);
    by.spell().leaves().iter().any(calls)
}

/// Whether `spell` lays a mark, which strikes as its time ends.
fn tolls(spell: SpellId) -> bool {
    let mark = |leaf: &&SpellEffect| matches!(leaf, SpellEffect::Mark { .. });
    spell.spell().leaves().iter().any(mark)
}

/// Tells the sounds that `spell` landed on `target`.
fn land(practice: &mut Practice, actor: usize, target: usize, spell: SpellId) {
    let landed = crate::audio::Moment::Landed {
        unit: target,
        from: practice.shows(actor).then_some(actor),
        spell,
    };
    crate::audio::note(&mut practice.vfx.moments, landed);
}

/// What a harmful blow from `source` does to the skin its target burns in
/// (Slagskin flares): as it lands, so after any projectile of its look.
pub(crate) fn on_struck(practice: &mut Practice, actor: usize, target: usize, source: Source) {
    let flies = source
        .spell()
        .and_then(|spell| Registry::embedded().look(spell).parts.projectile)
        .map(|shot| (shot.speed, shot.max_flight_ms as f32 / 1000.0));
    skin::struck(practice, actor, target, flies);
}

/// Whether a direct blow of `spell` can only be a pulse of its lasting
/// zone: its zone's rules hit or heal and its own effects do neither.
pub(super) fn zone_pulse(spell: SpellId) -> bool {
    use arena_sim::spells::SpellEffect;
    let blow = |effect: &SpellEffect| {
        matches!(
            effect,
            SpellEffect::Damage { .. } | SpellEffect::Heal { .. }
        )
    };
    let def = spell.spell();
    def.zone_rules().flat_map(|rule| &rule.effects).any(&blow)
        && !def.effects.iter().any(|effect| match effect {
            SpellEffect::Conditional {
                effects, otherwise, ..
            } => effects.iter().chain(otherwise).any(&blow),
            other => blow(other),
        })
}

/// Whether a pulse of `actor`'s zone of `spell` comes within its first
/// interval (its first `Tick`, or an `Enter` before it): the zone the arena
/// holds now has run no longer than that, or, gone already, never could.
fn first_pulse(practice: &Practice, actor: usize, spell: SpellId) -> bool {
    let Some(zone) = spell
        .spell()
        .area
        .as_ref()
        .and_then(|area| area.zone.as_ref())
    else {
        return false;
    };
    let interval = zone.interval_ticks.max(1);
    let mut held = practice
        .arena
        .fighters()
        .get(actor)
        .into_iter()
        .flat_map(|fighter| &fighter.areas)
        .filter(|area| area.spell == spell && area.stage == arena_sim::zones::Stage::Zone)
        .peekable();
    if held.peek().is_none() {
        return zone.duration_ticks <= interval;
    }
    held.any(|area| zone.duration_ticks.saturating_sub(area.remaining_ticks) <= interval)
}

/// What an aura or a control `actor`'s `spell` laid on `target` draws
/// (`AuraApplied`, `AuraRefreshed`, `ControlApplied`): so a spell that
/// neither damages nor heals (a control, a buff, a curse) still shows. The
/// caster's flash for an instant spell, then the blow on another unit; a
/// passive ability's aura draws nothing unless it names a look of its own.
/// An aura its caster did not cast just now ([`uncast`]: a zone's, a
/// reactive proc's, a strain's jumped copy) only flares on its bearer.
/// `effect` is the aura's effect number (`None` for a control: its aura's
/// own event says).
pub(crate) fn on_applied(
    practice: &mut Practice,
    actor: usize,
    target: usize,
    spell: SpellId,
    effect: Option<u8>,
) {
    if unnamed_passive(Registry::embedded(), spell) {
        return;
    }
    if let Some(of) = uncast(practice, actor, target, spell, effect) {
        flare(practice, actor, target, spell, of);
        return;
    }
    if practice
        .vfx
        .covered((practice.arena.tick(), actor, target, spell))
    {
        return;
    }
    flash(practice, actor, spell);
    // What it brings along strikes once it is there; until then it is heard.
    if Registry::embedded().look(spell).brings.is_some() {
        let tick = practice.arena.tick();
        if practice.shows(target) && practice.vfx.first((tick, actor, target, spell)) {
            land(practice, actor, target, spell);
        }
    } else if actor != target {
        strike(practice, actor, target, spell);
    } else if stance(spell) {
        taken(practice, actor, spell, Of::Spell(spell));
    }
}

/// Whether `spell` is a stance: cast again, it comes off (ADR 0231).
pub(crate) fn stance(spell: SpellId) -> bool {
    let stance = |e: &&arena_sim::spells::SpellEffect| {
        matches!(e, arena_sim::spells::SpellEffect::Stance { .. })
    };
    spell.spell().leaves().iter().any(stance)
}

/// The same `spell` took its stance off `actor` again (`AuraRemoved`, as
/// `Consumed`): what its look shows for the one taken instead (`off`). A
/// death, a round's start and a joining player send no such event.
pub(crate) fn on_swapped(practice: &mut Practice, actor: usize, target: usize, spell: SpellId) {
    if actor == target && stance(spell) {
        taken(practice, actor, spell, Of::Off(spell));
    }
}

/// The emblem of the stance `actor` has just taken, when the viewer sees
/// it.
fn taken(practice: &mut Practice, actor: usize, spell: SpellId, of: Of) {
    let look = Registry::embedded().look_of(of);
    if look.is_none_or(|look| look.parts.impact.is_none()) || !practice.shows(actor) {
        return;
    }
    let tick = practice.arena.tick();
    if practice.vfx.first((tick, actor, actor, spell)) {
        let seed = seed(tick, actor, actor, spell);
        practice.vfx.impact(actor, of, 1.0, seed);
    }
}

/// Ticks a caster's body keeps to the gesture of its last cast, for a swap
/// of stance: about as long as its hands are up.
const HANDS_FULL: u64 = arena_sim::TICKS_PER_SECOND / 2;

/// Whether `actor`'s body is at another cast, which a swap of stance (off
/// the global cooldown, at any moment) must not break: it casts one now, or
/// asked for a gesture just before.
fn hands_full(practice: &Practice, actor: usize, spell: SpellId) -> bool {
    let casts = (practice.arena.fighters().get(actor))
        .and_then(|fighter| fighter.active_cast)
        .is_some_and(|cast| cast.spell != spell);
    let tick = practice.arena.tick();
    casts
        || (practice.vfx.gesture(actor))
            .is_some_and(|gesture| tick.saturating_sub(gesture.tick) < HANDS_FULL)
}

/// Whether `spell` purges: its `Dispelled` then draws it as an aura laid
/// does ([`on_applied`], once a tick), or a spell that does nothing else
/// (Pare Away) would never show.
pub(crate) fn purges(spell: SpellId) -> bool {
    let purge = |e: &&arena_sim::spells::SpellEffect| {
        matches!(e, arena_sim::spells::SpellEffect::Purge { .. })
    };
    spell.spell().leaves().iter().any(purge)
}

/// Whether `spell` cleanses by moving what it takes onto its caster
/// (Shoulder the Wound): its `Dispelled` draws it on the friend it took
/// from, as a purge's does, and what it moved draws no cast.
pub(crate) fn transfers(spell: SpellId) -> bool {
    spell.spell().leaves().iter().any(|effect| {
        matches!(
            effect,
            arena_sim::spells::SpellEffect::Cleanse { rule, .. } if rule.transfer_percent.is_some()
        )
    })
}

/// Whether `spell` cleanses everybody in an area (Clearing Refrain): it is
/// cast at a point, so its `Dispelled` is all that says whom it reached, and
/// draws its impact there, on its caster too.
pub(crate) fn rinses(spell: SpellId) -> bool {
    let spell = spell.spell();
    spell.area.is_some()
        && spell
            .leaves()
            .iter()
            .any(|effect| matches!(effect, arena_sim::spells::SpellEffect::Cleanse { .. }))
}

/// What `actor`'s `spell` taking `aura_caster`'s `aura` off `target` draws
/// (`Dispelled`): a purge or a cleanse that moves harm draws as an aura
/// laid on `target` ([`on_applied`]); what a cleanse moves onto its caster
/// is noted first, so the moved aura's own landing (an `AuraApplied` of
/// its first caster) only flares on its new bearer and draws no cast by
/// the enemy who first laid it.
pub(crate) fn on_dispelled(
    practice: &mut Practice,
    (actor, target): (usize, usize),
    spell: SpellId,
    (aura_caster, aura): (usize, SpellId),
) {
    let moves = transfers(spell);
    if moves {
        let tick = practice.arena.tick();
        practice.vfx.note_spread((tick, aura_caster, actor, aura));
    }
    if moves || purges(spell) {
        on_applied(practice, actor, target, spell, None);
    } else if rinses(spell) {
        strike(practice, actor, target, spell);
    }
}

/// What an aura started over draws (`AuraRefreshed`): as one laid
/// ([`on_applied`]), except one that a swing of its caster's summon
/// started over this tick (The Hollow Host's claw on Hollow Brand): that
/// only flares on its bearer at its look's `periodic` scale, once a tick.
/// The claw draws its own look; its owner neither flashes nor gestures
/// for each claw. (A recast of the same aura on that unit in a tick one of
/// its claws lands draws so too: the brand needs no recast while Ghouls
/// claw.)
pub(crate) fn on_refreshed(
    practice: &mut Practice,
    actor: usize,
    target: usize,
    spell: SpellId,
    effect: Option<u8>,
) {
    let tick = practice.arena.tick();
    if !practice.vfx.clawed(tick, actor, target) {
        on_applied(practice, actor, target, spell, effect);
        return;
    }
    let look = Registry::embedded().look(spell);
    if let Some(impact) = look.parts.impact
        && impact.periodic > 0.0
        && practice.shows(target)
        && practice.vfx.first((tick, actor, target, spell))
    {
        let seed = seed(tick, actor, target, spell);
        practice
            .vfx
            .impact(target, Of::Spell(spell), impact.periodic, seed);
    }
}

/// Whether `actor`'s aura of `spell` on `target` came without a cast of
/// it this moment, and what its flare then draws (ADR 0127): a copy of a
/// strain that jumped this tick (Catching Fever, ADR 0116), one a zone
/// lays (Censer Vault's smoke, or an aura of another ability a zone of
/// the caster's lays, Fume Flask's Sallow Fever: a direct cast of that
/// ability bursts with its own blow first), each in the spell's look; or
/// one a proc lays on the unit that set it off (Quarantine Shroud's
/// Contaminated), in the registry's `procs` look for it when there is one.
fn uncast(
    practice: &Practice,
    actor: usize,
    target: usize,
    spell: SpellId,
    effect: Option<u8>,
) -> Option<Of> {
    let tick = practice.arena.tick();
    if practice.vfx.spreads.contains(&(tick, actor, target, spell)) {
        return Some(Of::Spell(spell));
    }
    let def = spell.spell();
    if let Some(effect) = effect
        && let Some(leaf) = def.leaves().get(usize::from(effect)).copied()
    {
        let laid_by_zone = def
            .zone_rules()
            .flat_map(|rule| &rule.effects)
            .any(|e| std::ptr::eq(e, leaf));
        if laid_by_zone {
            return Some(Of::Spell(spell));
        }
        if laid_by_proc(spell, effect) {
            return Some(match Registry::embedded().proc_look(spell) {
                Some(_) => Of::Proc(spell),
                None => Of::Spell(spell),
            });
        }
    }
    let zone_lays = practice
        .arena
        .fighters()
        .get(actor)
        .is_some_and(|fighter| {
            fighter.areas.iter().any(|area| {
                area.stage == arena_sim::zones::Stage::Zone
                    && area.spell != spell
                    && area.spell.spell().zone_rules().any(|rule| {
                        rule.effects.iter().any(|e| {
                            matches!(e, arena_sim::spells::SpellEffect::ApplyAura { spell: of, .. } if *of == spell)
                        })
                    })
            })
        });
    zone_lays.then_some(Of::Spell(spell))
}

/// Whether effect number `effect` of `spell` is one its proc lays on the
/// unit that set it off (`to = "Other"`, ADR 0114: Contaminated).
fn laid_by_proc(spell: SpellId, effect: u8) -> bool {
    let def = spell.spell();
    let Some(leaf) = def.leaves().get(usize::from(effect)).copied() else {
        return false;
    };
    def.effects.iter().any(|e| match e {
        arena_sim::spells::SpellEffect::Proc { rule, .. } => {
            rule.to == arena_sim::data::ProcRecipient::Other
                && rule.effects.iter().any(|e| std::ptr::eq(e, leaf))
        }
        _ => false,
    })
}

/// The look an aura's motes draw: its spell's, or for one its proc laid
/// on the unit that set it off, the registry's `procs` look when there is
/// one (Contaminated, apart from the Shroud on the ally).
pub(super) fn aura_look(registry: &Registry, spell: SpellId, effect: u8) -> (&Look, bool) {
    match registry.proc_look(spell) {
        Some(look) if laid_by_proc(spell, effect) => (look, true),
        _ => (registry.look(spell), false),
    }
}

/// An aura laid without a cast ([`uncast`]): a burst on its bearer at its
/// look's `periodic` scale (a proc's own look at full scale), once a tick;
/// no flash, no clip, nothing flying.
pub(super) fn flare(practice: &mut Practice, actor: usize, target: usize, spell: SpellId, of: Of) {
    if !practice.shows(target) {
        return;
    }
    let Some(look) = Registry::embedded().look_of(of) else {
        return;
    };
    let Some(impact) = look.parts.impact else {
        return;
    };
    let scale = match of {
        Of::Proc(_) => 1.0,
        _ => impact.periodic,
    };
    let tick = practice.arena.tick();
    if scale <= 0.0 || !practice.vfx.first((tick, actor, target, spell)) {
        return;
    }
    let seed = seed(tick, actor, target, spell);
    practice.vfx.impact(target, of, scale, seed);
}

/// What a strain's jump draws (`Spread`, ADR 0116, ADR 0127: Catching
/// Fever): a thread of the strain's `trail` from the carrier `from` to the
/// new host `to`, when the viewer sees both; the copy's aura that follows
/// then draws no cast ([`uncast`]).
pub(crate) fn on_spread(
    practice: &mut Practice,
    actor: usize,
    (from, to): (usize, usize),
    spell: SpellId,
) {
    let tick = practice.arena.tick();
    practice.vfx.note_spread((tick, actor, to, spell));
    if !practice.shows(from) || !practice.shows(to) {
        return;
    }
    if Registry::embedded().look(spell).parts.trail.is_none() {
        return;
    }
    let fighters = practice.arena.fighters();
    let at = |unit: usize| {
        practice
            .vfx
            .seen
            .get(unit)
            .copied()
            .flatten()
            .or_else(|| fighters.get(unit).map(|fighter| world(fighter.position)))
    };
    let (Some(start), Some(end)) = (at(from), at(to)) else {
        return;
    };
    let limit = practice.vfx.limits.trails;
    push_capped(
        &mut practice.vfx.streaks,
        limit,
        Streak {
            unit: to,
            spell,
            from: start,
            to: end,
            age: 0.0,
        },
    );
}

/// A passive ability drawing only its school's default: its auras and
/// procs draw nothing (a passive's state is no event to show). One that
/// names a look of its own draws it like any ability (ADR 0127, the
/// Sunwarden's White Heat).
pub(super) fn unnamed_passive(registry: &Registry, spell: SpellId) -> bool {
    spell.spell().spell_type == SpellType::Passive && registry.look(spell).fallback
}

/// What an interrupt draws: the interrupter's flash and its blow on the
/// unit whose cast it stopped.
pub(crate) fn on_interrupt(practice: &mut Practice, by: Interrupter, target: usize) {
    flash(practice, by.actor, by.spell);
    if by.actor != target {
        strike(practice, by.actor, target, by.spell);
        let stopped = |found: &mut effects::Found| found.interrupted = true;
        practice.vfx.also(target, by.spell, stopped);
    }
}

/// Whether `unit` stands stunned.
pub(super) fn stunned(unit: &arena_sim::arena::Combatant) -> bool {
    let controls = unit.auras.controls();
    controls.has(arena_sim::spells::Control::Stun)
}

/// An aura leaving `unit` because it broke (`AuraRemoved`): a shield's is
/// kept for the blow that broke it, which may show it (`impact.more`).
pub(crate) fn on_broken(practice: &mut Practice, unit: usize, spell: SpellId, effect: u8) {
    let shield = arena_sim::auras::aura_spec(spell, effect)
        .is_some_and(|spec| spec.effect == AuraEffect::Shield);
    if shield {
        let tick = practice.arena.tick();
        practice.vfx.note_broken(tick, unit);
    }
}

/// What a completed cast draws: the flash of an instant one (one that
/// reaches nobody included; [`lands_later`] ones flash as they land), or of a timed one whose look names one
/// (`cast.flash`, ADR 0132), its glow having just ended. Noted for the
/// tick, so the summons it eats draw as its own. A cast paid in health
/// also bursts the registry's `costs.health` look on its caster (ADR
/// 0108: a small bleed as the Bloodbinder pays), once a tick per spell;
/// none when an aura moved the cost to a resource (Blood Tithe).
///
/// A purge of an enemy flies at `target` whether or not it finds anything
/// to take; and a teleport or swap of a hub's practice post, which nothing
/// moves (ADR 0075), opens and shuts its cuts as on anyone.
pub(crate) fn on_completed(
    practice: &mut Practice,
    actor: usize,
    target: Option<usize>,
    spell: SpellId,
) {
    paid_in_health(practice, actor, spell);
    if lands_later(spell) {
        return;
    }
    let tick = practice.arena.tick();
    practice.vfx.note_completed(tick, actor, spell);
    flash(practice, actor, spell);
    if let Some(target) = target.filter(|&target| target != actor) {
        if (purges(spell) || transfers(spell)) && practice.shows(actor) {
            throw(practice, actor, target, spell, true);
        }
        through_post(practice, actor, target, spell);
        tow::throw(practice, actor, target, spell);
    }
    loose(practice, actor, spell);
    release(practice, actor, spell);
}

/// Whether an instant `spell` acts after its cast, from the ground or its
/// anchors (a delayed area, a lasting zone): those draw it, and its
/// caster's flash comes with its first blow ([`on_blow`]).
fn lands_later(spell: SpellId) -> bool {
    let def = spell.spell();
    let later = |area: &arena_sim::area::Area| area.delay_ticks > 0 || area.zone.is_some();
    def.cast_ticks == 0 && def.area.as_ref().is_some_and(later)
}

/// The cuts of `actor`'s teleport or swap of `target`, a practice post that
/// stays where it stands: no `Displaced` tells of it.
fn through_post(practice: &mut Practice, actor: usize, target: usize, spell: SpellId) {
    use arena_sim::anchors::{self, AnchorFrom};
    use arena_sim::spells::SpellEffect;
    let arena = &practice.arena;
    let post = arena.slots().get(target);
    if !post.is_some_and(|slot| slot.occupant.is_post()) || !practice.shows(actor) {
        return;
    }
    let (Some(by), Some(unit)) = (arena.fighters().get(actor), arena.fighters().get(target)) else {
        return;
    };
    let (mine, its) = (by.position, unit.position);
    let moves = |found: fn(&SpellEffect) -> bool| spell.spell().leaves().iter().any(|e| found(e));
    if moves(|effect| matches!(effect, SpellEffect::Swap { .. })) {
        on_displaced(practice, Some(actor), target, spell, true, (its, mine));
        on_displaced(practice, Some(actor), actor, spell, true, (mine, its));
    } else if moves(|effect| matches!(effect, SpellEffect::TeleportTarget { .. })) {
        // To its caster's anchor, still open as nothing went through it.
        let to = spell.spell().anchor.and_then(|used| {
            let from = match used.from {
                AnchorFrom::Caster => mine,
                AnchorFrom::Target => its,
            };
            let found = anchors::find(&by.anchors, &used, from, &[]);
            found.first().map(|&at| by.anchors[at].centre)
        });
        if let Some(to) = to {
            on_displaced(practice, Some(actor), target, spell, true, (its, to));
        }
    }
}

/// A timed cast of a shown unit leaves its hand: the flash its look names,
/// and the shake.
pub(super) fn loose(practice: &mut Practice, actor: usize, spell: SpellId) {
    if spell.spell().cast_ticks == 0 || !practice.shows(actor) {
        return;
    }
    released(practice, actor, spell);
    let moments = &Registry::embedded().look(spell).fx;
    if moments.as_ref().is_some_and(|moments| moments.looses) {
        push_flash(practice, actor, spell);
    }
}

/// Starts the flash of `spell` at `actor`'s hand.
fn push_flash(practice: &mut Practice, actor: usize, spell: SpellId) {
    let limit = practice.vfx.limits.flashes;
    let flash = Flash {
        unit: actor,
        spell,
        age: 0.0,
        began: None,
        palm: None,
    };
    push_capped(&mut practice.vfx.flashes, limit, flash);
}

/// A timed cast completing strikes: its caster's character plays the
/// release of the performance the look names, if any (ADR 0134).
pub(super) fn release(practice: &mut Practice, actor: usize, spell: SpellId) {
    let clip = Registry::embedded().look(spell).parts.clip;
    if let Some(clip) = clip.filter(|clip| crate::spell_clips::named(*clip).is_some())
        && spell.spell().cast_ticks > 0
        && practice.shows(actor)
    {
        let tick = practice.arena.tick();
        practice.vfx.ask(actor, tick, clip);
    }
}

/// The burst of a health cost on `actor` as its cast of `spell` completes,
/// when it paid one (its definition as it casts it: an aura paying the
/// cost in a resource leaves none) and the viewer sees it. The waiver is
/// read from the caster's auras as the event arrives (no event carries
/// what a cast paid): a cast completing on the tick Blood Tithe lands
/// or fades, or a snapshot a tick off its event online, may show or miss
/// the bleed (a known cosmetic edge, UI-REVIEW.md).
fn paid_in_health(practice: &mut Practice, actor: usize, spell: SpellId) {
    let Some(look) = Registry::embedded().health_cost() else {
        return;
    };
    if look.parts.impact.is_none() || !practice.shows(actor) {
        return;
    }
    let paid = practice
        .arena
        .fighters()
        .get(actor)
        .is_some_and(|fighter| fighter.health > 0 && fighter.spell(spell).health_cost > 0);
    if !paid {
        return;
    }
    // Keyed apart from the blows and the flash (no unit has these
    // indices).
    let tick = practice.arena.tick();
    if !practice.vfx.first((tick, actor, usize::MAX - 1, spell)) {
        return;
    }
    let seed = hash(
        tick as u32,
        (actor as u32) ^ 0x5b_0000 ^ ((spell.index() as u32) << 8),
    );
    practice.vfx.impact(actor, Of::HealthCost, 1.0, seed);
}

/// What a link moving health draws (`Transferred`, ADR 0113, 0127): a
/// pulse along the link from the unit `from` to `to` in the link
/// ability's `trail`, once a tick per pair: a share of a blow (Kinbond's,
/// Communion of Blood's split) from the struck unit to the one that takes
/// the share, a heal's echo or a bond's overheal from the unit healed to
/// the one that gains it, Exchanged Hearts' swap from the unit that lost
/// health to the one that gained it; when the viewer sees both ends. A transfer without a
/// link ability, or one whose look has no trail, draws nothing.
pub(crate) fn on_transferred(
    practice: &mut Practice,
    (from, to): (usize, usize),
    link: Option<SpellId>,
) {
    let Some(spell) = link else {
        return;
    };
    if from == to || !practice.shows(from) || !practice.shows(to) {
        return;
    }
    if Registry::embedded().look(spell).parts.trail.is_none() {
        return;
    }
    // Keyed apart from the blows (whose caster is never this index).
    let tick = practice.arena.tick();
    if !practice.vfx.first((tick, usize::MAX - 2 - from, to, spell)) {
        return;
    }
    let fighters = practice.arena.fighters();
    let at = |unit: usize| {
        practice
            .vfx
            .seen
            .get(unit)
            .copied()
            .flatten()
            .or_else(|| fighters.get(unit).map(|fighter| world(fighter.position)))
    };
    let (Some(start), Some(end)) = (at(from), at(to)) else {
        return;
    };
    let limit = practice.vfx.limits.trails;
    push_capped(
        &mut practice.vfx.streaks,
        limit,
        Streak {
            unit: to,
            spell,
            from: start,
            to: end,
            age: 0.0,
        },
    );
}

/// `actor`'s `spell` opened an anchor (ADR 0117): an instant one's gesture
/// and flash, which nothing else tells of (Score the Air). The anchor
/// itself is drawn from the state (`anchor_markers.rs`).
pub(crate) fn on_opened(practice: &mut Practice, actor: usize, spell: SpellId) {
    flash(practice, actor, spell);
}

/// What a unit rising draws (`Summoned`, ADR 0110): its kind's rising
/// burst on it, when the viewer sees it.
pub(crate) fn on_summoned(practice: &mut Practice, unit: usize) {
    let Some(kind) = practice
        .arena
        .fighters()
        .get(unit)
        .and_then(|fighter| fighter.unit)
        .map(|summon| summon.kind)
    else {
        return;
    };
    if Registry::embedded().look_of(Of::Rise(kind)).is_none() || !practice.shows(unit) {
        return;
    }
    let tick = practice.arena.tick();
    let seed = hash(tick as u32, (unit as u32) ^ 0xa5_0000);
    practice.vfx.impact(unit, Of::Rise(kind), 1.0, seed);
}

/// What a unit gone without being killed draws (`Despawned`, ADR 0110):
/// one its owner's cast ate this tick (Ossuary Mantle) streaks from where
/// it was last drawn to its owner along that cast's trail, when the viewer
/// sees the owner. One spent by an area ends that area (Carrion Bloom's
/// burst is its `ground_end`). Any other end (expired, replaced, its owner
/// fallen) draws nothing of its own.
pub(crate) fn on_despawned(practice: &mut Practice, unit: usize, why: Despawn) {
    if why != Despawn::Consumed {
        return;
    }
    let tick = practice.arena.tick();
    if let Some(eaten) = practice.vfx.eaten.get_mut(unit) {
        *eaten = Some((tick, false));
    }
    let fighters = practice.arena.fighters();
    let Some(owner) = fighters
        .get(unit)
        .and_then(|fighter| fighter.unit)
        .map(|summon| summon.owner)
    else {
        return;
    };
    if !practice.shows(owner) {
        return;
    }
    let tick = practice.arena.tick();
    let data = arena_sim::data::CombatData::embedded();
    let eater = practice
        .vfx
        .completed
        .iter()
        .filter(|&&(at, actor, _)| at == tick && actor == owner)
        .map(|&(_, _, spell)| spell)
        .find(|&spell| {
            data.ability(spell)
                .summons
                .as_ref()
                .is_some_and(|summons| summons.consume > 0 || summons.consume_all)
        });
    let Some(spell) = eater else {
        practice.vfx.edges.note_spent(unit);
        if let Some(Some((_, burst))) = practice.vfx.eaten.get_mut(unit) {
            *burst = true;
        }
        return;
    };
    if Registry::embedded().look(spell).parts.trail.is_none() {
        return;
    }
    let at = |actor: usize| {
        practice
            .vfx
            .seen
            .get(actor)
            .copied()
            .flatten()
            .unwrap_or_else(|| world(fighters[actor].position))
    };
    let (from, to) = (at(unit), at(owner));
    let limit = practice.vfx.limits.trails;
    push_capped(
        &mut practice.vfx.streaks,
        limit,
        Streak {
            unit: owner,
            spell,
            from,
            to,
            age: 0.0,
        },
    );
}

/// What a parried blow draws (`Parried`, ADR 0104): the burst of the
/// parrier's parry stance look on the parrier (its glint), and a parried
/// weapon swing its arc on the attacker, with no burst.
pub(crate) fn on_parried(practice: &mut Practice, actor: usize, parrier: usize, source: Source) {
    if source == Source::AutoAttack {
        weapon_blow(practice, actor, None);
    }
    if !practice.shows(parrier) {
        return;
    }
    let stance = practice.arena.fighters().get(parrier).and_then(|fighter| {
        fighter
            .auras
            .iter()
            .find(|aura| {
                matches!(
                    aura.spec().map(|s| s.effect),
                    Some(AuraEffect::Parry { .. })
                )
            })
            .map(|aura| aura.spell)
    });
    let Some(spell) = stance else {
        return;
    };
    if Registry::embedded().look(spell).parts.impact.is_none() {
        return;
    }
    let tick = practice.arena.tick();
    if !practice.vfx.first((tick, actor, parrier, spell)) {
        return;
    }
    let seed = seed(tick, actor, parrier, spell);
    let from = practice.shows(actor).then_some(actor);
    practice.vfx.blow(from, parrier, Of::Spell(spell), seed);
}

/// A weapon swing of `actor` (its auto attack) landing on `target`, or
/// turned (`None`): its class's swing look sweeps its arc and asks its
/// clip, and bursts on a shown target. A summoned unit's swing draws its
/// unit's `swing` look the same way (a Ghoul's claw) and is noted for the
/// tick; a summon or a class without one draws nothing.
fn weapon_blow(practice: &mut Practice, actor: usize, target: Option<usize>) {
    let Some(fighter) = practice.arena.fighters().get(actor) else {
        return;
    };
    let tick = practice.arena.tick();
    let (of, look) = match fighter.unit {
        Some(summon) => {
            if let Some(target) = target {
                practice.vfx.note_claw(tick, summon.owner, target);
            }
            let of = Of::Claw(summon.kind);
            match Registry::embedded().look_of(of) {
                Some(look) => (of, look),
                None => return,
            }
        }
        None => {
            let class = fighter.class;
            match Registry::embedded().swing(class) {
                Some(look) => (Of::Weapon(class), look),
                None => return,
            }
        }
    };
    if practice.shows(actor) {
        if let Some(swung) = practice.vfx.swung.get_mut(actor) {
            *swung = Some(tick);
        }
        if let Some(clip) = look.parts.clip {
            practice.vfx.ask(actor, tick, clip);
        }
        if look.parts.swing.is_some() {
            practice.vfx.swing(actor, of);
        }
    }
    if let Some(target) = target
        && look.parts.impact.is_some()
        && practice.shows(target)
    {
        let seed = hash(
            tick as u32,
            (actor as u32) ^ ((target as u32) << 8) ^ 0xff_0000,
        );
        let from = practice.shows(actor).then_some(actor);
        practice.vfx.blow(from, target, of, seed);
    }
}

pub(super) fn seed(tick: u64, actor: usize, target: usize, spell: SpellId) -> u32 {
    hash(
        tick as u32,
        (actor as u32) ^ ((target as u32) << 8) ^ ((spell.index() as u32) << 16),
    )
}

/// Shakes the view as a shown `actor` releases `spell`, when its look asks
/// (`cast.shake`): an instant one's flash, a timed one's completion.
pub(super) fn released(practice: &mut Practice, actor: usize, spell: SpellId) {
    let registry = Registry::embedded();
    let Some(moments) = &registry.look(spell).fx else {
        return;
    };
    if moments.cast_shake <= 0.0 || !practice.shows(actor) {
        return;
    }
    if let Some(fighter) = practice.arena.fighters().get(actor) {
        let at = crate::world(fighter.position) + Vec3::Y * registry.body.chest;
        Effects::shake(&mut practice.vfx.shakes, moments.cast_shake, at);
    }
}

/// What `actor`'s instant `spell` draws on its caster, once a tick, when
/// the viewer sees the caster: the brief hand glow of its cast part, the
/// sweep of its swing part, and the clip its look asks for.
pub(super) fn flash(practice: &mut Practice, actor: usize, spell: SpellId) {
    if spell.spell().cast_ticks > 0 || !practice.shows(actor) {
        return;
    }
    let tick = practice.arena.tick();
    practice.vfx.note_completed(tick, actor, spell);
    let parts = &Registry::embedded().look(spell).parts;
    if parts.cast.is_none() && parts.swing.is_none() && parts.clip.is_none() {
        return;
    }
    // Keyed apart from the blows (no unit has this index), so an instant
    // spell striking its own caster still draws its impact.
    let tick = practice.arena.tick();
    if !practice.vfx.first((tick, actor, usize::MAX, spell)) {
        return;
    }
    released(practice, actor, spell);
    if parts.cast.is_some() {
        push_flash(practice, actor, spell);
    }
    if parts.swing.is_some() {
        practice.vfx.swing(actor, Of::Spell(spell));
    }
    if let Some(clip) = parts.clip
        && !(stance(spell) && hands_full(practice, actor, spell))
    {
        practice.vfx.ask(actor, tick, clip);
    }
}

/// `actor`'s `spell` landing on `target`, once a tick however many events
/// say so: a projectile from a shown caster for a single-target spell
/// (its impact waits for it; an area's blows burst where they land, and
/// nothing flies at oneself), else the impact. Nothing on a unit hidden
/// from the viewer.
pub(super) fn strike(practice: &mut Practice, actor: usize, target: usize, spell: SpellId) {
    // What flew as empty when its cast went off took something after all.
    let shot = practice.vfx.projectiles.iter_mut().find(|shot| {
        shot.empty
            && shot.age == 0.0
            && (shot.actor, shot.target, shot.spell) == (actor, target, spell)
    });
    if let Some(shot) = shot {
        shot.empty = false;
        return;
    }
    throw(practice, actor, target, spell, false);
}

/// [`strike`], or (`empty`) only the flight of one that does nothing.
pub(super) fn throw(
    practice: &mut Practice,
    actor: usize,
    target: usize,
    spell: SpellId,
    empty: bool,
) {
    if !practice.shows(target) {
        return;
    }
    let look = Registry::embedded().look(spell);
    if empty && look.parts.projectile.is_none() {
        return;
    }
    if look.parts.projectile.is_none() && look.parts.impact.is_none() {
        return;
    }
    let tick = practice.arena.tick();
    if !practice.vfx.first((tick, actor, target, spell)) {
        return;
    }
    let seed = seed(tick, actor, target, spell);
    // An area lands on everybody in it at once; a channel's pulses go out to
    // each from the one who channels (Floodtide Canticle's swells).
    let def = spell.spell();
    let sent = def.area.is_none() || def.channel.is_some();
    let flies = actor != target && practice.shows(actor) && sent;
    if look.parts.projectile.is_some() && flies {
        let limit = practice.vfx.limits.projectiles;
        push_capped(
            &mut practice.vfx.projectiles,
            limit,
            Projectile {
                actor,
                target,
                spell,
                seed,
                age: 0.0,
                flight: None,
                back: false,
                empty,
                palm: None,
                found: effects::Found::default(),
            },
        );
        return;
    }
    if look.parts.impact.is_some() {
        let from = practice.shows(actor).then_some(actor);
        practice.vfx.blow(from, target, Of::Spell(spell), seed);
        let stunned =
            practice.arena.fighters().get(target).is_some_and(|unit| {
                stunned(unit) || unit.health == 0 && practice.vfx.stunned[target]
            });
        let shield_broken = practice.vfx.broke(tick, target);
        practice.vfx.also(target, spell, |found| {
            found.stunned = stunned;
            found.shield_broken = shield_broken;
        });
    }
}

/// What a displacement draws: the mover's instant cast (a charge, a leap
/// or a knockback that neither damages nor lays an aura still flashes,
/// sweeps and asks its clip, once a tick, ADR 0127), and a teleport's or
/// swap's streak from where `target` left to where it landed. Timed moves
/// draw their trail from the state instead.
pub(crate) fn on_displaced(
    practice: &mut Practice,
    actor: Option<usize>,
    target: usize,
    spell: SpellId,
    teleport: bool,
    (from, to): (Position, Position),
) {
    if let Some(actor) = actor {
        flash(practice, actor, spell);
    }
    if !teleport || !practice.shows(target) {
        return;
    }
    if Registry::embedded().look(spell).parts.trail.is_none() {
        return;
    }
    let limit = practice.vfx.limits.trails;
    push_capped(
        &mut practice.vfx.streaks,
        limit,
        Streak {
            unit: target,
            spell,
            from: world(from),
            to: world(to),
            age: 0.0,
        },
    );
    let passed = crate::audio::Moment::Passed {
        unit: target,
        by: actor.filter(|&actor| practice.shows(actor)),
        spell,
        at: world(from),
    };
    crate::audio::note(&mut practice.vfx.moments, passed);
    // Through one of its caster's anchors (Stepthrough, Misplace).
    let arena = &practice.arena;
    if let Some(used) = spell.spell().anchor.filter(|used| used.consume) {
        let hostile = arena.team(actor.unwrap_or(target)) != arena.team(0);
        let path = (world(from), world(to));
        practice.vfx.rifts.pass(used.kind, hostile, path);
    }
}

/// Pushes a lightning bolt, dropping the oldest past the registry's cap.
pub(crate) fn push_zap(zaps: &mut Vec<lightning::Zap>, zap: lightning::Zap) {
    push_capped(zaps, Registry::embedded().limits.lightning, zap);
}
