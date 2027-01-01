//! The round on screen ([`Practice`]): its state, how one starts, and the
//! fixed tick that plays it or sends the player's intent to a server.
pub(crate) mod catch_up;
pub(crate) mod events;
pub(crate) mod feedback;
#[cfg(test)]
mod tests;

use arena_map::MapFile;
use arena_sim::arena::{ActorInput, Arena, Axes, CastAction, Combatant, Position};
use arena_sim::classes::Class;
use arena_sim::spells::SpellId;
use arena_sim::stats::StatPoints;
use bevy::prelude::*;

use crate::fighters::{binary_angle, fighter_world, world};
use crate::network::receive::Net;
use crate::orbit::Orbit;
use crate::practice::catch_up::CatchUp;
use crate::practice::events::apply_practice_events;
use crate::targeting::{actor_present, actor_selectable, cast_press_target};
use crate::{
    aiming, cast_ends, combat_log, combat_text, lightning, network, platform, proving, spell_vfx,
};

#[derive(Resource)]
pub(crate) struct Practice {
    pub(crate) arena: Arena,
    /// The class the player plays in a practice round (ADR 0128): the
    /// class they chose when it is one practice offers, else the player
    /// default (slice 4.1); their teammates and opponents play the player
    /// default too, never the test class.
    pub(crate) player_class: Class,
    /// The player's stat points in practice (ADR 0168), kept across
    /// restarts; the arena's fighter plays them.
    pub(crate) player_stats: StatPoints,
    pub(crate) previous: Vec<Vec3>,
    pub(crate) movement: Vec2,
    pub(crate) facing: f32,
    /// Spawn headings: each unit starts facing the opposing team's spawns.
    pub(crate) facings: Vec<f32>,
    pub(crate) selected: Option<usize>,
    /// The target last frame and whether it stood: its death drops it,
    /// once (see [`Practice::drop_fallen_target`]).
    pub(crate) target_seen: Option<(usize, bool)>,
    pub(crate) cast: Option<SpellId>,
    /// The unit `cast` goes at instead of the selection (input field 26,
    /// rites): a rite names it, and the selection stays as it is.
    pub(crate) cast_target: Option<usize>,
    /// The attack input of a class with a weapon (ADR 0125): engage the
    /// selected enemy on the next tick (a caster's attack input is a
    /// `cast` of its basic spell).
    pub(crate) attack: bool,
    /// A ground spell to cast at a point on the next tick (ADR 0101), and
    /// how far its wall is turned (ADR 0232).
    pub(crate) cast_at: Option<(SpellId, Position, u16)>,
    /// The ground spell being aimed (ADR 0101).
    pub(crate) aim: aiming::Aim,
    /// Where the cursor meets the floor while aiming, and whether the aimed
    /// spell may be placed there (in range, open floor, in sight).
    pub(crate) aim_point: Option<(Position, bool)>,
    /// Aiming ended in a cast on the last frame: an Escape the page sent
    /// while its state still said "aiming" is not meant for that cast.
    pub(crate) aim_confirmed: bool,
    /// "Stop casting" was pressed: cancel the active cast on the next tick.
    pub(crate) stop_cast: bool,
    /// A buff the player cancels on the next tick (ADR 0146).
    pub(crate) cancel_aura: Option<SpellId>,
    /// The player's cast buffer in ticks (ADR 0058), from the settings.
    pub(crate) cast_buffer_ticks: u8,
    pub(crate) jump: bool,
    pub(crate) feedback: &'static str,
    /// Active spell lightning bolts currently on screen.
    pub(crate) zaps: Vec<lightning::Zap>,
    /// The spell visuals events started (ADR 0122).
    pub(crate) vfx: spell_vfx::Effects,
    pub(crate) frames: u32,
    pub(crate) combat_text: combat_text::CombatText,
    /// How each unit's timed cast just ended, for the frames' cast bars.
    pub(crate) cast_ends: cast_ends::CastEnds,
    /// The combat log's feed (ADR 0123).
    pub(crate) combat_log: combat_log::CombatLog,
    /// In a network match: interpolated authoritative positions to draw,
    /// replacing the local fixed-step interpolation.
    pub(crate) remote: Option<Vec<Vec3>>,
    /// In a network match: whether each local actor's player is attached.
    pub(crate) connected: Option<Vec<bool>>,
    /// In a network match: the stealthed enemies the server hides from this
    /// player (ADR 0112), in local actor order. Never drawn, picked or
    /// plated.
    pub(crate) hidden: Vec<bool>,
    /// In a network match: authoritative per-seat end-of-match totals in local actor order.
    pub(crate) scoreboard: Option<Vec<arena_protocol::FighterScore>>,
    /// Practice time the fixed-step loop lost while the tab was hidden.
    pub(crate) catch_up: CatchUp,
    /// A heading (radians) the rules turned the player to (a teleport
    /// behind its target faces it, ADR 0106), for the camera to follow
    /// on the next frame: steering would otherwise turn the player back.
    pub(crate) turned: Option<f32>,
    /// The Proving Ground's units, while it is open (ADR 0194).
    pub(crate) zone: Option<proving::Zone>,
    /// The player's last cast to go off in practice and how many have, for
    /// the panel's overlays.
    pub(crate) landed: Option<(SpellId, u32)>,
}
impl Default for Practice {
    /// The first practice round: everyone the player default class (slice
    /// 4.1) until the page names the chosen class.
    fn default() -> Self {
        Self::playing(
            &arena_map::colosseum(),
            1,
            Class::PLAYER_DEFAULT,
            StatPoints::default_build(),
        )
    }
}
impl Practice {
    /// A fresh round on `map`, which must already be valid, everyone
    /// playing the rules' default class (the test kit): tests play its
    /// spells. Players never get it ([`Self::playing`]).
    #[cfg(test)]
    pub(crate) fn new(map: &MapFile, size: usize) -> Self {
        Self::seated(map, vec![Class::DEFAULT; size * 2])
    }

    /// A fresh round on `map` in which the player (actor 0) plays
    /// `class` (ADR 0128) and everyone else the player default class. A
    /// class practice does not offer (in development, a test fixture, or
    /// kept for custom matches like the test class; slice 4.1) plays the
    /// player default instead. The player has the build `stats` (ADR 0168);
    /// everyone else has no points.
    pub(crate) fn playing(map: &MapFile, size: usize, class: Class, stats: StatPoints) -> Self {
        let mut classes = vec![Class::PLAYER_DEFAULT; size * 2];
        if let Some(player) = classes.first_mut() {
            *player = practice_class(class);
        }
        let mut practice = Self::seated(map, classes);
        practice.set_player_stats(stats);
        practice
    }

    /// Gives the player the build `stats` at once, this round and after a
    /// restart (ADR 0168); a build over the budget changes nothing.
    pub(crate) fn set_player_stats(&mut self, stats: StatPoints) {
        if self.arena.set_practice_stats(0, stats) {
            self.player_stats = stats;
        }
    }

    /// A fresh round on `map` seating `classes` (the player first).
    pub(crate) fn seated(map: &MapFile, classes: Vec<Class>) -> Self {
        let mut arena = Arena::seated(map.layout.clone(), &classes)
            .expect("validated map, practice size and offered class");
        arena.set_practice(true);
        let facings = spawn_facings(arena.fighters());
        Self {
            facing: facings[0],
            facings,
            ..Self::of(arena)
        }
    }

    /// Local play of `arena`, everyone facing as the rules have them.
    pub(crate) fn of(arena: Arena) -> Self {
        let player = &arena.fighters()[0];
        Self {
            player_class: player.class,
            facing: network::yaw(player.facing),
            facings: Vec::new(),
            previous: fighter_positions(&arena),
            arena,
            player_stats: StatPoints::NONE,
            movement: Vec2::ZERO,
            selected: None,
            target_seen: None,
            cast: None,
            cast_target: None,
            attack: false,
            cast_at: None,
            aim: aiming::Aim::default(),
            aim_point: None,
            aim_confirmed: false,
            stop_cast: false,
            cancel_aura: None,
            cast_buffer_ticks: 0,
            jump: false,
            feedback: "Select the opponent to begin",
            zaps: Vec::new(),
            vfx: spell_vfx::Effects::default(),
            frames: 0,
            combat_text: default(),
            cast_ends: default(),
            combat_log: default(),
            remote: None,
            connected: None,
            hidden: Vec::new(),
            scoreboard: None,
            catch_up: CatchUp::default(),
            turned: None,
            zone: None,
            landed: None,
        }
    }

    /// Drops the target the moment it dies (its health reaching 0), once:
    /// a fallen unit picked afterwards (to look at it) stays picked.
    pub(crate) fn drop_fallen_target(&mut self) {
        let standing = |actor: usize| {
            self.arena
                .fighters()
                .get(actor)
                .is_some_and(|fighter| fighter.health > 0)
        };
        let now = self.selected.map(|actor| (actor, standing(actor)));
        if let (Some((actor, false)), Some((seen, true))) = (now, self.target_seen)
            && actor == seen
        {
            self.selected = None;
            self.target_seen = None;
        } else {
            self.target_seen = now;
        }
    }

    /// Whether `actor` is hidden from this player in stealth (ADR 0112).
    pub(crate) fn hidden(&self, actor: usize) -> bool {
        self.hidden.get(actor).copied().unwrap_or(false)
    }

    /// Whether `actor` is drawn and listed: present, and not hidden.
    pub(crate) fn shows(&self, actor: usize) -> bool {
        actor_present(&self.arena, actor) && !self.hidden(actor)
    }

    /// Whether `actor` may be picked: selectable, and not hidden.
    pub(crate) fn can_pick(&self, actor: usize) -> bool {
        actor_selectable(&self.arena, actor) && !self.hidden(actor)
    }

    pub(crate) fn push_zap(&mut self, zap: lightning::Zap) {
        spell_vfx::push_zap(&mut self.zaps, zap);
    }

    /// Drops the bolts on screen whose caster or target slipped into
    /// hiding from this player (ADR 0112).
    pub(crate) fn drop_hidden_zaps(&mut self) {
        let mut zaps = std::mem::take(&mut self.zaps);
        zaps.retain(|zap| self.shows(zap.actor) && self.shows(zap.target));
        self.zaps = zaps;
    }
}
/// Every unit starts facing the centre of the opposing team. Models look down
/// their local −Z, so a heading `f` faces `(−sin f, −cos f)` in plan.
pub(crate) fn spawn_facings(fighters: &[Combatant]) -> Vec<f32> {
    (0..fighters.len())
        .map(|actor| {
            let opponents: Vec<Vec3> = fighters
                .iter()
                .enumerate()
                .filter(|(other, _)| other % 2 != actor % 2)
                .map(|(_, fighter)| world(fighter.position))
                .collect();
            let centre = opponents.iter().sum::<Vec3>() / opponents.len().max(1) as f32;
            let toward = centre - world(fighters[actor].position);
            (-toward.x).atan2(-toward.z)
        })
        .collect()
}
/// The class a practice round gives the player for the chosen `class`:
/// that class when practice offers it, else the player default (ADR 0128,
/// slice 4.1): never a fixture or the test class, kept for custom matches.
pub(crate) fn practice_class(class: Class) -> Class {
    if arena_sim::data::CombatData::embedded().is_offered(class) {
        class
    } else {
        Class::PLAYER_DEFAULT
    }
}

/// Starts a fresh round on `map`, keeping the player's class and stat
/// points, with the camera behind the player's spawn heading.
pub(crate) fn restart(practice: &mut Practice, orbit: &mut Orbit, map: &MapFile, size: usize) {
    let (class, stats) = (practice.player_class, practice.player_stats);
    *practice = Practice::playing(map, size, class, stats);
    *orbit = Orbit {
        yaw: practice.facing,
        ..default()
    };
}

pub(crate) fn simulate(mut practice: ResMut<Practice>, mut net: ResMut<Net>) {
    let now = net.now;
    if let Some(session) = net.session.as_mut() {
        // Only intent leaves the client; the server's snapshots come back
        // through `network_receive`.
        let jump = std::mem::take(&mut practice.jump);
        let mut action = take_stop_cast(&mut practice);
        if let Some(attack) = take_attack(&mut practice) {
            action = Some(attack);
        }
        let named = practice.cast_target.take();
        if let Some(spell) = std::mem::take(&mut practice.cast) {
            if let Some(target) = cast_press_target(&practice, spell, named) {
                action = Some(CastAction::Cast {
                    spell,
                    target: Some(target),
                });
            } else {
                practice.feedback = "Select a target";
            }
        }
        if let Some((spell, point, turn)) = practice.cast_at.take() {
            action = Some(CastAction::CastAt { spell, point, turn });
        }
        let movement = [
            (practice.movement.x * 1000.0) as i16,
            (practice.movement.y * 1000.0) as i16,
        ];
        session.set_cast_buffer(practice.cast_buffer_ticks);
        // Nothing is predicted: the server's snapshot drops the buff.
        if let Some(spell) = practice.cancel_aura.take() {
            session.cancel_aura(spell);
        }
        if let Some(frame) = session.input_action(
            movement,
            binary_angle(practice.facing),
            jump,
            action,
            practice.selected,
            now,
        ) {
            platform::send_network(&frame);
        }
        return;
    }
    practice.previous = fighter_positions(&practice.arena);
    // Slot 0 is the local player's whole intent for this tick; the other
    // practice actors stay idle.
    let mut input = ActorInput {
        movement: Some(Axes {
            x: (practice.movement.x * 1000.0) as i16,
            z: (practice.movement.y * 1000.0) as i16,
        }),
        facing: Some(binary_angle(practice.facing)),
        jump: std::mem::take(&mut practice.jump),
        action: take_stop_cast(&mut practice),
        rewind_ticks: 0,
        cast_buffer_ticks: practice.cast_buffer_ticks,
        selected: Some(practice.selected),
        cancel_aura: practice.cancel_aura.take(),
    };
    if let Some(attack) = take_attack(&mut practice) {
        input.action = Some(attack);
    }
    let named = practice.cast_target.take();
    if let Some(spell) = std::mem::take(&mut practice.cast) {
        if let Some(target) = cast_press_target(&practice, spell, named) {
            input.action = Some(CastAction::Cast {
                spell,
                target: Some(target),
            });
        } else {
            practice.feedback = "Select a target";
        }
    }
    if let Some((spell, point, turn)) = practice.cast_at.take() {
        input.action = Some(CastAction::CastAt { spell, point, turn });
    }
    let mut inputs = vec![input];
    let Practice { arena, zone, .. } = &mut *practice;
    if let Some(zone) = zone {
        zone.steer(arena, &mut inputs);
    }
    let events = arena.advance(&inputs);
    if let Some(zone) = zone {
        zone.settle(arena);
    }
    apply_practice_events(&mut practice, events);
}

/// A pending weapon attack press (ADR 0125) as this tick's intent at the
/// selected enemy; with none selected the player is told. A spell pressed
/// on the same tick replaces it (one combat action per tick).
fn take_attack(practice: &mut Practice) -> Option<CastAction> {
    if !std::mem::take(&mut practice.attack) {
        return None;
    }
    // The rules judge the side; the player is never its own target.
    let target = practice.selected.filter(|&target| target != 0);
    if target.is_none() {
        practice.feedback = "Select an enemy first";
    }
    target.map(|target| CastAction::Attack { target })
}

/// A pending "Stop casting" press as this tick's cancel intent. A spell
/// pressed on the same tick replaces it (one combat action per tick).
fn take_stop_cast(practice: &mut Practice) -> Option<CastAction> {
    std::mem::take(&mut practice.stop_cast).then_some(CastAction::Cancel)
}

/// Every fighter's world position, for fixed-step interpolation.
pub(crate) fn fighter_positions(arena: &Arena) -> Vec<Vec3> {
    arena.fighters().iter().map(fighter_world).collect()
}
