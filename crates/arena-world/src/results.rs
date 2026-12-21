//! Match results ([ADR 0087](../../../docs/decisions/0087-arena-progression-ranked-and-hub-services.md),
//! slice 1 of `planning/PROGRESSION-PLAN.md`): what a world server reports
//! about a finished match, and what the front door records of it.
//!
//! A world server keeps a [`MatchReport`] for every match played out to a
//! result and returns it from `GET /matches/{id}`, signed with the ticket
//! key ([`RESULT_LABEL`]). The door already asks that for every match it
//! seated. It checks the signature, then checks the report against the match
//! it issued ([`Issued::record`]) before keeping it: a report for a match it
//! did not issue, or whose seats do not match the tickets it signed, is
//! dropped. Guests play but keep nothing; their seats are kept only so
//! the accounts in the match see who they played.
//!
//! Everything here is pure: no sockets, clocks or databases (`store` holds
//! the database).

pub mod store;

use arena_protocol::{FighterScore, Handle};
use arena_sim::arena::RoundResult;
use serde::{Deserialize, Serialize};

use crate::matchmaker::Mode;
use crate::ticket::Holder;

/// Domain label of [`crate::ticket::TicketKey::sign`] tags over a
/// `GET /matches/{id}` body.
pub const RESULT_LABEL: &str = "match-result";
/// Header carrying that tag.
pub const RESULT_SIGNATURE: &str = "x-arena-signature";

/// `report`, from a `GET /matches/{id}` answer for match `id` whose body is
/// `body`, if the world server signed that body (`tag`, from
/// [`RESULT_SIGNATURE`]) with the ticket key and the report is for `id`.
pub fn verified(
    key: &crate::ticket::TicketKey,
    id: u64,
    body: &[u8],
    tag: Option<&str>,
    report: Option<MatchReport>,
) -> Option<MatchReport> {
    let signed = tag.is_some_and(|tag| key.verify_signed(RESULT_LABEL, body, tag));
    report.filter(|report| signed && report.match_id == id)
}

/// How a match ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Outcome {
    /// Every member of the other team was defeated.
    Won { team: u8 },
    /// Both teams fell on the same tick.
    Draw,
    /// The round clock ran out with both teams standing.
    TimeLimit,
}

impl Outcome {
    pub fn of(result: RoundResult) -> Self {
        match result {
            RoundResult::Won { team } => Self::Won { team: team as u8 },
            RoundResult::Draw => Self::Draw,
            RoundResult::TimeLimitDraw => Self::TimeLimit,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Won { team: 0 } => "team_a",
            Self::Won { .. } => "team_b",
            Self::Draw => "draw",
            Self::TimeLimit => "time_limit",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "team_a" => Self::Won { team: 0 },
            "team_b" => Self::Won { team: 1 },
            "draw" => Self::Draw,
            "time_limit" => Self::TimeLimit,
            _ => return None,
        })
    }

    /// What it meant for a player on `team`.
    pub fn for_team(self, team: u8) -> Standing {
        match self {
            Self::Won { team: winner } if winner == team => Standing::Won,
            Self::Won { .. } => Standing::Lost,
            Self::Draw | Self::TimeLimit => Standing::Draw,
        }
    }
}

/// One player's result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    Won,
    Lost,
    Draw,
}

impl Standing {
    pub fn id(self) -> &'static str {
        match self {
            Self::Won => "won",
            Self::Lost => "lost",
            Self::Draw => "draw",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "won" => Self::Won,
            "lost" => Self::Lost,
            "draw" => Self::Draw,
            _ => return None,
        })
    }
}

/// One seat of a finished match, as the world server saw it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatReport {
    /// The ticket's player id (`0` when no ticket ever joined the seat).
    pub player: u64,
    /// The signed account on that ticket; `None` for guests.
    pub account: Option<u64>,
    /// Joined at least once.
    pub joined: bool,
    /// Still connected when the match ended.
    pub connected: bool,
    pub score: FighterScore,
}

/// A match played out to a result, in seat (actor) order. Seat `i` is on
/// team `i % 2`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchReport {
    pub match_id: u64,
    pub outcome: Outcome,
    /// Rule ticks the round ran, its preparation phase not counted
    /// (ADR 0119).
    pub ticks: u64,
    pub seats: Vec<SeatReport>,
}

/// How the door made a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Formed by a queue.
    Queue,
    /// An accepted hub challenge (ADR 0060).
    Challenge,
    /// A custom lobby's match.
    Custom,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Self::Queue => "queue",
            Self::Challenge => "challenge",
            Self::Custom => "custom",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "queue" => Self::Queue,
            "challenge" => Self::Challenge,
            "custom" => Self::Custom,
            _ => return None,
        })
    }
}

/// A match the door issued tickets for, kept until its result arrives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issued {
    pub kind: Kind,
    pub mode: Mode,
    /// From a ranked queue (ADR 0089).
    pub ranked: bool,
    /// Who each seat's ticket was for, in seat order.
    pub seats: Vec<Holder>,
}

/// Why a report was not recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The report's seats are not the issued match's seats.
    Seats,
    /// No account played in it: nothing to keep.
    NoAccounts,
}

impl Issued {
    /// The match to keep from `report`, checked against what was issued,
    /// ending at Unix second `ended`.
    pub fn record(&self, report: &MatchReport, ended: u64) -> Result<Recorded, Refusal> {
        if report.seats.len() != self.seats.len() || self.seats.len() != self.mode.players() {
            return Err(Refusal::Seats);
        }
        // A seat that joined carries the signed account of the ticket it
        // joined with, which the door issued for this seat.
        let agrees = report
            .seats
            .iter()
            .zip(&self.seats)
            .all(|(seat, holder)| !seat.joined || seat.account == holder.account);
        if !agrees {
            return Err(Refusal::Seats);
        }
        if self.seats.iter().all(|holder| holder.account.is_none()) {
            return Err(Refusal::NoAccounts);
        }
        let players = report
            .seats
            .iter()
            .zip(&self.seats)
            .enumerate()
            .map(|(seat, (seen, holder))| {
                let team = (seat % 2) as u8;
                Player {
                    seat: seat as u8,
                    team,
                    account: holder.account,
                    handle: holder.handle,
                    standing: report.outcome.for_team(team),
                    // Never joined, or gone before the end.
                    left: !seen.joined || !seen.connected,
                    joined: seen.joined,
                    score: seen.score,
                }
            })
            .collect();
        Ok(Recorded {
            match_id: report.match_id,
            kind: self.kind,
            mode: self.mode,
            ranked: self.ranked,
            outcome: report.outcome,
            ticks: report.ticks,
            ended,
            players,
        })
    }
}

/// One player of a recorded match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    pub seat: u8,
    pub team: u8,
    /// `None` for guests.
    pub account: Option<u64>,
    /// The handle the ticket showed.
    pub handle: Option<Handle>,
    pub standing: Standing,
    /// Never joined, or not connected when the match ended.
    pub left: bool,
    /// Whether anyone took the seat.
    pub joined: bool,
    pub score: FighterScore,
}

/// A finished match as the door keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    pub match_id: u64,
    pub kind: Kind,
    pub mode: Mode,
    pub ranked: bool,
    pub outcome: Outcome,
    pub ticks: u64,
    /// Unix seconds.
    pub ended: u64,
    pub players: Vec<Player>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holder(account: Option<u64>, name: &str, number: u16) -> Holder {
        Holder {
            account,
            handle: Handle::new(name, number),
            admin: false,
            class: None,
            stats: None,
            cosmetics: Default::default(),
        }
    }

    fn seat(account: Option<u64>, damage: u32) -> SeatReport {
        SeatReport {
            player: 1,
            account,
            joined: true,
            connected: true,
            score: FighterScore {
                damage_done: damage,
                ..FighterScore::default()
            },
        }
    }

    fn duel() -> Issued {
        Issued {
            kind: Kind::Queue,
            mode: Mode::Duel,
            ranked: false,
            seats: vec![holder(Some(7), "Ash", 1234), holder(None, "Guest", 42)],
        }
    }

    #[test]
    fn a_report_is_recorded_with_each_players_standing() {
        let report = MatchReport {
            match_id: 9,
            outcome: Outcome::Won { team: 1 },
            ticks: 900,
            seats: vec![seat(Some(7), 120), seat(None, 300)],
        };
        let recorded = duel().record(&report, 1_000).unwrap();
        assert_eq!(recorded.match_id, 9);
        assert_eq!(recorded.ended, 1_000);
        let [me, them] = &recorded.players[..] else {
            panic!("two players");
        };
        assert_eq!(
            (me.team, me.standing, me.account),
            (0, Standing::Lost, Some(7))
        );
        assert_eq!(
            (them.team, them.standing, them.account),
            (1, Standing::Won, None)
        );
        assert_eq!(me.score.damage_done, 120);
        assert_eq!(me.handle, Handle::new("Ash", 1234));
        assert!(!me.left);
    }

    #[test]
    fn a_report_whose_seats_differ_from_the_tickets_is_refused() {
        let mut report = MatchReport {
            match_id: 9,
            outcome: Outcome::Draw,
            ticks: 10,
            seats: vec![seat(Some(8), 0), seat(None, 0)],
        };
        assert_eq!(duel().record(&report, 0), Err(Refusal::Seats));
        report.seats.pop();
        assert_eq!(duel().record(&report, 0), Err(Refusal::Seats));
    }

    #[test]
    fn a_seat_that_never_joined_has_left_and_guests_alone_keep_nothing() {
        let mut absent = seat(None, 0);
        absent.joined = false;
        let report = MatchReport {
            match_id: 3,
            outcome: Outcome::Won { team: 0 },
            ticks: 10,
            seats: vec![seat(Some(7), 0), absent],
        };
        let recorded = duel().record(&report, 0).unwrap();
        assert!(recorded.players[1].left);
        let guests = Issued {
            seats: vec![holder(None, "Alder", 1), holder(None, "Birch", 2)],
            ..duel()
        };
        let report = MatchReport {
            seats: vec![seat(None, 0), seat(None, 0)],
            ..report
        };
        assert_eq!(guests.record(&report, 0), Err(Refusal::NoAccounts));
    }

    #[test]
    fn only_a_result_signed_with_the_ticket_key_for_its_match_counts() {
        let key = crate::ticket::TicketKey::random();
        let report = MatchReport {
            match_id: 4,
            outcome: Outcome::Draw,
            ticks: 1,
            seats: Vec::new(),
        };
        let body = br#"{"state":"ended"}"#;
        let tag = key.sign(RESULT_LABEL, body);
        let check = |key: &crate::ticket::TicketKey, id, body: &[u8], tag: Option<&str>| {
            verified(key, id, body, tag, Some(report.clone()))
        };
        assert_eq!(check(&key, 4, body, Some(&tag)), Some(report.clone()));
        assert_eq!(check(&key, 4, body, None), None, "unsigned");
        assert_eq!(check(&key, 4, b"{}", Some(&tag)), None, "another body");
        let other = crate::ticket::TicketKey::random();
        assert_eq!(check(&other, 4, body, Some(&tag)), None, "another key");
        let directory = key.sign(crate::worlds::DIRECTORY_LABEL, body);
        assert_eq!(
            check(&key, 4, body, Some(&directory)),
            None,
            "another label"
        );
        assert_eq!(check(&key, 5, body, Some(&tag)), None, "another match");
    }

    #[test]
    fn outcomes_and_standings_round_trip_their_ids() {
        for outcome in [
            Outcome::Won { team: 0 },
            Outcome::Won { team: 1 },
            Outcome::Draw,
            Outcome::TimeLimit,
        ] {
            assert_eq!(Outcome::from_id(outcome.id()), Some(outcome));
        }
        for standing in [Standing::Won, Standing::Lost, Standing::Draw] {
            assert_eq!(Standing::from_id(standing.id()), Some(standing));
        }
        for kind in [Kind::Queue, Kind::Challenge, Kind::Custom] {
            assert_eq!(Kind::from_id(kind.id()), Some(kind));
        }
        assert_eq!(Outcome::Draw.for_team(0), Standing::Draw);
        assert_eq!(Outcome::TimeLimit.for_team(1), Standing::Draw);
    }
}
