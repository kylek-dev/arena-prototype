//! Client-side prediction of a player's own fighter (ADR 0044).
//!
//! The server applies one input per tick, in order, so a client can show its
//! own movement at once: it runs the shared rules on each input as it sends
//! it, and when a snapshot arrives it rebuilds from the server's state and
//! replays every input the server has not acknowledged yet. The server stays
//! the authority; the client only guesses its own fighter's next state.
//!
//! Attacks are never predicted (their outcome is the server's), and other
//! fighters are not predicted (bodies do not collide, so they cannot affect
//! this fighter's movement). A *correction* is any change to the predicted
//! state that reconciling causes: zero when the guess was right.

use std::collections::VecDeque;

use arena_sim::arena::{ActorInput, Arena, Combatant, MAX_ROUND_TICKS, RoundResult};
use arena_sim::map::Layout;

/// Unacknowledged inputs kept for replay (over 8 s at 30 Hz).
const MAX_PENDING: usize = 256;

/// Inputs a client aims to keep queued on the server at the *lowest* point
/// of the last second: one input of cushion left even just before a late
/// batch arrives.
pub const QUEUE_TARGET: u8 = 1;
/// Most a client stretches or shrinks its input interval to steer the queue.
pub const MAX_PACE: f64 = 0.04;
/// Snapshots the pacer looks back over: one second at 30 Hz.
pub const PACE_WINDOW: usize = 30;

/// Steers how fast a client sends inputs so the server always has one of
/// its inputs in hand. Real connections (and some local relays) deliver
/// inputs in clumps, so the queue swings; what matters is its lowest point.
/// If that reaches zero the server idles a tick waiting, so the client
/// sends a little faster and the queue grows until it covers the clumping;
/// if even the lowest point holds more than [`QUEUE_TARGET`], the extra is
/// only delay, so it sends a little slower. This makes the server's queue
/// an adaptive jitter buffer. The server folds inputs together only when
/// its queue stays long for a whole second, which a paced client avoids.
#[derive(Clone, Debug, Default)]
pub struct Pacer {
    recent: VecDeque<u8>,
    average: Option<f64>,
}
impl Pacer {
    /// Records the queue length a snapshot reported.
    pub fn observe(&mut self, queued: u8) {
        self.recent.push_back(queued);
        if self.recent.len() > PACE_WINDOW {
            self.recent.pop_front();
        }
        let sample = f64::from(queued);
        self.average = Some(
            self.average
                .map_or(sample, |avg| avg + (sample - avg) / PACE_WINDOW as f64),
        );
    }
    /// The average queue, for diagnostics.
    pub fn average(&self) -> Option<f64> {
        self.average
    }
    /// The lowest queue over the last second.
    pub fn minimum(&self) -> Option<u8> {
        self.recent.iter().copied().min()
    }
    /// Multiplier for the input interval: above 1 sends slower (a cushion
    /// to spare), below 1 faster (the queue ran dry).
    pub fn factor(&self) -> f64 {
        self.minimum().map_or(1.0, |min| {
            1.0 + MAX_PACE * (f64::from(min) - f64::from(QUEUE_TARGET)).clamp(-1.0, 1.0)
        })
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// The server's nominal tick rate, used until a rate has been measured.
pub const NOMINAL_TICK_RATE: f64 = arena_sim::TICKS_PER_SECOND as f64;
/// Ticks per bucket (half a server second): each keeps its fastest snapshot.
const RATE_BUCKET_TICKS: u64 = arena_sim::TICKS_PER_SECOND / 2;
/// Buckets a tick-rate estimate looks back over: twenty server seconds.
pub const RATE_WINDOW_BUCKETS: usize = 40;
/// Snapshots one frame may receive and still count as timing evidence.
pub const FRESH_PER_FRAME: usize = 2;
/// Snapshots arriving more than this much later than the fastest ones are
/// treated as delayed (a backlog), not as evidence about the clock.
const LATE: f64 = 0.02;
/// The estimate stays within this fraction of the nominal rate. Real clocks
/// differ by parts per million; a misbehaving virtual machine was measured
/// 9% off.
pub const MAX_SKEW: f64 = 0.15;

/// Default/initial remote-fighter interpolation delay in ticks (100 ms at 30 Hz).
pub const DEFAULT_INTERP_DELAY_TICKS: f64 = 3.0;
/// Lower bound for adaptive remote interpolation delay (~41.7 ms at 30 Hz):
/// one full tick span plus a quarter-tick guard so clean links interpolate
/// smoothly without underrunning while cutting ~58 ms of unnecessary staleness.
pub const MIN_INTERP_DELAY_TICKS: f64 = 1.25;
/// Upper bound for adaptive remote interpolation delay (~166.7 ms at 30 Hz).
pub const MAX_INTERP_DELAY_TICKS: f64 = 5.0;
/// Sliding window of fresh snapshot arrivals inspected for jitter (~2 s at 30 Hz).
pub const INTERP_WINDOW: usize = 60;
/// Minimum fresh samples (~0.5 s) required before relaxing below the initial delay.
const INTERP_MIN_SAMPLES: usize = 15;
/// Headroom multiplier over observed 2 s arrival spread.
const INTERP_HEADROOM: f64 = 1.15;
/// Fast upward adaptation factor when jitter or clumping spikes.
const INTERP_RISE_ALPHA: f64 = 0.5;
/// Smooth downward decay per fresh frame (~0.75 ticks/s at 30 Hz) when links calm down.
const INTERP_DECAY_PER_FRAME: f64 = 0.025;
/// Delay bump applied at most once per distinct stalled `newest_tick` on view underrun.
const INTERP_UNDERRUN_STEP: f64 = 0.5;

/// Adaptive remote-fighter interpolation delay estimator (ADR 0049).
///
/// Tracks the arrival offset spread `max(now - tick / rate) - min(now - tick / rate)`
/// across a two-second sliding window of fresh (non-backlog) snapshots. Storing
/// `(tick, now)` pairs makes the spread invariant to [`TickRate`] convergence.
/// Delay expands quickly on jitter/clumping/loss stalls or view underruns and
/// relaxes slowly back down to [`MIN_INTERP_DELAY_TICKS`] on steady links.
#[derive(Clone, Debug)]
pub struct InterpDelay {
    samples: VecDeque<(u64, f64)>,
    last_tick: Option<u64>,
    last_underrun_tick: Option<u64>,
    delay: f64,
}
impl Default for InterpDelay {
    fn default() -> Self {
        Self {
            samples: VecDeque::new(),
            last_tick: None,
            last_underrun_tick: None,
            delay: DEFAULT_INTERP_DELAY_TICKS,
        }
    }
}
impl InterpDelay {
    /// Current target interpolation delay in server ticks.
    pub fn delay_ticks(&self) -> f64 {
        self.delay
    }

    /// Records the running snapshot ticks delivered in one frame at local `now`
    /// under estimated server `rate` (ticks/s). Frames carrying more than
    /// [`FRESH_PER_FRAME`] snapshots are treated as backlog bursts (startup or
    /// background tab catch-up) and ignored as jitter evidence.
    pub fn observe_frame(&mut self, now: f64, ticks: impl IntoIterator<Item = u64>, rate: f64) {
        if !now.is_finite() || !rate.is_finite() || rate <= 0.0 {
            return;
        }
        let mut fresh = [0u64; FRESH_PER_FRAME];
        let mut count = 0usize;
        let mut newest = None;
        for tick in ticks {
            if count < FRESH_PER_FRAME {
                fresh[count] = tick;
            }
            count += 1;
            newest = Some(newest.map_or(tick, |n: u64| n.max(tick)));
        }
        let Some(newest) = newest else {
            return;
        };
        if count > FRESH_PER_FRAME {
            if self.last_tick.is_some_and(|last| newest < last) {
                self.samples.clear();
                self.last_underrun_tick = None;
            }
            self.last_tick = Some(newest);
            return;
        }
        if self.last_tick.is_some_and(|last| newest < last) {
            self.samples.clear();
            self.last_underrun_tick = None;
            self.last_tick = None;
        }
        let mut recorded = false;
        for &tick in &fresh[..count] {
            if self.last_tick.is_none_or(|last| tick > last) {
                self.samples.push_back((tick, now));
                if self.samples.len() > INTERP_WINDOW {
                    self.samples.pop_front();
                }
                self.last_tick = Some(tick);
                recorded = true;
            }
        }
        if !recorded || self.samples.len() < INTERP_MIN_SAMPLES {
            return;
        }
        let mut min_offset = f64::INFINITY;
        let mut max_offset = f64::NEG_INFINITY;
        for &(tick, sample_now) in &self.samples {
            let offset = sample_now - tick as f64 / rate;
            if !offset.is_finite() {
                return;
            }
            min_offset = min_offset.min(offset);
            max_offset = max_offset.max(offset);
        }
        let spread_ticks = (max_offset - min_offset).max(0.0) * rate;
        if !spread_ticks.is_finite() {
            return;
        }
        let target = (MIN_INTERP_DELAY_TICKS + spread_ticks * INTERP_HEADROOM)
            .clamp(MIN_INTERP_DELAY_TICKS, MAX_INTERP_DELAY_TICKS);
        if target > self.delay {
            self.delay = (self.delay + (target - self.delay) * INTERP_RISE_ALPHA)
                .min(MAX_INTERP_DELAY_TICKS);
        } else {
            self.delay = (self.delay - INTERP_DECAY_PER_FRAME).max(target);
        }
    }

    /// Records a view buffer underrun while waiting past `newest_tick`.
    /// Ignored while waiting (`newest_tick == 0`) and deduplicated per distinct
    /// `newest_tick` so high-refresh renders during one packet stall bump the
    /// buffer at most once.
    pub fn observe_underrun(&mut self, newest_tick: u64) {
        if newest_tick == 0 {
            return;
        }
        if self.last_underrun_tick != Some(newest_tick) {
            self.last_underrun_tick = Some(newest_tick);
            self.delay = (self.delay + INTERP_UNDERRUN_STEP).min(MAX_INTERP_DELAY_TICKS);
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Measures how fast the server's ticks advance on the client's own clock.
///
/// A client must send one input per server tick, and its interpolated view
/// must advance at the server's pace. Both are driven by the server's rate
/// as this client's clock sees it: clocks drift, and a virtual machine's
/// clock was once measured 9% slow, which made a client sending a nominal
/// 30 inputs per second flood its server.
///
/// Delivery delay must not be mistaken for clock rate. After a stall (a
/// background tab) snapshots trickle in late for seconds, and ticks seem to
/// advance slowly; an estimate from first and last samples once dropped to
/// a third of the true rate, and the player moved in slow motion. Delay can
/// only make a snapshot later, never earlier, so the clock is the *lower
/// edge* of the samples. As network time protocols do, the estimate keeps
/// the fastest-arriving snapshot of each half server second and fits a line
/// through those, repeatedly discarding points well above the line.
#[derive(Clone, Debug, Default)]
pub struct TickRate {
    /// Per half server second (bucket of ticks): the tick and lowest offset seen,
    /// where offset = local time − tick ÷ nominal rate.
    buckets: VecDeque<(u64, u64, f64)>,
    last_tick: Option<u64>,
    /// The latest good estimate, kept across rewinds and short windows.
    held: Option<f64>,
}
impl TickRate {
    /// Records the snapshots one rendered frame received at local `now`.
    ///
    /// Several in one frame are a backlog (a page still loading, a tab back
    /// from the background), not timing evidence: they say nothing about
    /// when each was sent. Only a frame with at most [`FRESH_PER_FRAME`]
    /// counts, through its newest snapshot. Without this, a page that
    /// loaded behind a backlog fitted its first line through samples all
    /// received at one instant, read an impossibly fast server, and flooded
    /// it until inputs were folded.
    pub fn observe_frame(&mut self, now: f64, ticks: impl IntoIterator<Item = u64>) {
        let (count, newest) =
            ticks
                .into_iter()
                .fold((0, None), |(count, newest): (usize, Option<u64>), tick| {
                    (count + 1, Some(newest.map_or(tick, |n| n.max(tick))))
                });
        let Some(newest) = newest else {
            return;
        };
        if count > FRESH_PER_FRAME {
            if self.last_tick.is_some_and(|last| newest < last) {
                self.buckets.clear();
            }
            self.last_tick = Some(newest);
            return;
        }
        self.observe(now, newest);
    }

    /// Records that a snapshot for server `tick` arrived at local `now`.
    pub fn observe(&mut self, now: f64, tick: u64) {
        // A new round or a reconnect rewinds the tick: start a new line,
        // keeping the last estimate meanwhile.
        if self.last_tick.is_some_and(|last| tick < last) {
            self.buckets.clear();
        }
        self.last_tick = Some(tick);
        let offset = now - tick as f64 / NOMINAL_TICK_RATE;
        let bucket = tick / RATE_BUCKET_TICKS;
        match self.buckets.back_mut() {
            Some((at, best_tick, best)) if *at == bucket => {
                if offset < *best {
                    (*best_tick, *best) = (tick, offset);
                }
            }
            _ => self.buckets.push_back((bucket, tick, offset)),
        }
        while self.buckets.len() > RATE_WINDOW_BUCKETS {
            self.buckets.pop_front();
        }
        if let Some(rate) = self.fit() {
            self.held = Some(rate);
        }
    }

    /// Fits the lower edge of the bucket minima: least squares, then drop
    /// points more than `LATE` above the line and refit, a few times.
    fn fit(&self) -> Option<f64> {
        let mut points = [(0.0_f64, 0.0_f64); RATE_WINDOW_BUCKETS];
        let mut len = 0usize;
        for &(_, tick, offset) in &self.buckets {
            if len < RATE_WINDOW_BUCKETS {
                points[len] = (tick as f64, offset);
                len += 1;
            }
        }
        let mut slope = 0.0;
        for _ in 0..4 {
            if len < 3 {
                return None;
            }
            let slice = &points[..len];
            let n = len as f64;
            let (first, last) = (slice[0], slice[len - 1]);
            // A first estimate after about a second keeps a skewed client
            // from flooding the server while it waits for one; it must span
            // a second of server ticks and of local time.
            let local = |(tick, offset): (f64, f64)| offset + tick / NOMINAL_TICK_RATE;
            if last.0 - first.0 < NOMINAL_TICK_RATE || local(last) - local(first) < 1.0 {
                return None;
            }
            let (mx, my) = slice
                .iter()
                .fold((0.0, 0.0), |(x, y), (px, py)| (x + px / n, y + py / n));
            let (sxy, sxx) = slice.iter().fold((0.0, 0.0), |(sxy, sxx), (px, py)| {
                (sxy + (px - mx) * (py - my), sxx + (px - mx) * (px - mx))
            });
            slope = sxy / sxx;
            let intercept = my - slope * mx;
            // The lowest residual marks the lower edge; keep points near it.
            let lowest = slice
                .iter()
                .map(|(x, y)| y - (intercept + slope * x))
                .fold(f64::INFINITY, f64::min);
            let before = len;
            let mut kept = 0usize;
            for i in 0..len {
                let (x, y) = points[i];
                if y - (intercept + slope * x) - lowest <= LATE {
                    points[kept] = (x, y);
                    kept += 1;
                }
            }
            len = kept;
            if len == before {
                break;
            }
        }
        // offset = n (1/R − 1/R₀) + c, so the slope gives R.
        let rate = 1.0 / (slope + 1.0 / NOMINAL_TICK_RATE);
        let (low, high) = (
            NOMINAL_TICK_RATE * (1.0 - MAX_SKEW),
            NOMINAL_TICK_RATE * (1.0 + MAX_SKEW),
        );
        rate.is_finite().then(|| rate.clamp(low, high))
    }

    /// Server ticks per local second, once a few seconds have been seen.
    pub fn measured(&self) -> Option<f64> {
        self.held
    }
    /// The measured rate, or the nominal one until there is a measurement.
    pub fn rate(&self) -> f64 {
        self.held.unwrap_or(NOMINAL_TICK_RATE)
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Clone, Debug, Default)]
pub struct Predictor {
    /// The server's latest state plus every unacknowledged input.
    arena: Option<Arena>,
    actor: usize,
    round_ticks: Option<u64>,
    /// The match's preparation phase (ADR 0119), from `Welcome`: closed
    /// gates hold a replayed walk as the server's do.
    preparation_ticks: u64,
    pending: VecDeque<(u32, ActorInput)>,
    corrections: u64,
}

impl Predictor {
    /// Configures the authoritative round limit announced by `Welcome`.
    /// Ignores invalid values outside `1..=MAX_ROUND_TICKS`.
    pub fn set_round_limit(&mut self, round_ticks: u64) {
        if round_ticks > 0 && round_ticks <= MAX_ROUND_TICKS {
            self.round_ticks = Some(round_ticks);
            if let Some(arena) = self.arena.as_mut() {
                arena.set_round_limit(round_ticks);
            }
        }
    }
    /// Configures the match's preparation phase announced by `Welcome`
    /// (ADR 0119). Ignores values past `MAX_PREPARATION_TICKS`.
    pub fn set_preparation(&mut self, ticks: u64) {
        if ticks <= arena_sim::arena::MAX_PREPARATION_TICKS {
            self.preparation_ticks = ticks;
            if let Some(arena) = self.arena.as_mut() {
                arena.set_preparation(ticks);
            }
        }
    }
    /// The predicted state of this player's fighter, once reconciled once.
    pub fn predicted(&self) -> Option<Combatant> {
        self.arena
            .as_ref()
            .and_then(|arena| arena.fighters().get(self.actor).cloned())
    }
    /// Whether the predicted fighter is in the air: above the floor or the
    /// block it stands on (ADR 0141). `None` before the first reconcile.
    pub fn airborne(&self) -> Option<bool> {
        self.arena.as_ref().map(|arena| arena.airborne(self.actor))
    }
    /// Inputs sent but not yet acknowledged: how far ahead the prediction runs.
    pub fn pending(&self) -> usize {
        self.pending.len()
    }
    /// Reconciliations that moved the prediction.
    pub fn corrections(&self) -> u64 {
        self.corrections
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// While the match waits for players: forget inputs the server has
    /// acknowledged (it discards them) and predict nothing yet. Inputs still
    /// in flight stay queued, because the server may start the match before
    /// they arrive and then apply them; the first reconcile replays them.
    pub fn acknowledge(&mut self, ack: u32) {
        while self.pending.front().is_some_and(|(seq, _)| *seq <= ack) {
            self.pending.pop_front();
        }
        self.arena = None;
    }

    /// Applies this player's input `seq` for the next tick, as the server
    /// will. Combat actions (casts and cancellations) are never predicted:
    /// the server stays sole authority for casts, cooldowns, resources and
    /// interrupts. Returns the new predicted state, or `None` before the first
    /// reconcile.
    pub fn apply(&mut self, seq: u32, input: ActorInput) -> Option<Combatant> {
        let input = ActorInput {
            action: None,
            ..input
        };
        self.pending.push_back((seq, input));
        if self.pending.len() > MAX_PENDING {
            self.pending.pop_front();
        }
        let actor = self.actor;
        let arena = self.arena.as_mut()?;
        step(arena, actor, input);
        arena.fighters().get(actor).cloned()
    }

    /// Rebuilds from the server's state (`fighters` in server actor order,
    /// `actor` this player's seat, `ack` the last input it applied) and
    /// replays the inputs it has not applied yet. Active casts, held spells
    /// and auras other than crowd control, movement speed and stealth are stripped
    /// from the local prediction arena, and weapons do not swing in it, so
    /// timed cast completions, held casts firing, damage, kills, resources,
    /// the GCD and round endings are never client-predicted (ADR 0048,
    /// ADR 0064, ADR 0099).
    /// Returns how far the prediction moved, in millimetres, or `None` if
    /// there was none yet.
    pub fn reconcile(
        &mut self,
        layout: &Layout,
        tick: u64,
        mut fighters: Vec<Combatant>,
        result: Option<RoundResult>,
        actor: usize,
        ack: u32,
    ) -> Option<u64> {
        while self.pending.front().is_some_and(|(seq, _)| *seq <= ack) {
            self.pending.pop_front();
        }
        let before = self.predicted();
        // A match's players, then their summons (ADR 0110); the restore
        // below checks the roster's shape.
        let valid = (2..=crate::MAX_MATCH_FIGHTERS).contains(&fighters.len());
        if !valid {
            return None;
        }
        if actor >= fighters.len() {
            self.arena = None;
            return None;
        }
        // Never predict timed cast completions, held spells firing or
        // phantom kills while replaying movement.
        for fighter in &mut fighters {
            strip_unpredicted(fighter);
        }
        let round_ticks = self.round_ticks.unwrap_or(MAX_ROUND_TICKS);
        let mut arena = match self.arena.take() {
            Some(mut existing) if existing.layout().same_map(layout) => {
                if !existing.restore_in_place(tick, &fighters, result)
                    || !existing.set_round_limit(round_ticks)
                    || !existing.set_preparation(self.preparation_ticks)
                {
                    return None;
                }
                existing
            }
            _ => Arena::restore(layout.clone(), tick, fighters, result)?
                .with_round_limit(round_ticks)?
                .with_preparation(self.preparation_ticks)?,
        };
        // Nor swings (ADR 0099): their damage and kills are the server's.
        arena.set_auto_attacks(false);
        // A channel kept to slow the walk only counts down (ADR 0115).
        arena.set_replaying(true);
        for (_, input) in &self.pending {
            step(&mut arena, actor, *input);
        }
        let after = arena.fighters()[actor].clone();
        self.arena = Some(arena);
        self.actor = actor;
        let moved = before.map(|before| distance(before, after))?;
        if moved > 0 {
            self.corrections += 1;
        }
        Some(moved)
    }
}

/// What a movement replay keeps of a fighter (ADR 0048, ADR 0064): no cast
/// in progress or held spell, and of its auras only crowd control,
/// movement speed and stealth (the Veil slows its walk), which change how it
/// moves. Damage and healing over time
/// and damage modifiers are left to the server, so a replay never pulses
/// damage or predicts a kill. A channel that slows its caster's walk
/// (ADR 0115) stays, and the replay only counts it down
/// (`Arena::set_replaying`), so walking while channelling predicts the
/// server's pace.
fn strip_unpredicted(fighter: &mut Combatant) {
    use arena_sim::auras::AuraEffect;
    if !fighter
        .channel()
        .is_some_and(|channel| channel.move_percent < 100)
    {
        fighter.active_cast = None;
    }
    fighter.buffered_cast = None;
    // Telegraphs and zones act on others (ADR 0102): never replayed; nor
    // are ground anchors, whose flares act and which close on their own
    // (ADR 0117). Everyone's wall stays (ADR 0232): it is in this player's
    // way, and the ticks it turns solid and goes on are known.
    fighter.areas.clear();
    fighter.anchors.clear();
    fighter.auras.remove_where(|aura| {
        !matches!(
            aura.spec().map(|spec| spec.effect),
            Some(AuraEffect::Control(_) | AuraEffect::MovementSpeed(_) | AuraEffect::Stealth(_))
        )
    });
}

impl Predictor {
    /// [`Self::reconcile`] for a hub world (ADR 0057): rebuilds from the
    /// snapshot's roster and fighters (`Snapshot::hub_arena`, so the same
    /// checks as the wire) and replays the unacknowledged inputs of the
    /// player in slot `actor`. Casts are stripped as in a match: only
    /// movement is predicted. `None` for a snapshot without a roster, an
    /// inconsistent one, or an `actor` slot no player holds.
    pub fn reconcile_hub(&mut self, snapshot: &crate::Snapshot, actor: usize) -> Option<u64> {
        while self
            .pending
            .front()
            .is_some_and(|(seq, _)| *seq <= snapshot.ack)
        {
            self.pending.pop_front();
        }
        let before = self.predicted();
        let mut stripped = snapshot.clone();
        stripped.events.clear();
        // Movement only: no cast in progress and no held spell may fire in
        // the replay (ADR 0048).
        for fighter in &mut stripped.fighters {
            let mut combatant = fighter.combatant();
            strip_unpredicted(&mut combatant);
            fighter.active_cast = combatant.active_cast.map(Into::into);
            fighter.buffered_cast = None;
            fighter.auras = crate::WireAuras(combatant.auras);
            fighter.areas = crate::WireAreas::default();
            fighter.anchors = crate::WireAnchors::default();
        }
        let Some(mut arena) = stripped.hub_arena() else {
            self.arena = None;
            return None;
        };
        arena.set_auto_attacks(false);
        arena.set_replaying(true);
        if arena.slots().get(actor).map(|slot| slot.occupant)
            != Some(arena_sim::arena::Occupant::Player)
        {
            self.arena = None;
            return None;
        }
        for (_, input) in &self.pending {
            step(&mut arena, actor, *input);
        }
        let after = arena.fighters()[actor].clone();
        self.arena = Some(arena);
        self.actor = actor;
        let moved = before.map(|before| distance(before, after))?;
        if moved > 0 {
            self.corrections += 1;
        }
        Some(moved)
    }
}

fn step(arena: &mut Arena, actor: usize, input: ActorInput) {
    let mut slots = [ActorInput::default(); crate::MAX_WORLD_FIGHTERS];
    if let Some(slot) = slots.get_mut(actor) {
        *slot = input;
        arena.advance(&slots[..=actor]);
    } else {
        let mut slots = vec![ActorInput::default(); actor + 1];
        slots[actor] = input;
        arena.advance(&slots);
    }
}

/// Distance between two predicted states, in millimetres, including height.
pub fn distance(a: Combatant, b: Combatant) -> u64 {
    let dx = i64::from(a.position.x) - i64::from(b.position.x);
    let dz = i64::from(a.position.z) - i64::from(b.position.z);
    let dy = i64::from(a.height) - i64::from(b.height);
    ((dx * dx + dz * dz + dy * dy) as u64).isqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::arena::Axes;

    fn layout() -> Layout {
        arena_map::colosseum().layout
    }
    fn walk(seq: u32) -> (u32, ActorInput) {
        (
            seq,
            ActorInput {
                movement: Some(Axes { x: 0, z: -1000 }),
                facing: Some(0),
                jump: seq == 3,
                action: ActorInput::pulse(1),
                rewind_ticks: 0,
                cast_buffer_ticks: 0,
                selected: None,
                cancel_aura: None,
            },
        )
    }

    /// A stand-in server applying one input per tick, as `arena-world` does.
    fn server_tick(server: &mut Arena, input: Option<ActorInput>) {
        server.advance(&[input.unwrap_or_default()]);
    }

    #[test]
    fn predictions_match_a_server_that_applies_one_input_per_tick() {
        let mut server = Arena::practice(layout(), 1).unwrap();
        let mut predictor = Predictor::default();
        // Nothing to predict from yet.
        assert_eq!(predictor.apply(0, ActorInput::default()), None);
        predictor.reconcile(&layout(), 0, server.fighters().to_vec(), None, 0, 0);
        // The client runs two ticks ahead of the server's acknowledgements.
        let mut sent = Vec::new();
        for seq in 1..=40 {
            let (seq, input) = walk(seq);
            let predicted = predictor.apply(seq, input).unwrap();
            sent.push(input);
            if seq > 2 {
                let applied = sent[(seq - 3) as usize];
                server_tick(&mut server, Some(applied));
                let moved = predictor.reconcile(
                    &layout(),
                    server.tick(),
                    server.fighters().to_vec(),
                    None,
                    0,
                    seq - 2,
                );
                assert_eq!(moved, Some(0), "tick {seq}");
                assert_eq!(predictor.predicted(), Some(predicted));
                assert_eq!(predictor.pending(), 2);
            }
        }
        assert_eq!(predictor.corrections(), 0);
        // Attacks are left to the server: the opponent was never hurt.
        assert_eq!(
            server.fighters()[1].health,
            arena_sim::arena::max_health(arena_sim::classes::Class::DEFAULT)
        );
    }

    /// ADR 0110: a roster with summons after the players (an odd count)
    /// is still predicted from, and the player's walking agrees with the
    /// server's while its ghoul follows it.
    #[test]
    fn a_roster_with_summons_is_predicted_from() {
        use arena_sim::arena::ArenaCommand;
        use arena_sim::classes::Class;
        let mut server = Arena::seated(layout(), &[Class::TestMelee; 2]).unwrap();
        server.set_auto_attacks(false);
        server.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: arena_sim::spells::SpellId::named("test_raise"),
            target: Some(0),
        }]);
        assert_eq!(server.fighters().len(), 3);
        let mut predictor = Predictor::default();
        predictor.reconcile(
            &layout(),
            server.tick(),
            server.fighters().to_vec(),
            None,
            0,
            0,
        );
        let walk = ActorInput {
            movement: Some(Axes { x: 0, z: -1000 }),
            ..ActorInput::default()
        };
        for seq in 1..=10 {
            let predicted = predictor.apply(seq, walk).expect("a prediction");
            server_tick(&mut server, Some(walk));
            let moved = predictor.reconcile(
                &layout(),
                server.tick(),
                server.fighters().to_vec(),
                None,
                0,
                seq,
            );
            assert_eq!(moved, Some(0), "tick {seq}");
            assert_eq!(predicted.position, server.fighters()[0].position);
        }
    }

    /// ADR 0168: a player with a build is predicted from like any other,
    /// their build with them, while a cast it quickened is in progress.
    #[test]
    fn a_player_with_a_build_is_predicted_without_correction() {
        use arena_sim::arena::ArenaCommand;
        use arena_sim::classes::Class;
        let points = arena_sim::data::CombatData::embedded().rules().stats.points as u8;
        let stats = arena_sim::stats::StatPoints {
            cast_speed: points,
            crit: 0,
            defense: 0,
            ruin: 0,
        };
        let mut fighters = Arena::seated(layout(), &[Class::Test; 2])
            .unwrap()
            .fighters()
            .to_vec();
        // Within the bolt's reach.
        fighters[1].position = arena_sim::arena::Position {
            x: fighters[0].position.x,
            z: fighters[0].position.z + 5_000,
        };
        let mut server = Arena::restore(layout(), 0, fighters, None).unwrap();
        assert!(server.set_stats(0, stats));
        server.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: arena_sim::spells::SpellId::named("rift_bolt"),
            target: Some(1),
        }]);
        assert!(server.fighters()[0].active_cast.is_some());
        let mut predictor = Predictor::default();
        predictor.reconcile(
            &layout(),
            server.tick(),
            server.fighters().to_vec(),
            None,
            0,
            0,
        );
        let walk = ActorInput {
            movement: Some(Axes { x: 0, z: -1000 }),
            ..ActorInput::default()
        };
        for seq in 1..=10 {
            let predicted = predictor.apply(seq, walk).expect("a prediction");
            assert_eq!(predicted.stats, stats);
            server_tick(&mut server, Some(walk));
            let moved = predictor.reconcile(
                &layout(),
                server.tick(),
                server.fighters().to_vec(),
                None,
                0,
                seq,
            );
            assert_eq!(moved, Some(0), "tick {seq}");
            assert_eq!(predicted.position, server.fighters()[0].position);
        }
    }

    /// ADR 0106: a knockback the server started carries the predicted
    /// fighter along its path in the replay, the player's walking ignored
    /// as the server ignores it, so the prediction never rubber-bands.
    #[test]
    fn a_timed_move_is_replayed_without_correction() {
        use arena_sim::arena::{CastAction, Position};
        use arena_sim::classes::Class;
        use arena_sim::spells::SpellId;
        let mut server = Arena::seated(layout(), &[Class::TestMelee, Class::TestMelee]).unwrap();
        server.set_auto_attacks(false);
        let at = server.fighters()[0].position;
        let mut fighters = server.fighters().to_vec();
        fighters[1].position = Position {
            x: at.x,
            z: at.z + 2_000,
        };
        let mut server = Arena::restore(layout(), 0, fighters, None).unwrap();
        server.set_auto_attacks(false);
        let walk = |seq: u32| ActorInput {
            movement: Some(Axes { x: 1000, z: 0 }),
            facing: Some(0),
            ..walk(seq).1
        };
        let walk = |seq: u32| ActorInput {
            action: None,
            jump: false,
            ..walk(seq)
        };
        let mut predictor = Predictor::default();
        predictor.reconcile(&layout(), 0, server.fighters().to_vec(), None, 0, 0);
        let mut sent = Vec::new();
        let mut moved_by_shove = false;
        for seq in 1..=40 {
            let input = walk(seq);
            predictor.apply(seq, input).unwrap();
            sent.push(input);
            if seq > 2 {
                let applied = sent[(seq - 3) as usize];
                // The opponent shoves the player once, early on.
                let shove = (seq == 4).then_some(CastAction::Cast {
                    spell: SpellId::named("test_shove"),
                    target: Some(1),
                });
                server.advance(&[
                    applied,
                    ActorInput {
                        action: shove,
                        ..ActorInput::default()
                    },
                ]);
                moved_by_shove |= server.fighters()[0].motion.is_some();
                let before = predictor.predicted().unwrap();
                predictor.reconcile(
                    &layout(),
                    server.tick(),
                    server.fighters().to_vec(),
                    None,
                    0,
                    seq - 2,
                );
                // The replay from the server's state matches the server
                // stepping the same inputs.
                let mut ahead = server.clone();
                for input in &sent[(seq - 2) as usize..] {
                    ahead.advance(&[*input, ActorInput::default()]);
                }
                let predicted = predictor.predicted().unwrap();
                assert_eq!(
                    predicted.position,
                    ahead.fighters()[0].position,
                    "tick {seq}"
                );
                // Once the move is known, nothing pulls the player back.
                if seq > 6 {
                    assert_eq!(before.position, predicted.position, "tick {seq}");
                }
            }
        }
        assert!(moved_by_shove);
    }

    /// ADR 0106 (changed 2026-12-15 and 2026-12-18): a teleport cast
    /// mid-jump (Shadeslip here, as every other) lands the
    /// server's fighter on the ground. The cast is never predicted, so the
    /// prediction learns the landing from the snapshot (height and rise or
    /// fall 0) and replays the inputs since from there: a jump pressed
    /// right after the cast is predicted from the ground, as the server
    /// steps it.
    #[test]
    fn a_teleport_mid_jump_is_replayed_from_the_ground() {
        use arena_sim::arena::{CastAction, Combatant, Position};
        use arena_sim::classes::Class;
        use arena_sim::spells::SpellId;
        let server = Arena::seated(layout(), &[Class::TestMelee, Class::TestMelee]).unwrap();
        let at = server.fighters()[0].position;
        let mut fighters = server.fighters().to_vec();
        fighters[0] = Combatant::of_class(Class::Nightblade, at, 0);
        fighters[1].position = Position {
            x: at.x,
            z: at.z + 5_000,
        };
        let mut server = Arena::restore(layout(), 0, fighters, None).unwrap();
        server.set_auto_attacks(false);
        let shadeslip = SpellId::named("shadeslip");
        // Jump, rise for two ticks, Shadeslip mid-air, then jump again.
        let input = |seq: u32| ActorInput {
            jump: seq == 1 || seq == 5,
            action: (seq == 4).then_some(CastAction::Cast {
                spell: shadeslip,
                target: Some(1),
            }),
            ..ActorInput::default()
        };
        let mut predictor = Predictor::default();
        predictor.reconcile(&layout(), 0, server.fighters().to_vec(), None, 0, 0);
        let mut sent = Vec::new();
        let mut slipped = false;
        for seq in 1..=30 {
            predictor.apply(seq, input(seq)).unwrap();
            sent.push(input(seq));
            if seq > 2 {
                let acked = seq - 2;
                let before = server.fighters()[0].position;
                server.advance(&[sent[(acked - 1) as usize], ActorInput::default()]);
                if acked == 4 {
                    let me = &server.fighters()[0];
                    assert_ne!(me.position, before, "Shadeslip landed");
                    assert_eq!((me.height, me.vertical_velocity), (0, 0));
                    slipped = true;
                }
                predictor.reconcile(
                    &layout(),
                    server.tick(),
                    server.fighters().to_vec(),
                    None,
                    0,
                    acked,
                );
                // The replay matches the server stepping the inputs not yet
                // acknowledged (as sent, casts dropped as the replay drops
                // them).
                let mut ahead = server.clone();
                for input in &sent[acked as usize..] {
                    let input = ActorInput {
                        action: None,
                        ..*input
                    };
                    ahead.advance(&[input, ActorInput::default()]);
                }
                let predicted = predictor.predicted().unwrap();
                let expected = &ahead.fighters()[0];
                assert_eq!(predicted.position, expected.position, "seq {seq}");
                assert_eq!(predicted.height, expected.height, "seq {seq}");
                assert_eq!(
                    predicted.vertical_velocity, expected.vertical_velocity,
                    "seq {seq}"
                );
                // Once the landing is known, the jump after it is predicted
                // from the ground: two ticks into a fresh jump.
                if acked == 4 {
                    use arena_sim::arena::{GRAVITY, JUMP_SPEED};
                    assert_eq!(
                        (predicted.height, predicted.vertical_velocity),
                        (2 * JUMP_SPEED - GRAVITY, JUMP_SPEED - 2 * GRAVITY),
                        "jumped again: {predicted:?}"
                    );
                }
            }
        }
        assert!(slipped);
    }

    /// ADR 0115: walking while channelling a channel that slows its
    /// caster is replayed at the channel's pace, so once the server's
    /// channel is known the prediction never rubber-bands, through to the
    /// channel's end and the full speed after it.
    #[test]
    fn walking_while_channelling_is_replayed_at_the_channels_pace() {
        use arena_sim::arena::{CastAction, Position};
        use arena_sim::classes::{Class, Resource};
        use arena_sim::spells::SpellId;
        let millwheel = SpellId::named("test_millwheel");
        let server = Arena::seated(layout(), &[Class::TestMelee, Class::TestMelee]).unwrap();
        let at = server.fighters()[0].position;
        let mut fighters = server.fighters().to_vec();
        fighters[1].position = Position {
            x: at.x,
            z: at.z + 2_000,
        };
        fighters[0].set_resource(Resource::Momentum, 100);
        let mut server = Arena::restore(layout(), 0, fighters, None).unwrap();
        server.set_auto_attacks(false);
        let walk = |seq: u32| ActorInput {
            movement: Some(Axes { x: 1000, z: 0 }),
            facing: Some(0),
            action: (seq == 1).then_some(CastAction::Cast {
                spell: millwheel,
                target: Some(1),
            }),
            ..ActorInput::default()
        };
        let mut predictor = Predictor::default();
        predictor.reconcile(&layout(), 0, server.fighters().to_vec(), None, 0, 0);
        let mut sent = Vec::new();
        let mut known = None;
        let total = millwheel.spell().cast_ticks;
        for seq in 1..=total + 20 {
            let input = walk(seq);
            predictor.apply(seq, input).unwrap();
            sent.push(input);
            if seq > 2 {
                server_tick(&mut server, Some(sent[(seq - 3) as usize]));
                predictor.reconcile(
                    &layout(),
                    server.tick(),
                    server.fighters().to_vec(),
                    None,
                    0,
                    seq - 2,
                );
                if server.fighters()[0].active_cast.is_some() && known.is_none() {
                    known = Some(predictor.corrections());
                }
            }
        }
        let known = known.expect("the server started the channel");
        assert!(server.fighters()[0].active_cast.is_none(), "it ended");
        assert_eq!(predictor.corrections(), known);
    }

    #[test]
    fn a_server_that_disagrees_corrects_the_prediction() {
        let mut server = Arena::practice(layout(), 1).unwrap();
        let mut predictor = Predictor::default();
        predictor.reconcile(&layout(), 0, server.fighters().to_vec(), None, 0, 0);
        let (seq, input) = walk(1);
        predictor.apply(seq, input).unwrap();
        // The server never received it: one tick idle instead of a step.
        server_tick(&mut server, None);
        let moved = predictor
            .reconcile(&layout(), 1, server.fighters().to_vec(), None, 0, 0)
            .unwrap();
        assert_eq!(moved, 0, "still pending, so replayed: no change");
        // When the server reports seq 1 applied with the fighter standing
        // still, the prediction takes the server's word.
        let moved = predictor
            .reconcile(&layout(), 1, server.fighters().to_vec(), None, 0, 1)
            .unwrap();
        assert_eq!(moved, arena_sim::arena::MOVE_PER_TICK as u64);
        assert_eq!(predictor.corrections(), 1);
        assert_eq!(predictor.predicted(), Some(server.fighters()[0].clone()));
    }

    #[test]
    fn inputs_in_flight_when_the_match_starts_are_predicted() {
        let mut server = Arena::practice(layout(), 1).unwrap();
        let mut predictor = Predictor::default();
        // Waiting: inputs 1-3 are sent; the server discards 1 and 2 (acked)
        // and then starts, applying 3, which was still in flight.
        for seq in 1..=3 {
            predictor.apply(seq, walk(seq).1);
        }
        predictor.acknowledge(2);
        assert_eq!(
            predictor.predicted(),
            None,
            "nothing predicted while waiting"
        );
        assert_eq!(predictor.pending(), 1);
        predictor.reconcile(&layout(), 0, server.fighters().to_vec(), None, 0, 2);
        let predicted = predictor.predicted().unwrap();
        server_tick(&mut server, Some(walk(3).1));
        let moved = predictor.reconcile(&layout(), 1, server.fighters().to_vec(), None, 0, 3);
        assert_eq!(moved, Some(0));
        assert_eq!(predictor.predicted(), Some(predicted));
        assert_eq!(predictor.corrections(), 0);
    }

    #[test]
    fn a_finished_round_and_other_seats_are_respected() {
        let server = Arena::practice(layout(), 2).unwrap();
        let mut predictor = Predictor::default();
        // Seat 3 predicts its own fighter.
        predictor.reconcile(&layout(), 0, server.fighters().to_vec(), None, 3, 0);
        let moved = predictor.apply(1, walk(1).1).unwrap();
        assert_ne!(moved.position, server.fighters()[3].position);
        // After the result nothing moves (for both mutual-KO and time-limit draws).
        for result in [RoundResult::Draw, RoundResult::TimeLimitDraw] {
            let mut over = Predictor::default();
            over.reconcile(&layout(), 0, server.fighters().to_vec(), Some(result), 0, 0);
            assert_eq!(over.apply(1, walk(1).1), Some(server.fighters()[0].clone()));
        }
        // A seat outside the roster predicts nothing.
        let mut lost = Predictor::default();
        assert_eq!(
            lost.reconcile(&layout(), 0, server.fighters().to_vec(), None, 9, 0),
            None
        );
        assert_eq!(lost.predicted(), None);
    }

    #[test]
    fn prediction_holds_the_walk_behind_a_closed_gate() {
        // ADR 0119: the server's preparation phase holds actor 0 behind
        // its start room's gate; a predictor told the phase's length
        // predicts the same stop, and the walk through the opening once
        // the gates open, with no corrections.
        let preparation = 40;
        let mut server = Arena::practice(layout(), 1)
            .unwrap()
            .with_preparation(preparation)
            .unwrap();
        let mut predictor = Predictor::default();
        predictor.set_preparation(preparation);
        predictor.reconcile(&layout(), 0, server.fighters().to_vec(), None, 0, 0);
        let room = layout()
            .room_holding(server.fighters()[0].position)
            .cloned()
            .expect("actor 0 starts in a room");
        let gate = layout().gated_region(&room);
        let mut held = false;
        for seq in 1..=80 {
            let (_, input) = walk(seq);
            let input = ActorInput {
                action: None,
                ..input
            };
            predictor.apply(seq, input);
            server.advance(&[input]);
            if server.preparing() {
                assert!(gate.contains(server.fighters()[0].position));
                held |= server.fighters()[0].position.z == gate.min.z;
            }
            let moved = predictor.reconcile(
                &layout(),
                server.tick(),
                server.fighters().to_vec(),
                server.result(),
                0,
                seq,
            );
            assert_eq!(moved, Some(0), "seq {seq}");
            assert_eq!(predictor.predicted().as_ref(), server.fighters().first());
        }
        assert!(held, "the walk met the gate");
        assert!(!gate.contains(server.fighters()[0].position));
        assert_eq!(predictor.corrections(), 0);
        // A predictor never told of the phase would walk through the gate.
        let mut unaware = Predictor::default();
        let fresh = Arena::practice(layout(), 1).unwrap();
        unaware.reconcile(&layout(), 0, fresh.fighters().to_vec(), None, 0, 0);
        for seq in 1..=40 {
            unaware.apply(seq, walk(seq).1);
        }
        assert!(!gate.contains(unaware.predicted().unwrap().position));
    }

    #[test]
    fn prediction_respects_custom_round_limit_across_time_expiry() {
        let mut server = Arena::practice(layout(), 1)
            .unwrap()
            .with_round_limit(4)
            .unwrap();
        let mut predictor = Predictor::default();
        predictor.set_round_limit(4);
        predictor.reconcile(&layout(), 0, server.fighters().to_vec(), None, 0, 0);
        // Send 6 movement inputs; only the first 4 ticks happen before TimeLimitDraw.
        let mut sent = Vec::new();
        for seq in 1..=6 {
            let (_, input) = walk(seq);
            predictor.apply(seq, input);
            sent.push(input);
        }
        let expected_after_4 = {
            let mut replay = server.clone();
            for input in sent.iter().take(4) {
                replay.advance(&[*input]);
            }
            assert_eq!(replay.result(), Some(RoundResult::TimeLimitDraw));
            replay.fighters()[0].clone()
        };
        assert_eq!(predictor.predicted(), Some(expected_after_4.clone()));
        // Reconciling at tick 3 (one tick left) replays the remaining pending inputs
        // and still stops cleanly at tick 4 with zero corrections.
        for input in sent.iter().take(3) {
            server.advance(&[*input]);
        }
        let moved = predictor.reconcile(
            &layout(),
            server.tick(),
            server.fighters().to_vec(),
            server.result(),
            0,
            3,
        );
        assert_eq!(moved, Some(0));
        assert_eq!(predictor.corrections(), 0);
        assert_eq!(predictor.predicted(), Some(expected_after_4));
    }

    #[test]
    fn prediction_moves_under_crowd_control_and_slows_but_never_pulses_damage() {
        use arena_sim::arena::Position;
        use arena_sim::auras::{Aura, Auras};
        use arena_sim::spells::SpellId;

        let aura = |spell, remaining_ticks| Aura {
            spell,
            effect: 0,
            caster: 1,
            remaining_ticks,
            amount: 0,
        };
        let mut fighters = Arena::practice(layout(), 1).unwrap().fighters().to_vec();
        fighters[0].position = Position { x: 0, z: 0 };
        fighters[1].position = Position { x: 0, z: -3_000 };
        // One health left and a Blight pulse due in the replay, slowed.
        fighters[0].health = 1;
        fighters[0].auras = Auras::from_list(&[
            aura(SpellId::named("blight"), 31),
            aura(SpellId::named("hobble"), 100),
        ])
        .unwrap();
        let mut predictor = Predictor::default();
        predictor.reconcile(&layout(), 10, fighters.clone(), None, 0, 0);
        for seq in 1..=2 {
            predictor.apply(seq, walk(seq).1);
        }
        let predicted = predictor.predicted().unwrap();
        assert_eq!(predicted.health, 1, "no predicted damage over time");
        assert_eq!(
            predicted.position.z,
            -2 * (arena_sim::arena::MOVE_PER_TICK / 2),
            "the slow is predicted"
        );
        // Only movement-shaping auras are kept.
        assert_eq!(predicted.auras.len(), 1);

        // Rooted: the replay stands still.
        fighters[0].auras = Auras::from_list(&[aura(SpellId::named("thornbind"), 100)]).unwrap();
        let mut predictor = Predictor::default();
        predictor.reconcile(&layout(), 10, fighters, None, 0, 0);
        for seq in 1..=2 {
            predictor.apply(seq, walk(seq).1);
        }
        assert_eq!(
            predictor.predicted().unwrap().position,
            Position { x: 0, z: 0 }
        );
    }

    /// The Veil slows the walk on the server (`Auras::speed_percent`): a
    /// replay that dropped it walked at full pace and was pulled back by
    /// every snapshot (the user, 2026-12-20: "rubberbanding slightly").
    #[test]
    fn prediction_walks_at_the_veils_pace() {
        use arena_sim::arena::Position;
        use arena_sim::auras::{Aura, Auras};
        use arena_sim::spells::SpellId;

        let mut fighters = Arena::practice(layout(), 1).unwrap().fighters().to_vec();
        fighters[0].position = Position { x: 0, z: 0 };
        fighters[1].position = Position { x: 0, z: -3_000 };
        fighters[0].auras = Auras::from_list(&[Aura {
            spell: SpellId::named("draw_the_veil"),
            effect: 0,
            caster: 0,
            remaining_ticks: 900,
            // Stealth holds the duration it was put on with.
            amount: 900,
        }])
        .unwrap();
        let pace = fighters[0].speed_percent();
        assert!(pace < 100, "the Veil slows: {pace}");
        let mut predictor = Predictor::default();
        predictor.reconcile(&layout(), 10, fighters, None, 0, 0);
        for seq in 1..=2 {
            predictor.apply(seq, walk(seq).1);
        }
        let predicted = predictor.predicted().unwrap();
        assert_eq!(predicted.speed_percent(), pace, "the Veil is kept");
        assert_eq!(
            predicted.position.z,
            -2 * (arena_sim::arena::MOVE_PER_TICK * pace / 100)
        );
    }

    #[test]
    fn prediction_never_completes_active_casts_or_freezes_movement_on_phantom_kills() {
        use arena_sim::arena::{ActiveCastState, Position};
        use arena_sim::spells::SpellId;

        let mut fighters = Arena::practice(layout(), 1).unwrap().fighters().to_vec();
        fighters[0].position = Position { x: 0, z: 0 };
        fighters[1].position = Position { x: 0, z: -3_000 };
        // Both fighters are one tick away from lethal Rift Bolt completions at 30 HP.
        fighters[0].health = 30;
        fighters[1].health = 30;
        fighters[0].active_cast = Some(ActiveCastState {
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            point: None,
            remaining_ticks: 1,
            total_ticks: 45,
        });
        fighters[1].active_cast = Some(ActiveCastState {
            spell: SpellId::named("rift_bolt"),
            target: Some(0),
            point: None,
            remaining_ticks: 1,
            total_ticks: 45,
        });

        let mut predictor = Predictor::default();
        predictor.reconcile(&layout(), 10, fighters.clone(), None, 0, 0);
        // Replaying 3 movement inputs must keep moving smoothly without predicting
        // either fighter's lethal cast completion.
        for seq in 1..=3 {
            predictor.apply(seq, walk(seq).1);
        }
        let predicted = predictor.predicted().unwrap();
        assert_eq!(predicted.health, 30);
        assert_eq!(predicted.active_cast, None);
        assert_eq!(
            predicted.position.z,
            -3 * arena_sim::arena::MOVE_PER_TICK,
            "movement prediction must not freeze on unconfirmed casts"
        );
    }

    #[test]
    fn prediction_never_fires_held_spells() {
        use arena_sim::arena::{BufferedCast, Position};
        use arena_sim::spells::SpellId;

        // An instant spell held while walking, and one with a cast time held
        // while standing (moving refuses it anyway).
        let cases = [
            (
                SpellId::named("pulse"),
                true,
                -3 * arena_sim::arena::MOVE_PER_TICK,
            ),
            (SpellId::named("rift_bolt"), false, 0),
        ];
        for (spell, walking, moved_z) in cases {
            // Movement only, as `apply` sends it.
            let input = |seq: u32| {
                let walk = ActorInput {
                    action: None,
                    ..walk(seq).1
                };
                if walking {
                    walk
                } else {
                    ActorInput {
                        movement: None,
                        jump: false,
                        ..walk
                    }
                }
            };
            let mut fighters = Arena::practice(layout(), 1).unwrap().fighters().to_vec();
            fighters[0].position = Position { x: 0, z: 0 };
            fighters[1].position = Position { x: 0, z: -3_000 };
            // Held on a GCD that ends this tick: the server fires it.
            fighters[0].gcd_remaining = 1;
            fighters[0].buffered_cast = Some(BufferedCast {
                spell,
                target: Some(1),
                point: None,
                turn: 0,
            });
            let resource = fighters[0].resource(arena_sim::classes::Resource::Mana);

            // The bug this guards: replayed with the held spell kept, the
            // same movement fires it (a spend and a new GCD).
            let mut unstripped = Arena::restore(layout(), 10, fighters.clone(), None).unwrap();
            step(&mut unstripped, 0, input(1));
            step(&mut unstripped, 0, input(2));
            let fired = unstripped.fighters()[0].clone();
            assert!(
                fired.buffered_cast.is_none()
                    && fired.gcd_remaining > 0
                    && (fired.resource(arena_sim::classes::Resource::Mana) < resource
                        || fired.active_cast.is_some()),
                "{spell:?}: the held spell fires when replayed unstripped: {fired:?}"
            );

            let mut predictor = Predictor::default();
            predictor.reconcile(&layout(), 10, fighters, None, 0, 0);
            for seq in 1..=3 {
                predictor.apply(seq, input(seq));
            }
            let predicted = predictor.predicted().unwrap();
            assert_eq!(predicted.buffered_cast, None, "{spell:?}");
            assert_eq!(predicted.active_cast, None, "{spell:?}");
            assert_eq!(
                predicted.resource(arena_sim::classes::Resource::Mana),
                resource,
                "{spell:?}: no predicted spend"
            );
            assert_eq!(predicted.gcd_remaining, 0, "{spell:?}: no predicted GCD");
            assert_eq!(
                predicted.position.z, moved_z,
                "{spell:?}: movement is still predicted"
            );
        }
    }
}

#[cfg(test)]
mod swing_tests {
    use super::*;
    use arena_sim::arena::{Axes, Position};
    use arena_sim::classes::Class;

    /// A replay never swings (ADR 0099): a melee player standing over an
    /// enemy with one swing of health left keeps walking in its prediction
    /// instead of predicting the kill and the end of the round.
    #[test]
    fn a_replay_never_predicts_a_swing() {
        let layout = arena_map::colosseum().layout;
        let seated = Arena::seated(layout.clone(), &[Class::TestMelee, Class::Test]).unwrap();
        let mut fighters = seated.fighters().to_vec();
        fighters[1].position = Position {
            x: fighters[0].position.x + 500,
            z: fighters[0].position.z,
        };
        let damage = arena_sim::spells::class_kit(Class::TestMelee)
            .auto_attack
            .unwrap()
            .damage;
        fighters[1].health = damage;
        fighters[0].engaged = Some(arena_sim::arena::Engaged {
            actor: 1,
            chosen: true,
        });
        let walk = ActorInput {
            movement: Some(Axes { x: 0, z: -1000 }),
            ..ActorInput::default()
        };
        // It faces its enemy, east of it (ADR 0167).
        fighters[0].facing = 0xC000;
        // The server's own arena swings and wins on the first tick.
        let mut server = Arena::restore(layout.clone(), 0, fighters.clone(), None).unwrap();
        step(&mut server, 0, walk);
        assert!(server.result().is_some());
        // The prediction does not.
        let mut predictor = Predictor::default();
        predictor.reconcile(&layout, 0, fighters.clone(), None, 0, 0);
        for seq in 1..=3 {
            predictor.apply(seq, walk);
        }
        let predicted = predictor.predicted().unwrap();
        assert_eq!(
            predicted.position.z,
            fighters[0].position.z - 3 * arena_sim::arena::MOVE_PER_TICK
        );
        assert_eq!(predicted.swing_remaining, 0, "no swing replayed");
    }
}

#[cfg(test)]
mod pacing_tests {
    use super::*;

    #[test]
    fn pacing_follows_the_lowest_queue_of_the_last_second() {
        let mut pacer = Pacer::default();
        assert_eq!(pacer.factor(), 1.0);
        // Clumped arrivals: the queue swings 0..4. It ran dry, so speed up,
        // even though the average looks generous.
        for queued in [3, 2, 1, 0, 4, 3, 2, 1, 0, 4] {
            pacer.observe(queued);
        }
        assert!(pacer.average().unwrap() > 1.0);
        assert_eq!(pacer.minimum(), Some(0));
        assert_eq!(pacer.factor(), 1.0 - MAX_PACE);
        // A swing of 1..5 keeps one in hand: steady.
        for queued in (0..PACE_WINDOW).map(|i| 1 + (i % 5) as u8) {
            pacer.observe(queued);
        }
        assert_eq!(pacer.factor(), 1.0);
        // Never below 3: two to spare, so slow down.
        for _ in 0..PACE_WINDOW {
            pacer.observe(3);
        }
        assert_eq!(pacer.factor(), 1.0 + MAX_PACE);
        pacer.reset();
        assert_eq!(pacer.minimum(), None);
    }
}

#[cfg(test)]
mod tick_rate_tests {
    use super::*;

    /// Snapshot arrival times for a server whose clock runs `skew` slow
    /// against ours: tick `n` reaches us at `n × local_per_tick + delay(n)`.
    fn feed(
        rate: &mut TickRate,
        ticks: std::ops::Range<u64>,
        skew: f64,
        delay: impl Fn(u64) -> f64,
    ) {
        let local_per_tick = (1.0 + skew) / NOMINAL_TICK_RATE;
        for tick in ticks {
            let jitter = [0.004, 0.0, 0.009, 0.002][tick as usize % 4];
            rate.observe(tick as f64 * local_per_tick + jitter + delay(tick), tick);
        }
    }

    #[test]
    fn the_server_rate_is_measured_on_the_local_clock() {
        let mut rate = TickRate::default();
        assert_eq!(rate.rate(), NOMINAL_TICK_RATE);
        // A server whose clock runs 9% slow (its 30 Hz arrives as about 27.5
        // per local second), with arrival jitter.
        feed(&mut rate, 0..90, 0.09, |_| 0.0);
        let truth = NOMINAL_TICK_RATE / 1.09;
        assert!((rate.rate() - truth).abs() < 0.1, "{}", rate.rate());
        feed(&mut rate, 90..600, 0.09, |_| 0.0);
        assert!((rate.rate() - truth).abs() < 0.02, "{}", rate.rate());
    }

    #[test]
    fn a_backlog_after_a_background_tab_is_not_mistaken_for_a_slow_server() {
        let mut rate = TickRate::default();
        let truth = NOMINAL_TICK_RATE / 1.09;
        feed(&mut rate, 0..300, 0.09, |_| 0.0);
        // Hidden for ten seconds, then the backlog trickles in: snapshots
        // from the hidden stretch arrive late, the delay shrinking as the
        // stream catches up over the next six seconds.
        let hidden = 300..600;
        let catching_up = |tick: u64| {
            if hidden.contains(&tick) {
                // Delivered between 10 s and 16 s after the stall began.
                10.0 - (tick - 300) as f64 / NOMINAL_TICK_RATE + (tick - 300) as f64 * 0.02
            } else if tick < 800 {
                // Still behind while the queue drains.
                6.0 * (800 - tick) as f64 / 200.0
            } else {
                0.0
            }
        };
        let local_per_tick = 1.09 / NOMINAL_TICK_RATE;
        let mut worst: f64 = 0.0;
        for tick in 300..1200u64 {
            rate.observe(tick as f64 * local_per_tick + catching_up(tick), tick);
            worst = worst.max((rate.rate() - truth).abs());
        }
        assert!(worst < 0.3, "the estimate wandered by {worst}");
    }

    #[test]
    fn a_backlog_received_in_one_frame_is_not_timing_evidence() {
        let truth = NOMINAL_TICK_RATE / 1.09;
        let local_per_tick = 1.09 / NOMINAL_TICK_RATE;
        let mut rate = TickRate::default();
        // A page that loaded three seconds into the match: its first frame
        // receives 90 queued snapshots at once.
        rate.observe_frame(3.0 * 1.09, 0..90);
        assert_eq!(rate.measured(), None);
        // Then one snapshot per frame or so: a first estimate after about a
        // second, and it is right.
        for tick in 90..150u64 {
            rate.observe_frame(tick as f64 * local_per_tick, [tick]);
        }
        let first = rate.measured().expect("an estimate after two seconds");
        assert!((first - truth).abs() < 0.3, "{first}");
        // Two in a frame still count, through the newer.
        rate.observe_frame(150.0 * local_per_tick + 0.034, [150, 151]);
        assert!((rate.rate() - truth).abs() < 0.3);
        // Fed one by one, the same backlog reads as an impossibly fast server.
        let mut naive = TickRate::default();
        for tick in 0..90 {
            naive.observe(3.0 * 1.09, tick);
        }
        for tick in 90..150u64 {
            naive.observe(tick as f64 * local_per_tick, tick);
        }
        assert!(naive.rate() > truth + 2.0, "{}", naive.rate());
    }

    #[test]
    fn estimates_stay_near_nominal_survive_rewinds_and_reset() {
        let mut rate = TickRate::default();
        // An absurdly fast clock is clamped.
        feed(&mut rate, 0..300, -0.5, |_| 0.0);
        assert_eq!(rate.rate(), NOMINAL_TICK_RATE * (1.0 + MAX_SKEW));
        // A rewind (new round) keeps the last estimate while relearning.
        let mut rate = TickRate::default();
        feed(&mut rate, 0..300, 0.09, |_| 0.0);
        let before = rate.rate();
        rate.observe(100.0, 3);
        assert_eq!(rate.rate(), before);
        rate.reset();
        assert_eq!(rate.measured(), None);
        assert_eq!(rate.rate(), NOMINAL_TICK_RATE);
    }
}

#[cfg(test)]
mod interp_delay_tests {
    use super::*;

    #[test]
    fn clean_link_relaxes_smoothly_to_minimum_delay() {
        let mut interp = InterpDelay::default();
        assert_eq!(interp.delay_ticks(), DEFAULT_INTERP_DELAY_TICKS);
        // First 14 clean frames keep the safe default while gathering baseline.
        for tick in 1..=14u64 {
            interp.observe_frame(tick as f64 / NOMINAL_TICK_RATE, [tick], NOMINAL_TICK_RATE);
        }
        assert_eq!(interp.delay_ticks(), DEFAULT_INTERP_DELAY_TICKS);
        // After ~3 seconds of steady 30 Hz arrivals, delay settles to MIN_INTERP_DELAY_TICKS.
        for tick in 15..=120u64 {
            interp.observe_frame(tick as f64 / NOMINAL_TICK_RATE, [tick], NOMINAL_TICK_RATE);
        }
        assert!(
            (interp.delay_ticks() - MIN_INTERP_DELAY_TICKS).abs() < 1e-6,
            "got {}",
            interp.delay_ticks()
        );
    }

    #[test]
    fn jitter_clumping_and_underruns_expand_delay_within_bounds() {
        let mut interp = InterpDelay::default();
        // Settle on a clean link first.
        for tick in 1..=120u64 {
            interp.observe_frame(tick as f64 / NOMINAL_TICK_RATE, [tick], NOMINAL_TICK_RATE);
        }
        assert!((interp.delay_ticks() - MIN_INTERP_DELAY_TICKS).abs() < 1e-6);

        // Introduce 40 ms clumping / jitter bursts: delay expands rapidly above 2.3 ticks.
        for tick in 121..=150u64 {
            let jitter_s = if tick % 2 == 0 { 0.040 } else { 0.0 };
            interp.observe_frame(
                tick as f64 / NOMINAL_TICK_RATE + jitter_s,
                [tick],
                NOMINAL_TICK_RATE,
            );
        }
        assert!(
            interp.delay_ticks() > 2.3 && interp.delay_ticks() <= MAX_INTERP_DELAY_TICKS,
            "expected expanded delay, got {}",
            interp.delay_ticks()
        );

        // Repeated underruns on the SAME newest_tick only bump once (framerate-independent).
        let before = interp.delay_ticks();
        for _ in 0..10 {
            interp.observe_underrun(150);
        }
        assert!(
            (interp.delay_ticks() - (before + INTERP_UNDERRUN_STEP).min(MAX_INTERP_DELAY_TICKS))
                .abs()
                < 1e-6
        );

        // Subsequent severe stalls clamp at MAX_INTERP_DELAY_TICKS.
        for tick in 151..=170u64 {
            interp.observe_underrun(tick);
        }
        assert_eq!(interp.delay_ticks(), MAX_INTERP_DELAY_TICKS);
    }

    #[test]
    fn backlog_bursts_rewinds_and_skewed_clocks_are_handled_cleanly() {
        let mut interp = InterpDelay::default();
        // Startup backlog of 30 snapshots in one frame does not distort delay.
        interp.observe_frame(1.0, 1..=30, NOMINAL_TICK_RATE);
        assert_eq!(interp.delay_ticks(), DEFAULT_INTERP_DELAY_TICKS);

        // Server running 9% slow: once TickRate supplies the true rate, offset spread
        // is zero and delay relaxes cleanly to MIN_INTERP_DELAY_TICKS.
        let true_rate = NOMINAL_TICK_RATE / 1.09;
        let local_per_tick = 1.09 / NOMINAL_TICK_RATE;
        for tick in 31..=150u64 {
            interp.observe_frame(tick as f64 * local_per_tick, [tick], true_rate);
        }
        assert!(
            (interp.delay_ticks() - MIN_INTERP_DELAY_TICKS).abs() < 1e-6,
            "got {}",
            interp.delay_ticks()
        );

        // Non-finite or subnormal-overflow inputs and waiting-tick underruns are ignored safely.
        interp.observe_frame(f64::NAN, [151], true_rate);
        interp.observe_frame(10.0, [151], 0.0);
        interp.observe_frame(10.0, [152], f64::MIN_POSITIVE);
        let before_wait_underrun = interp.delay_ticks();
        interp.observe_underrun(0);
        assert_eq!(interp.delay_ticks(), before_wait_underrun);
        assert!(interp.delay_ticks().is_finite());

        // Rewind (new round) keeps the current delay while rebuilding its sample window.
        let held = interp.delay_ticks();
        interp.observe_frame(20.0, [1], true_rate);
        assert_eq!(interp.delay_ticks(), held);

        interp.reset();
        assert_eq!(interp.delay_ticks(), DEFAULT_INTERP_DELAY_TICKS);
    }
}
