//! The VFX lab (ADR 0130): loops one spell look, or every look of a
//! class, on a caster and its target in a practice round, so a look can be
//! judged and tuned in the real client. Open it with `?vfxlab=<class or
//! look id>` on the web build, or natively with `cargo run -p
//! arena-proclab -- --vfx-lab <id> --window` (which also reloads
//! assets/data/visuals/ and the effect textures when they change on
//! disk, or the file `ARENA_VISUALS` names). `--out sheet.png` takes frames
//! of every look offscreen into a contact sheet instead, and `--film DIR` draws one whole loop of a look
//! frame by frame, with a strip of its moments ([`film`]). The native lab's
//! fighters wear the real character kits ([`kits`]) and its camera is the
//! game's own by default.
//!
//! Every loop seats a fresh round: the caster (actor 0) of the look's
//! class 9 m (or [`Staging::apart_mm`]) from an enemy, nearer for a spell
//! that reaches less far. The enemy is at 15% of its health (so an
//! execute lands; an interrupt finds it casting), an ally is beside the
//! caster for spells on a friend, resources are full, and a class that
//! opens anchors has one of its own beside the enemy (a Riftcaller's Tear).
//! The cast goes through the practice round's own inputs, so the look plays
//! from the real events. After a mirror rose (Umbral Double, ADR 0111) its
//! owner strikes once more, so the shade is seen to repeat it ([`mirrored`]).
//! `]` and `[` step through the looks, Space holds the current one.
use arena_sim::classes::Class;
use arena_sim::data::CombatData;
use arena_sim::spells::{SpellId, SpellTarget};
use bevy::prelude::*;

use crate::spell_vfx::{fx_data, registry::Registry};
use crate::{ActiveMap, Orbit, Practice};

#[cfg(not(target_arch = "wasm32"))]
mod bench;
mod fight;
#[cfg(not(target_arch = "wasm32"))]
mod film;
mod framing;
mod horde;
mod infusions;
#[cfg(not(target_arch = "wasm32"))]
mod kits;
/// The lab run natively: in a window, or offscreen into a contact sheet or
/// a film.
#[cfg(not(target_arch = "wasm32"))]
pub mod native;
/// Hot reload of the looks and the effect textures (native only).
#[cfg(not(target_arch = "wasm32"))]
mod reload;
mod seat;
mod stances;
#[cfg(test)]
mod tests;
mod walls;

pub use framing::View;
use framing::{frame_view, run};
pub use infusions::Ground;
pub(crate) use seat::seat;
use seat::{FOLLOW_AT, cast, charges, mirrored, strikes};

/// What the lab was asked to show: a class id or a look id.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct LabRequest(pub String);

/// One look the lab loops: the spell it plays on and that spell's class.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub look: String,
    pub spell: SpellId,
    pub class: Class,
    /// Seconds a loop lasts: the cast and what follows it.
    pub period: f32,
    /// Of those, the seconds after the cast is released ([`after`]).
    pub after: f32,
}

/// The lab's state while it runs.
#[derive(Resource, Clone, Debug)]
pub(crate) struct Lab {
    pub entries: Vec<Entry>,
    pub index: usize,
    /// Seconds into the current loop; below 0 before the first.
    pub clock: f32,
    pub cast_sent: bool,
    pub hold: bool,
    /// Loops completed, over every look.
    pub loops: u32,
}

/// Seconds after a loop's seating that its cast is sent.
pub(crate) const CAST_AT: f32 = 0.5;
/// Seconds into a stance's loop that it is cast again: its cooldown is over.
const SWAP_AT: f32 = 3.7;
/// Seconds each loop runs after the cast is released: at least three after
/// the slowest projectile lands, for a long aftermath.
const AFTER: f32 = 4.0;
/// Seconds a loop runs on once a look with an ending has ended.
const AFTER_END: f32 = 1.5;

/// How the lab stages a raised wall ([`Staging::wall`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WallStaging {
    /// Degrees it is turned from square to its caster's aim.
    pub turn: f32,
    /// Its length, as if trimmed to it.
    pub length_mm: Option<u32>,
    /// The enemy has one as well, 4 m behind.
    pub two: bool,
}

/// Seconds `spell`'s loop runs after its release: [`AFTER`], or for a look
/// with an ending (ADR 0132) long enough to see it.
fn after(spell: SpellId) -> f32 {
    if crate::spell_vfx::swaps(spell) {
        return SWAP_AT + AFTER_END;
    }
    if let Some(rule) = arena_sim::walls::rule_of(spell) {
        let ticks = rule.rise_ticks + rule.stand_ticks;
        return ticks as f32 / arena_sim::TICKS_PER_SECOND as f32 + AFTER_END;
    }
    let look = Registry::embedded().look(spell);
    let ends = |burst: &fx_data::Burst| !burst.emit.is_empty();
    if !look
        .fx
        .as_ref()
        .is_some_and(|fx| ends(&fx.aura_end) || ends(&fx.ground_end))
    {
        return AFTER;
    }
    let rules = spell.spell();
    // As long as it can last: a stun may lengthen with what it spends.
    let auras = (0..=u8::MAX)
        .take(rules.leaves().len())
        .filter_map(|effect| arena_sim::auras::aura_spec(spell, effect))
        .map(|spec| spec.longest_ticks);
    let zone = rules
        .area
        .as_ref()
        .and_then(|area| area.zone.as_ref())
        .map(|zone| zone.duration_ticks);
    // A stance lasts until it is swapped: seen for a while, not to its end.
    let stance = 4 * arena_sim::TICKS_PER_SECOND;
    let longest = 120 * arena_sim::TICKS_PER_SECOND;
    let lasts = auras.chain(zone).max().unwrap_or(0);
    let lasts = if u64::from(lasts) > longest {
        stance as u32
    } else {
        lasts
    };
    AFTER.max(lasts as f32 / arena_sim::TICKS_PER_SECOND as f32 + AFTER_END)
}

/// Where the lab stands its fighters and its camera.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Staging {
    /// Millimetres between the caster and its target.
    pub apart_mm: i32,
    pub view: View,
    /// An enemy casts it instead of the player: that caster stands where
    /// the ally otherwise does, and the ally takes the blow where the enemy
    /// otherwise stands, so the picture differs only in whose spell it is
    /// (a hostile area's ring). Spells on a friend land out of view.
    pub foe: bool,
    /// Millimetres everyone stands further back, toward the player's gate:
    /// about 12 m puts the target on the sunlit floor, not in shade.
    pub back_mm: i32,
    /// The player runs in a ring the whole loop, as a look that trails a
    /// runner needs (Frictionless).
    pub run: bool,
    /// The player goes this way from just before the cast till well after it
    /// (metres to its right and behind it), facing its enemy: to judge a cast
    /// or strike over a gait (ADR 0163).
    pub go: Option<Vec2>,
    /// With `go`, or standing: it jumps just before the cast.
    pub jump: bool,
    /// No spell: the class's stances and gaits with its weapons, on the
    /// timetable of [`stances`].
    pub stances: bool,
    /// No spell: the class's weapon swings at an enemy in reach
    /// ([`fight`]).
    pub fight: bool,
    /// No spell: this many of the class's summoned units ([`horde`]).
    pub horde: usize,
    /// No spell: every infusion in turn on the class's weapons, held and
    /// then swung ([`infusions`]).
    pub infusions: bool,
    /// Pale or dark ground laid under the player.
    pub ground: Option<Ground>,
    /// The caster wears the female kit, not the male.
    pub female: bool,
    /// The caster wears the undead kit, not the human.
    pub undead: bool,
    /// The caster wears this one of its kit's hair styles, from 0 (none).
    pub hair: Option<usize>,
    /// The one struck wears the female kit, not the male: to see an effect
    /// on her body (a stun's stars round her head).
    pub female_struck: bool,
    /// A spell that may land on a friend or its caster (Red Wellspring)
    /// lands on the ally beside the caster instead of the caster itself.
    pub ally: bool,
    /// The one struck and the caster are as in any fight, so a blow that does
    /// more at the right moment does not: nobody stunned for Crowd-Pleaser,
    /// no shield for Guardbreaker, no cast for Pommel Crack, no Roar of the
    /// Stands for Vaulting Strike.
    pub plain: bool,
    /// For a spell that raises a wall: how it is turned, how long it is and
    /// whether a second one stands behind it ([`walls`]). With `plain` it
    /// stands unhurt until its time is over, else it is broken down.
    pub wall: WallStaging,
    /// The enemy strikes the player a few times after the cast ([`strikes`]):
    /// what a defence shows as it is hit (Slagskin).
    pub hits: bool,
}

impl Staging {
    /// Whether the lab shows something other than a spell being cast.
    const fn silent(self) -> bool {
        self.stances || self.fight || self.infusions || self.horde > 0
    }

    /// The actor that casts and the one struck. The player, actor 0, is the
    /// viewer either way, and an actor's team is its number's parity.
    const fn cast_by(self) -> (usize, usize) {
        if self.foe { (1, 2) } else { (0, 1) }
    }

    /// Millimetres between the two for `spell`: a blow at an enemy that
    /// reaches less far than [`Self::apart_mm`] is struck from well inside
    /// its reach, or the rules would refuse it and the loop show nothing.
    fn apart_for(self, spell: SpellId) -> i32 {
        let def = spell.definition();
        if def.target == SpellTarget::Enemy && def.range > 0 {
            self.apart_mm.min(i32::from(def.range) * 3 / 5)
        } else {
            self.apart_mm
        }
    }
}

impl Default for Staging {
    fn default() -> Self {
        Self {
            apart_mm: 9_000,
            view: View::Game,
            foe: false,
            back_mm: 0,
            run: false,
            go: None,
            jump: false,
            stances: false,
            fight: false,
            horde: 0,
            infusions: false,
            ground: None,
            female: false,
            undead: false,
            hair: None,
            female_struck: false,
            ally: false,
            plain: false,
            hits: false,
            wall: WallStaging::default(),
        }
    }
}

impl Lab {
    /// The looks `what` names: every look of class `what` (its abilities',
    /// passives that name one included), or the spells drawn in look
    /// `what`. `None` when it names neither.
    pub(crate) fn resolve(what: &str) -> Option<Self> {
        let data = CombatData::embedded();
        let mut entries = Vec::new();
        for class in data.classes() {
            let Some(kind) = Class::from_id(&class.id) else {
                continue;
            };
            let whole = class.id == what;
            for ability in &class.abilities {
                let Some(look) = ability.vfx_id.as_deref() else {
                    continue;
                };
                if !(whole || look == what) {
                    continue;
                }
                let Some(spell) = SpellId::from_key(&ability.id) else {
                    continue;
                };
                if entries.iter().any(|e: &Entry| e.look == look) {
                    continue;
                }
                entries.push(Entry {
                    look: look.to_owned(),
                    spell,
                    class: kind,
                    period: CAST_AT + ability.cast_time_ms as f32 / 1000.0 + after(spell),
                    after: after(spell),
                });
            }
            if !entries.is_empty() && whole {
                break;
            }
        }
        (!entries.is_empty()).then_some(Self {
            entries,
            index: 0,
            clock: -1.0,
            cast_sent: false,
            hold: false,
            loops: 0,
        })
    }

    pub(crate) fn current(&self) -> &Entry {
        &self.entries[self.index]
    }

    /// Moves `by` looks on (wrapping) and starts its loop.
    pub(crate) fn step(&mut self, by: isize) {
        let len = self.entries.len() as isize;
        self.index = (self.index as isize + by).rem_euclid(len) as usize;
        self.clock = -1.0;
    }
}

/// Runs the lab in the client it is added to.
pub struct LabPlugin;

impl Plugin for LabPlugin {
    fn build(&self, app: &mut App) {
        let Some(request) = app.world().get_resource::<LabRequest>().cloned() else {
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        reload::begin();
        let Some(mut lab) = Lab::resolve(&request.0) else {
            error!("the VFX lab knows no class or look `{}`", request.0);
            return;
        };
        let staging = app.world().get_resource::<Staging>();
        if staging.is_some_and(|staging| staging.stances) {
            stances::only(&mut lab);
        } else if staging.is_some_and(|staging| staging.fight) {
            fight::only(&mut lab);
        } else if staging.is_some_and(|staging| staging.horde > 0) {
            horde::only(&mut lab);
        } else if staging.is_some_and(|staging| staging.infusions) {
            infusions::only(&mut lab);
        }
        info!(
            "VFX lab: {} looks ({})",
            lab.entries.len(),
            lab.entries
                .iter()
                .map(|e| e.look.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        crate::platform::lab_picker(
            &lab.entries
                .iter()
                .map(|e| e.look.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        );
        // The plain rules tick (a match would pace it to its server).
        app.insert_resource(lab)
            .init_resource::<Staging>()
            .insert_resource(Time::<Fixed>::from_seconds(
                1.0 / arena_sim::TICKS_PER_SECOND as f64,
            ))
            .add_systems(Startup, infusions::lay)
            .add_systems(Update, (keys, drive).chain())
            .add_systems(
                FixedPreUpdate,
                (
                    run,
                    stances::steer,
                    fight::steer,
                    infusions::steer,
                    horde::hurt,
                ),
            )
            .add_systems(
                Update,
                (stances::stage, infusions::stage)
                    .after(drive)
                    .after(crate::held_weapon::read)
                    .before(crate::character_animation::animate),
            )
            .add_systems(
                PostUpdate,
                frame_view.before(bevy::transform::TransformSystems::Propagate),
            );
        #[cfg(not(target_arch = "wasm32"))]
        app.add_systems(Update, reload::watch);
    }
}

/// The picker on the page chooses a look; `]` and `[` step through them,
/// Space holds the current one.
fn keys(keys: Option<Res<ButtonInput<KeyCode>>>, mut lab: ResMut<Lab>) {
    if let Some(index) = crate::platform::lab_pick()
        && index < lab.entries.len()
    {
        lab.index = index;
        lab.clock = -1.0;
    }
    let Some(keys) = keys else {
        return;
    };
    if keys.just_pressed(KeyCode::BracketRight) {
        lab.step(1);
    }
    if keys.just_pressed(KeyCode::BracketLeft) {
        lab.step(-1);
    }
    if keys.just_pressed(KeyCode::Space) {
        lab.hold = !lab.hold;
    }
}

/// Seats each loop and sends its cast.
#[allow(clippy::too_many_arguments)]
fn drive(
    mut lab: ResMut<Lab>,
    mut practice: ResMut<Practice>,
    mut orbit: ResMut<Orbit>,
    map: Res<ActiveMap>,
    staging: Res<Staging>,
    startup: Res<crate::startup::State>,
    time: Res<Time>,
    mut windows: Query<&mut Window>,
) {
    if startup.watching() {
        return;
    }
    if lab.clock < 0.0 || lab.clock >= lab.current().period {
        if lab.clock >= 0.0 {
            lab.loops += 1;
            if !lab.hold {
                lab.step(1);
            }
        }
        let entry = lab.current().clone();
        seat(&mut practice, &mut orbit, &map.0, &entry, *staging);
        crate::platform::lab_show(lab.index);
        for mut window in &mut windows {
            let title = format!(
                "VFX lab: {} ({} of {}){}",
                entry.look,
                lab.index + 1,
                lab.entries.len(),
                if lab.hold { ", held" } else { "" }
            );
            if window.title != title {
                window.title = title;
            }
        }
        lab.clock = 0.0;
        lab.cast_sent = false;
        return;
    }
    let before = lab.clock;
    lab.clock += time.delta_secs();
    if before < FOLLOW_AT
        && lab.clock >= FOLLOW_AT
        && let Some(blow) = mirrored(&practice, lab.current())
    {
        practice.selected = Some(staging.cast_by().1);
        practice.cast = Some(blow);
    }
    walls::stage(
        &mut practice,
        lab.current().spell,
        *staging,
        (before, lab.clock),
    );
    if staging.hits {
        strikes(&mut practice, (before, lab.clock));
    }
    if lab.cast_sent
        && !staging.plain
        && let Some(blow) = charges(lab.current().spell, (before, lab.clock))
    {
        let entry = Entry {
            spell: blow,
            ..lab.current().clone()
        };
        cast(&mut practice, &entry, *staging);
    }
    if !lab.cast_sent && lab.clock >= CAST_AT && !staging.silent() {
        lab.cast_sent = true;
        let entry = lab.current().clone();
        cast(&mut practice, &entry, *staging);
    }
    // A stance is swapped back, to see the other one taken too.
    if before < SWAP_AT
        && lab.clock >= SWAP_AT
        && !staging.silent()
        && crate::spell_vfx::swaps(lab.current().spell)
    {
        let entry = lab.current().clone();
        cast(&mut practice, &entry, *staging);
    }
}
