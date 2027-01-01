//! The combat log's feed (ADR 0123): the authoritative events a reader
//! learns a kit from, in local actor order, published to the page for a
//! moment each so it can keep its own ring buffer (the page turns them into
//! lines and the death recap). A network session feeds it only the events
//! the server sent this player, so nothing hidden from it ever reaches the
//! log (ADR 0109, ADR 0112).
use std::collections::VecDeque;
use std::fmt::Write;

use arena_protocol::{WireEvent, WireSource};
use arena_sim::arena::{
    ArenaEvent, AuraRemoval, Combatant, Displacement, Position, Resisted, Source,
};
use arena_sim::auras::{AuraEffect, aura_spec};
use arena_sim::links::Transfer;
use arena_sim::spells::{Control, Polarity, SpellId};

/// How long an entry stays published: the page records each id once.
const LIFETIME: f32 = 1.2;
/// Most entries published at once; a burst past it drops the oldest.
pub(crate) const CAPACITY: usize = 128;

/// One logged event and, for crowd control, the step of its diminishing
/// returns it landed at (1 for full; 0 for anything else); for a death,
/// the fallen's health as its tick began when known, so the page credits
/// the killing blow as the rules do (the first hit that brought it to 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Logged {
    pub event: ArenaEvent,
    pub dr_step: u8,
    pub health: Option<u32>,
}

pub(crate) struct Entry {
    pub id: u64,
    pub tick: u64,
    pub logged: Logged,
    pub age: f32,
}

#[derive(Default)]
pub(crate) struct CombatLog {
    next_id: u64,
    pub entries: VecDeque<Entry>,
    /// Each fighter's health after the last local tick recorded, and that
    /// tick: the next tick's health as it began.
    health: Option<(u64, Vec<u32>)>,
}

impl CombatLog {
    /// Records `logged` from tick `tick` if the log shows its kind.
    pub fn record(&mut self, tick: u64, logged: Logged) {
        if !shows(&logged.event) {
            return;
        }
        self.next_id += 1;
        if self.entries.len() == CAPACITY {
            self.entries.pop_front();
        }
        self.entries.push_back(Entry {
            id: self.next_id,
            tick,
            logged,
            age: 0.0,
        });
    }

    /// Records a local round's event, its crowd control's diminishing
    /// returns step read from `fighters` (the state after the tick).
    pub fn record_event(&mut self, tick: u64, event: ArenaEvent, fighters: &[Combatant]) {
        let before = match &self.health {
            Some((last, health)) if last.checked_add(1) == Some(tick) => health.as_slice(),
            _ => &[],
        };
        let health = health_before(&event, before);
        // The local player (actor 0) never saw the auras of a fallen enemy
        // hidden from it in stealth (ADR 0123).
        if let ArenaEvent::AuraCleared { concealed_from, .. } = event
            && concealed_from & 1 != 0
        {
            return;
        }
        let dr_step = dr_step(&event, fighters);
        self.record(
            tick,
            Logged {
                event,
                dr_step,
                health,
            },
        );
    }

    /// Notes each fighter's health after local tick `tick`, for the deaths
    /// of the next.
    pub fn end_tick(&mut self, tick: u64, fighters: &[Combatant]) {
        self.health = Some((tick, healths(fighters)));
    }

    pub fn advance(&mut self, seconds: f32) {
        for entry in &mut self.entries {
            entry.age += seconds;
        }
        while self.entries.front().is_some_and(|e| e.age >= LIFETIME) {
            self.entries.pop_front();
        }
    }
}

/// Whether the log has a line for this event: blows, heals, shields,
/// immunities and parries, auras and crowd control, interrupts, dispels,
/// moves, summons, links, spreads and deaths. Casts, jumps, anchors, the
/// round's end and refusals are not combat lines.
pub(crate) fn shows(event: &ArenaEvent) -> bool {
    match event {
        ArenaEvent::CastInterrupted { by, .. } => by.is_some(),
        ArenaEvent::Hit { .. }
        | ArenaEvent::Healed { .. }
        | ArenaEvent::Absorbed { .. }
        | ArenaEvent::Immune { .. }
        | ArenaEvent::Parried { .. }
        | ArenaEvent::AuraApplied { .. }
        | ArenaEvent::AuraRefreshed { .. }
        | ArenaEvent::AuraRemoved { .. }
        | ArenaEvent::ControlApplied { .. }
        | ArenaEvent::ControlBroken { .. }
        | ArenaEvent::ControlResisted { .. }
        | ArenaEvent::Dispelled { .. }
        | ArenaEvent::Displaced { .. }
        | ArenaEvent::DisplacementResisted { .. }
        | ArenaEvent::Summoned { .. }
        | ArenaEvent::Transferred { .. }
        | ArenaEvent::Spread { .. }
        | ArenaEvent::Died { .. }
        | ArenaEvent::AuraCleared { .. } => true,
        ArenaEvent::Jumped { .. }
        | ArenaEvent::Moved { .. }
        | ArenaEvent::CastStarted { .. }
        | ArenaEvent::CastCompleted { .. }
        | ArenaEvent::Despawned { .. }
        | ArenaEvent::Regrown { .. }
        | ArenaEvent::AreaResolved { .. }
        | ArenaEvent::Anchor { .. }
        | ArenaEvent::Wall { .. }
        | ArenaEvent::Finished(_)
        | ArenaEvent::Rejected { .. } => false,
    }
}

/// The step of its diminishing returns a crowd control landed at, read
/// from its target's state after the tick (1: full); 0 for other events.
fn dr_step(event: &ArenaEvent, fighters: &[Combatant]) -> u8 {
    let ArenaEvent::ControlApplied {
        target, control, ..
    } = *event
    else {
        return 0;
    };
    let kind = arena_sim::data::CombatData::embedded()
        .rules()
        .diminishing_returns
        .kinds
        .of(control);
    fighters
        .get(target)
        .map_or(0, |fighter| fighter.diminishing.entry(kind).applications)
}

/// Each fighter's health, in order.
pub(crate) fn healths(fighters: &[Combatant]) -> Vec<u32> {
    fighters.iter().map(|fighter| fighter.health).collect()
}

/// For a death, the fallen's health in `before` (each fighter's as the
/// tick began; empty when unknown).
fn health_before(event: &ArenaEvent, before: &[u32]) -> Option<u32> {
    match *event {
        ArenaEvent::Died { actor, .. } => before.get(actor).copied(),
        _ => None,
    }
}

/// How many applications of one diminishing returns kind land before the
/// target is immune (the data's steps above 0).
fn dr_steps() -> usize {
    arena_sim::data::CombatData::embedded()
        .rules()
        .diminishing_returns
        .steps_percent
        .iter()
        .filter(|&&percent| percent > 0)
        .count()
}

/// The log's copy of a server event, its actors renamed through `local`
/// (the session's local order; `None` drops the event), its crowd
/// control's step read from `fighters` (local order, this snapshot's) and
/// a death's health as the tick began from `before` (local order, empty
/// when unknown).
pub(crate) fn from_wire(
    event: WireEvent,
    local: impl Fn(u8) -> Option<usize>,
    fighters: &[Combatant],
    before: &[u32],
) -> Option<Logged> {
    let event = match event {
        WireEvent::CastInterrupted {
            actor,
            spell,
            reason,
            by: Some(by),
        } => ArenaEvent::CastInterrupted {
            actor: local(actor)?,
            spell: spell.into(),
            reason: reason.into(),
            by: Some(by.interrupter(&local)?),
        },
        WireEvent::Hit {
            actor,
            target,
            damage,
            source,
            critical,
        } => ArenaEvent::Hit {
            actor: local(actor)?,
            target: local(target)?,
            damage,
            source: source.into(),
            critical,
        },
        WireEvent::Healed {
            actor,
            target,
            amount,
            source,
            critical,
        } => ArenaEvent::Healed {
            actor: local(actor)?,
            target: local(target)?,
            amount,
            source: source.into(),
            critical,
        },
        WireEvent::Absorbed {
            actor,
            target,
            amount,
            source,
            shield_caster,
            shield,
        } => ArenaEvent::Absorbed {
            actor: local(actor)?,
            target: local(target)?,
            amount,
            source: source.into(),
            shield_caster: local(shield_caster)?,
            shield: shield.into(),
        },
        WireEvent::Immune {
            actor,
            target,
            source,
        } => ArenaEvent::Immune {
            actor: local(actor)?,
            target: local(target)?,
            source: source.into(),
        },
        WireEvent::Parried {
            actor,
            target,
            source,
        } => ArenaEvent::Parried {
            actor: local(actor)?,
            target: local(target)?,
            source: source.into(),
        },
        WireEvent::AuraApplied {
            actor,
            target,
            spell,
            effect,
            duration_ticks,
        } => ArenaEvent::AuraApplied {
            actor: local(actor)?,
            target: local(target)?,
            spell: spell.into(),
            effect,
            duration_ticks,
        },
        WireEvent::AuraRefreshed {
            actor,
            target,
            spell,
            effect,
            duration_ticks,
        } => ArenaEvent::AuraRefreshed {
            actor: local(actor)?,
            target: local(target)?,
            spell: spell.into(),
            effect,
            duration_ticks,
        },
        WireEvent::AuraRemoved {
            actor,
            target,
            spell,
            effect,
            reason,
        } => ArenaEvent::AuraRemoved {
            actor: local(actor)?,
            target: local(target)?,
            spell: spell.into(),
            effect,
            reason: reason.into(),
        },
        WireEvent::ControlApplied {
            actor,
            target,
            spell,
            control,
            duration_ticks,
        } => ArenaEvent::ControlApplied {
            actor: local(actor)?,
            target: local(target)?,
            spell: spell.into(),
            control: control.into(),
            duration_ticks,
        },
        WireEvent::ControlBroken {
            actor,
            target,
            spell,
            control,
            by,
        } => ArenaEvent::ControlBroken {
            actor: local(actor)?,
            target: local(target)?,
            spell: spell.into(),
            control: control.into(),
            by: match by {
                None => None,
                Some(by) => Some(local(by)?),
            },
        },
        WireEvent::ControlResisted {
            actor,
            target,
            spell,
            control,
            reason,
        } => ArenaEvent::ControlResisted {
            actor: local(actor)?,
            target: local(target)?,
            spell: spell.into(),
            control: control.into(),
            reason: reason.into(),
        },
        WireEvent::Dispelled {
            actor,
            target,
            spell,
            aura_caster,
            aura,
        } => ArenaEvent::Dispelled {
            actor: local(actor)?,
            target: local(target)?,
            spell: spell.into(),
            aura_caster: local(aura_caster)?,
            aura: aura.into(),
        },
        WireEvent::Displaced {
            actor,
            target,
            spell,
            kind,
            from,
            to,
        } => ArenaEvent::Displaced {
            actor: local(actor)?,
            target: local(target)?,
            spell: spell.into(),
            kind: kind.into(),
            from: Position {
                x: from[0],
                z: from[1],
            },
            to: Position { x: to[0], z: to[1] },
        },
        WireEvent::DisplacementResisted {
            actor,
            target,
            spell,
            reason,
        } => ArenaEvent::DisplacementResisted {
            actor: local(actor)?,
            target: local(target)?,
            spell: spell.into(),
            reason: reason.into(),
        },
        WireEvent::Summoned {
            actor,
            unit,
            spell,
            kind,
        } => ArenaEvent::Summoned {
            actor: local(actor)?,
            unit: local(unit)?,
            spell: spell.into(),
            kind: arena_sim::spells::SummonId(kind),
        },
        WireEvent::Transferred {
            actor,
            from,
            to,
            amount,
            kind,
            link,
        } => ArenaEvent::Transferred {
            actor: local(actor)?,
            from: local(from)?,
            to: local(to)?,
            amount,
            kind: kind.into(),
            link: link.map(SpellId::from),
        },
        WireEvent::Spread {
            actor,
            from,
            to,
            spell,
        } => ArenaEvent::Spread {
            actor: local(actor)?,
            from: local(from)?,
            to: local(to)?,
            spell: spell.into(),
        },
        WireEvent::Died {
            actor,
            killer,
            source,
        } => ArenaEvent::Died {
            actor: local(actor)?,
            killer: match killer {
                None => None,
                Some(killer) => Some(local(killer)?),
            },
            source: source.map(|source: WireSource| source.into()),
        },
        // The server sends it only to those who saw the fallen.
        WireEvent::AuraCleared {
            actor,
            target,
            spell,
            effect,
            remaining_ticks,
        } => ArenaEvent::AuraCleared {
            actor: local(actor)?,
            target: local(target)?,
            spell: spell.into(),
            effect,
            remaining_ticks,
            concealed_from: 0,
        },
        _ => return None,
    };
    Some(Logged {
        dr_step: dr_step(&event, fighters),
        health: health_before(&event, before),
        event,
    })
}

/// What kind of effect an aura is, as the page names it, and which crowd
/// control for a control.
pub(crate) fn aura_kind(effect: AuraEffect) -> (&'static str, Option<&'static str>) {
    match effect {
        AuraEffect::DamageOverTime { .. } => ("damageOverTime", None),
        AuraEffect::HealOverTime { .. } => ("healOverTime", None),
        AuraEffect::Control(control) => ("control", Some(control_key(control))),
        AuraEffect::MovementSpeed(_) => ("movement", None),
        AuraEffect::DamageDone(..)
        | AuraEffect::DamageTaken(..)
        | AuraEffect::HealingDone(..)
        | AuraEffect::HealingTaken(_)
        // Resource rates (ADR 0108) show as the modifiers they are.
        | AuraEffect::ResourceRates(_)
        // Procs and ability modifiers (ADR 0114) are buffs that change
        // what happens, shown as modifiers.
        | AuraEffect::Proc
        | AuraEffect::Modify
        | AuraEffect::Mark { .. }
        | AuraEffect::Stance
        | AuraEffect::Levels
        | AuraEffect::Guarded => ("modifier", None),
        AuraEffect::Shield => ("shield", None),
        AuraEffect::Immunity(_) => ("immunity", None),
        AuraEffect::Parry { .. } => ("parry", None),
        // Stealth (ADR 0112): the HUD tints its bearer's own screen.
        AuraEffect::Stealth(_) => ("stealth", None),
        // A link or bond (ADR 0113): its caster's tether.
        AuraEffect::Link(_) => ("link", None),
    }
}

pub(crate) const fn control_key(control: Control) -> &'static str {
    match control {
        Control::Stun => "stun",
        Control::Incapacitate => "incapacitate",
        Control::Fear => "fear",
        Control::Silence => "silence",
        Control::Root => "root",
        Control::Disarm => "disarm",
    }
}

fn source_json(json: &mut String, source: Source) {
    let kind = match source {
        Source::Spell(_) => "spell",
        Source::Periodic(_) => "periodic",
        Source::AutoAttack => "auto",
        Source::Environment => "world",
    };
    let _ = write!(json, r#","source":"{kind}","spell":"#);
    spell_json(json, source.spell());
}

fn spell_json(json: &mut String, spell: Option<SpellId>) {
    match spell {
        Some(spell) => {
            let _ = write!(json, r#""{}""#, spell.key());
        }
        None => json.push_str("null"),
    }
}

fn actor_json(json: &mut String, key: &str, actor: Option<usize>) {
    match actor {
        Some(actor) => {
            let _ = write!(json, r#","{key}":{actor}"#);
        }
        None => {
            let _ = write!(json, r#","{key}":null"#);
        }
    }
}

/// An aura's spell and kind: `"spell"`, then `"aura":{kind, control,
/// debuff}` from the data.
fn aura_json(json: &mut String, spell: SpellId, effect: u8) {
    let _ = write!(json, r#","spell":"{}","aura":"#, spell.key());
    match aura_spec(spell, effect) {
        Some(spec) => {
            let (kind, control) = aura_kind(spec.effect);
            let _ = write!(json, r#"{{"kind":"{kind}","control":"#);
            match control {
                Some(control) => {
                    let _ = write!(json, r#""{control}""#);
                }
                None => json.push_str("null"),
            }
            let _ = write!(json, r#","debuff":{}}}"#, spec.polarity == Polarity::Debuff);
        }
        None => json.push_str("null"),
    }
}

const fn removal_key(reason: AuraRemoval) -> &'static str {
    match reason {
        AuraRemoval::Expired => "expired",
        AuraRemoval::Dispelled => "dispelled",
        AuraRemoval::Broken => "broken",
        AuraRemoval::Replaced => "replaced",
        AuraRemoval::Cancelled => "cancelled",
        AuraRemoval::Consumed => "consumed",
    }
}

const fn resisted_key(reason: Resisted) -> &'static str {
    match reason {
        Resisted::Diminished => "diminished",
        Resisted::Immune => "immune",
        Resisted::Rooted => "rooted",
    }
}

const fn displacement_key(kind: Displacement) -> &'static str {
    match kind {
        Displacement::Knockback => "knockback",
        Displacement::Pull => "pull",
        Displacement::Teleport => "teleport",
        Displacement::Charge => "charge",
        Displacement::Leap => "leap",
        Displacement::Dash => "dash",
    }
}

const fn transfer_key(kind: Transfer) -> &'static str {
    match kind {
        Transfer::Redirected => "redirected",
        Transfer::Shared => "shared",
        Transfer::Echoed => "echoed",
        Transfer::Overhealed => "overhealed",
        Transfer::Swapped => "swapped",
    }
}

/// One entry as the page reads it: `{"id","tick","kind","actor",...}`, the
/// actors by local index, spells by data id, durations in ticks.
fn write_entry(json: &mut String, entry: &Entry) {
    let event = entry.logged.event;
    let kind = match event {
        ArenaEvent::Hit { .. } => "hit",
        ArenaEvent::Healed { .. } => "heal",
        ArenaEvent::Absorbed { .. } => "absorb",
        ArenaEvent::Immune { .. } => "immune",
        ArenaEvent::Parried { .. } => "parry",
        ArenaEvent::AuraApplied { .. } => "auraApplied",
        ArenaEvent::AuraRefreshed { .. } => "auraRefreshed",
        ArenaEvent::AuraRemoved { .. } => "auraRemoved",
        ArenaEvent::ControlApplied { .. } => "control",
        ArenaEvent::ControlBroken { .. } => "controlBroken",
        ArenaEvent::ControlResisted { .. } => "controlResisted",
        ArenaEvent::CastInterrupted { .. } => "interrupt",
        ArenaEvent::Dispelled { .. } => "dispel",
        ArenaEvent::Displaced { .. } => "displaced",
        ArenaEvent::DisplacementResisted { .. } => "displaceResisted",
        ArenaEvent::Summoned { .. } => "summoned",
        ArenaEvent::Transferred { .. } => "transfer",
        ArenaEvent::Spread { .. } => "spread",
        ArenaEvent::Died { .. } => "died",
        ArenaEvent::AuraCleared { .. } => "auraCleared",
        _ => return,
    };
    let _ = write!(
        json,
        r#"{{"id":{},"tick":{},"kind":"{kind}""#,
        entry.id, entry.tick
    );
    match event {
        ArenaEvent::Hit {
            actor,
            target,
            damage: amount,
            source,
            critical,
        }
        | ArenaEvent::Healed {
            actor,
            target,
            amount,
            source,
            critical,
        } => {
            let _ = write!(
                json,
                r#","actor":{actor},"target":{target},"amount":{amount}"#
            );
            source_json(json, source);
            if critical {
                json.push_str(r#","critical":true"#);
            }
        }
        ArenaEvent::Absorbed {
            actor,
            target,
            amount,
            source,
            shield_caster,
            shield,
        } => {
            let _ = write!(
                json,
                r#","actor":{actor},"target":{target},"amount":{amount}"#
            );
            source_json(json, source);
            let _ = write!(
                json,
                r#","shield":"{}","shieldCaster":{shield_caster}"#,
                shield.key()
            );
        }
        ArenaEvent::Immune {
            actor,
            target,
            source,
        }
        | ArenaEvent::Parried {
            actor,
            target,
            source,
        } => {
            let _ = write!(json, r#","actor":{actor},"target":{target}"#);
            source_json(json, source);
        }
        ArenaEvent::AuraApplied {
            actor,
            target,
            spell,
            effect,
            duration_ticks: ticks,
        }
        | ArenaEvent::AuraRefreshed {
            actor,
            target,
            spell,
            effect,
            duration_ticks: ticks,
        }
        | ArenaEvent::AuraCleared {
            actor,
            target,
            spell,
            effect,
            remaining_ticks: ticks,
            ..
        } => {
            let _ = write!(json, r#","actor":{actor},"target":{target}"#);
            aura_json(json, spell, effect);
            let _ = write!(json, r#","ticks":{ticks}"#);
        }
        ArenaEvent::AuraRemoved {
            actor,
            target,
            spell,
            effect,
            reason,
        } => {
            let _ = write!(json, r#","actor":{actor},"target":{target}"#);
            aura_json(json, spell, effect);
            let _ = write!(json, r#","reason":"{}""#, removal_key(reason));
        }
        ArenaEvent::ControlApplied {
            actor,
            target,
            spell,
            control,
            duration_ticks,
        } => {
            let _ = write!(
                json,
                r#","actor":{actor},"target":{target},"spell":"{}","control":"{}","ticks":{duration_ticks},"dr":{{"step":{},"of":{}}}"#,
                spell.key(),
                control_key(control),
                entry.logged.dr_step,
                dr_steps(),
            );
        }
        ArenaEvent::ControlBroken {
            actor,
            target,
            spell,
            control,
            by,
        } => {
            let _ = write!(
                json,
                r#","actor":{actor},"target":{target},"spell":"{}","control":"{}""#,
                spell.key(),
                control_key(control),
            );
            actor_json(json, "by", by);
        }
        ArenaEvent::ControlResisted {
            actor,
            target,
            spell,
            control,
            reason,
        } => {
            let _ = write!(
                json,
                r#","actor":{actor},"target":{target},"spell":"{}","control":"{}","reason":"{}""#,
                spell.key(),
                control_key(control),
                resisted_key(reason),
            );
        }
        // The interrupter acts on the caster it stopped.
        ArenaEvent::CastInterrupted {
            actor,
            spell,
            by: Some(by),
            ..
        } => {
            let _ = write!(
                json,
                r#","actor":{},"target":{actor},"spell":"{}","stopped":"{}","ticks":{}"#,
                by.actor,
                by.spell.key(),
                spell.key(),
                by.lockout_ticks,
            );
        }
        ArenaEvent::Dispelled {
            actor,
            target,
            spell,
            aura_caster,
            aura,
        } => {
            let _ = write!(
                json,
                r#","actor":{actor},"target":{target},"spell":"{}","stripped":"{}","auraCaster":{aura_caster}"#,
                spell.key(),
                aura.key(),
            );
        }
        ArenaEvent::Displaced {
            actor,
            target,
            spell,
            kind,
            ..
        } => {
            let _ = write!(
                json,
                r#","actor":{actor},"target":{target},"spell":"{}","move":"{}""#,
                spell.key(),
                displacement_key(kind),
            );
        }
        ArenaEvent::DisplacementResisted {
            actor,
            target,
            spell,
            reason,
        } => {
            let _ = write!(
                json,
                r#","actor":{actor},"target":{target},"spell":"{}","reason":"{}""#,
                spell.key(),
                resisted_key(reason),
            );
        }
        ArenaEvent::Summoned {
            actor, unit, spell, ..
        } => {
            let _ = write!(
                json,
                r#","actor":{actor},"target":{unit},"spell":"{}""#,
                spell.key()
            );
        }
        ArenaEvent::Transferred {
            actor,
            from,
            to,
            amount,
            kind,
            link,
        } => {
            let _ = write!(
                json,
                r#","actor":{actor},"from":{from},"to":{to},"amount":{amount},"transfer":"{}","spell":"#,
                transfer_key(kind),
            );
            spell_json(json, link);
        }
        ArenaEvent::Spread {
            actor,
            from,
            to,
            spell,
        } => {
            let _ = write!(
                json,
                r#","actor":{actor},"from":{from},"to":{to},"spell":"{}""#,
                spell.key()
            );
        }
        ArenaEvent::Died {
            actor,
            killer,
            source,
        } => {
            let _ = write!(json, r#","actor":{actor}"#);
            actor_json(json, "killer", killer);
            match source {
                Some(source) => source_json(json, source),
                None => json.push_str(r#","source":null,"spell":null"#),
            }
            match entry.logged.health {
                Some(health) => {
                    let _ = write!(json, r#","health":{health}"#);
                }
                None => json.push_str(r#","health":null"#),
            }
        }
        _ => {}
    }
    json.push('}');
}

/// The published entries, oldest first: `[{...},...]` without brackets.
pub(crate) fn write_json(json: &mut String, log: &CombatLog) {
    let mut first = true;
    for entry in &log.entries {
        if !shows(&entry.logged.event) {
            continue;
        }
        if !first {
            json.push(',');
        }
        first = false;
        write_entry(json, entry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::arena::Interrupter;

    fn json_of(event: ArenaEvent, dr_step: u8) -> String {
        let mut log = CombatLog::default();
        log.record(
            7,
            Logged {
                event,
                dr_step,
                health: None,
            },
        );
        let mut json = String::new();
        write_json(&mut json, &log);
        json
    }

    #[test]
    fn hits_name_their_spell_and_source() {
        let json = json_of(
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                damage: 2400,
                source: Source::Periodic(SpellId::named("blight")),
                critical: false,
            },
            0,
        );
        assert_eq!(
            json,
            r#"{"id":1,"tick":7,"kind":"hit","actor":0,"target":1,"amount":2400,"source":"periodic","spell":"blight"}"#
        );
        let json = json_of(
            ArenaEvent::Died {
                actor: 1,
                killer: None,
                source: None,
            },
            0,
        );
        assert!(
            json.ends_with(r#""actor":1,"killer":null,"source":null,"spell":null,"health":null}"#)
        );
    }

    #[test]
    fn controls_carry_their_diminishing_step() {
        let json = json_of(
            ArenaEvent::ControlApplied {
                actor: 1,
                target: 0,
                spell: SpellId::named("clout"),
                control: Control::Stun,
                duration_ticks: 45,
            },
            2,
        );
        let of = dr_steps();
        assert!(of >= 1);
        assert!(
            json.ends_with(&format!(
                r#""control":"stun","ticks":45,"dr":{{"step":2,"of":{of}}}}}"#
            )),
            "{json}"
        );
    }

    #[test]
    fn auras_carry_their_kind_and_deaths_their_cleared_auras() {
        let json = json_of(
            ArenaEvent::AuraCleared {
                actor: 0,
                target: 1,
                spell: SpellId::named("blight"),
                effect: 0,
                remaining_ticks: 90,
                concealed_from: 0,
            },
            0,
        );
        assert!(
            json.contains(
                r#""kind":"auraCleared","actor":0,"target":1,"spell":"blight","aura":{"kind":"damageOverTime","control":null,"debuff":true},"ticks":90"#
            ),
            "{json}"
        );
    }

    #[test]
    fn interrupts_name_the_interrupter_and_only_interrupts_show() {
        let stopped = ArenaEvent::CastInterrupted {
            actor: 1,
            spell: SpellId::named("mend"),
            reason: arena_sim::arena::InterruptReason::Interrupted,
            by: Some(Interrupter {
                actor: 0,
                spell: SpellId::named("quell"),
                lockout_ticks: 60,
            }),
        };
        let json = json_of(stopped, 0);
        assert!(json.contains(
            r#""kind":"interrupt","actor":0,"target":1,"spell":"quell","stopped":"mend","ticks":60"#
        ));
        assert!(!shows(&ArenaEvent::CastInterrupted {
            actor: 1,
            spell: SpellId::named("mend"),
            reason: arena_sim::arena::InterruptReason::Moved,
            by: None,
        }));
        assert!(!shows(&ArenaEvent::Jumped { actor: 0 }));
    }

    #[test]
    fn entries_expire_and_bursts_are_capped() {
        let mut log = CombatLog::default();
        for _ in 0..CAPACITY + 10 {
            log.record(
                1,
                Logged {
                    event: ArenaEvent::Healed {
                        actor: 0,
                        target: 0,
                        amount: 5,
                        source: Source::Spell(SpellId::named("mend")),
                        critical: false,
                    },
                    dr_step: 0,
                    health: None,
                },
            );
        }
        assert_eq!(log.entries.len(), CAPACITY);
        assert_eq!(log.entries[0].id, 11);
        log.record(
            1,
            Logged {
                event: ArenaEvent::Jumped { actor: 0 },
                dr_step: 0,
                health: None,
            },
        );
        assert_eq!(log.entries.len(), CAPACITY, "jumps are not logged");
        log.advance(0.6);
        assert_eq!(log.entries.len(), CAPACITY);
        log.advance(0.6);
        assert!(log.entries.is_empty());
    }

    #[test]
    fn critical_strikes_reach_the_page_from_the_wire() {
        // Marked on the wire, kept through it, and named only when true.
        for critical in [true, false] {
            let events = [
                ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage: 3600,
                    source: Source::AutoAttack,
                    critical,
                },
                ArenaEvent::Healed {
                    actor: 0,
                    target: 1,
                    amount: 1500,
                    source: Source::Spell(SpellId::named("mend")),
                    critical,
                },
            ];
            for event in events {
                let wire = WireEvent::for_recipient(&event, 0).expect("sent");
                let logged = from_wire(wire, |actor| Some(usize::from(actor)), &[], &[]);
                assert_eq!(logged.map(|logged| logged.event), Some(event));
                assert_eq!(json_of(event, 0).contains(r#","critical":true"#), critical);
            }
        }
    }

    #[test]
    fn wire_events_take_local_actors_and_unknown_actors_drop() {
        let local = |actor: u8| (actor < 2).then(|| 1 - usize::from(actor));
        let logged = from_wire(
            WireEvent::Spread {
                actor: 0,
                from: 0,
                to: 1,
                spell: arena_protocol::WireSpell::named("blight"),
            },
            local,
            &[],
            &[],
        )
        .unwrap();
        assert_eq!(
            logged.event,
            ArenaEvent::Spread {
                actor: 1,
                from: 1,
                to: 0,
                spell: SpellId::named("blight"),
            }
        );
        assert!(
            from_wire(
                WireEvent::Spread {
                    actor: 5,
                    from: 0,
                    to: 1,
                    spell: arena_protocol::WireSpell::named("blight"),
                },
                local,
                &[],
                &[],
            )
            .is_none()
        );
        assert!(from_wire(WireEvent::Jumped { actor: 0 }, local, &[], &[]).is_none());
        // A death carries the fallen's health as its tick began.
        let died = WireEvent::Died {
            actor: 0,
            killer: Some(1),
            source: Some(WireSource::AutoAttack),
        };
        assert_eq!(
            from_wire(died, local, &[], &[300, 900]).unwrap().health,
            Some(900)
        );
        assert_eq!(from_wire(died, local, &[], &[]).unwrap().health, None);
    }

    #[test]
    fn a_local_death_carries_the_health_it_began_its_tick_with() {
        let arena = arena_sim::arena::Arena::practice(arena_map::colosseum().layout, 1).unwrap();
        let mut fighters = arena.fighters().to_vec();
        let died = ArenaEvent::Died {
            actor: 1,
            killer: Some(0),
            source: Some(Source::AutoAttack),
        };
        let mut log = CombatLog::default();
        // Unknown before any tick is noted, or after a gap.
        log.record_event(5, died, &fighters);
        fighters[1].health = 1_200;
        log.end_tick(5, &fighters);
        log.record_event(7, died, &fighters);
        log.record_event(6, died, &fighters);
        let health: Vec<Option<u32>> = log.entries.iter().map(|e| e.logged.health).collect();
        assert_eq!(health, [None, None, Some(1_200)]);
        let mut json = String::new();
        write_json(&mut json, &log);
        assert!(json.ends_with(r#""health":1200}"#), "{json}");
        // Whoever hid from the local player keeps its cleared auras hidden.
        log.record_event(
            6,
            ArenaEvent::AuraCleared {
                actor: 0,
                target: 1,
                spell: SpellId::named("blight"),
                effect: 0,
                remaining_ticks: 9,
                concealed_from: 1,
            },
            &fighters,
        );
        assert_eq!(log.entries.len(), 3);
    }
}
