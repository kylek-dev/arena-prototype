//! The balance batch's summaries and reports (plan slice 4.2,
//! docs/BALANCE.md): per class across every opponent, a class-by-class win
//! matrix per team size, and the batch as Markdown or CSV to keep. Built
//! from [`crate::balance::Matchup`]s only, so a report is as deterministic
//! as the batch: no clock, no thread count, no paths but those given.
//! Information for the user, never judged.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use arena_sim::TICKS_PER_SECOND;
use arena_sim::classes::Class;

use crate::balance::{BalanceConfig, Detail, Matchup};

/// Wins, losses and draws (time-limit and mutual), from one side's view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub wins: u64,
    pub losses: u64,
    pub draws: u64,
}

impl Record {
    pub const fn matches(&self) -> u64 {
        self.wins + self.losses + self.draws
    }

    /// Wins over matches, 0 when none.
    pub fn win_rate(&self) -> f64 {
        ratio(self.wins as f64, self.matches() as f64)
    }

    /// Draws over matches, 0 when none.
    pub fn draw_rate(&self) -> f64 {
        ratio(self.draws as f64, self.matches() as f64)
    }

    /// `W-L-D`.
    pub fn text(&self) -> String {
        format!("{}-{}-{}", self.wins, self.losses, self.draws)
    }

    fn add(&mut self, other: Self) {
        self.wins += other.wins;
        self.losses += other.losses;
        self.draws += other.draws;
    }
}

/// One class at one team size against every other class it met (mirrors
/// apart, in [`ClassSummary::mirror`]), summed over those matches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClassSummary {
    pub class: String,
    pub team_size: usize,
    /// Against other classes.
    pub record: Record,
    /// Those matches' lengths, summed.
    pub ticks: u64,
    /// The class's damage to enemies and its healing, summed (summons
    /// count for their owner).
    pub damage: u64,
    pub healing: u64,
    /// Ticks enemy players spent under its control and its players under
    /// the enemy's: hard (stun, incapacitate, fear) and other (silence,
    /// root, disarm).
    pub hard_dealt: u64,
    pub hard_taken: u64,
    pub other_dealt: u64,
    pub other_taken: u64,
    /// The mirror: side 0's wins, side 1's (as losses) and the draws.
    pub mirror: Record,
}

impl ClassSummary {
    /// The mean match length, seconds.
    pub fn mean_seconds(&self) -> f64 {
        seconds(ratio(self.ticks as f64, self.record.matches() as f64))
    }

    /// Damage per player per second over whole matches.
    pub fn dps(&self) -> f64 {
        ratio(self.damage as f64, self.player_seconds())
    }

    /// Healing per player per second over whole matches.
    pub fn hps(&self) -> f64 {
        ratio(self.healing as f64, self.player_seconds())
    }

    /// Seconds a player spent under control a match.
    pub fn per_player_match(&self, ticks: u64) -> f64 {
        ratio(
            seconds(ticks as f64),
            (self.record.matches() * self.team_size as u64) as f64,
        )
    }

    fn player_seconds(&self) -> f64 {
        seconds((self.ticks * self.team_size as u64) as f64)
    }
}

/// Roster order, then by id for anything unknown.
fn class_order(id: &str) -> (u8, String) {
    (
        Class::from_id(id).map_or(u8::MAX, Class::index),
        id.to_owned(),
    )
}

type Summaries = BTreeMap<(usize, (u8, String)), ClassSummary>;

/// The summary of `m`'s class on `team`, new if unseen.
fn entry<'a>(by: &'a mut Summaries, m: &Matchup, team: usize) -> &'a mut ClassSummary {
    by.entry((m.team_size, class_order(&m.classes[team])))
        .or_insert_with(|| ClassSummary {
            class: m.classes[team].clone(),
            team_size: m.team_size,
            ..ClassSummary::default()
        })
}

/// Every class at every team size of `matchups`, by team size then roster
/// order.
pub fn class_summaries(matchups: &[Matchup]) -> Vec<ClassSummary> {
    let mut by = Summaries::new();
    for m in matchups {
        if m.classes[0] == m.classes[1] {
            entry(&mut by, m, 0).mirror.add(Record {
                wins: m.sides[0].wins,
                losses: m.sides[1].wins,
                draws: m.draws,
            });
            continue;
        }
        for team in 0..2 {
            let (own, enemy) = (&m.sides[team], &m.sides[1 - team]);
            let summary = entry(&mut by, m, team);
            summary.record.add(Record {
                wins: own.wins,
                losses: enemy.wins,
                draws: m.draws,
            });
            summary.ticks += m.ticks;
            summary.damage += own.damage;
            summary.healing += own.healing;
            summary.hard_dealt += enemy.control_ticks(true);
            summary.hard_taken += own.control_ticks(true);
            summary.other_dealt += enemy.control_ticks(false);
            summary.other_taken += own.control_ticks(false);
        }
    }
    by.into_values().collect()
}

/// A class-by-class win matrix at one team size: each row class's record
/// against each column class (the diagonal is the mirror, side 0's view).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Matrix {
    pub team_size: usize,
    /// Roster order.
    pub classes: Vec<String>,
    pub cells: BTreeMap<(String, String), Record>,
}

impl Matrix {
    pub fn cell(&self, row: &str, column: &str) -> Option<Record> {
        self.cells
            .get(&(row.to_owned(), column.to_owned()))
            .copied()
    }
}

/// The win matrix of `matchups` at `team_size`.
pub fn win_matrix(matchups: &[Matchup], team_size: usize) -> Matrix {
    let mut matrix = Matrix {
        team_size,
        ..Matrix::default()
    };
    for m in matchups.iter().filter(|m| m.team_size == team_size) {
        let [a, b] = &m.classes;
        let record = Record {
            wins: m.sides[0].wins,
            losses: m.sides[1].wins,
            draws: m.draws,
        };
        matrix
            .cells
            .entry((a.clone(), b.clone()))
            .or_default()
            .add(record);
        if a != b {
            matrix
                .cells
                .entry((b.clone(), a.clone()))
                .or_default()
                .add(Record {
                    wins: record.losses,
                    losses: record.wins,
                    draws: record.draws,
                });
        }
        for class in [a, b] {
            if !matrix.classes.contains(class) {
                matrix.classes.push(class.clone());
            }
        }
    }
    matrix.classes.sort_by_key(|id| class_order(id));
    matrix
}

/// Side 0 against side 1 at `team_size`, summed over every matchup
/// (wins as side 0's, losses as side 1's): cross-class matches, then
/// mirrors. A rules or map bias between the sides shows here.
pub fn side_records(matchups: &[Matchup], team_size: usize) -> [Record; 2] {
    let mut records = [Record::default(); 2];
    for m in matchups.iter().filter(|m| m.team_size == team_size) {
        records[usize::from(m.classes[0] == m.classes[1])].add(Record {
            wins: m.sides[0].wins,
            losses: m.sides[1].wins,
            draws: m.draws,
        });
    }
    records
}

/// Side 0's share of the decided matches of `record`, `-` when none.
fn side_0_share(record: &Record) -> String {
    let decided = record.wins + record.losses;
    if decided == 0 {
        "-".to_owned()
    } else {
        percent(record.wins as f64 / decided as f64)
    }
}

/// The sides table: per format, side 0's W-L-D against side 1 and its
/// share of the decided matches, cross-class and in mirrors.
pub fn side_table(matchups: &[Matchup], team_sizes: &[usize]) -> String {
    let rows: Vec<Vec<String>> = team_sizes
        .iter()
        .map(|&size| {
            let [cross, mirror] = side_records(matchups, size);
            vec![
                format!("{size}v{size}"),
                cross.text(),
                side_0_share(&cross),
                mirror.text(),
                side_0_share(&mirror),
            ]
        })
        .collect();
    table(
        &[
            "format",
            "cross-class side 0-side 1-draws",
            "side 0 of decided",
            "mirrors side 0-side 1-draws",
            "side 0 of decided",
        ],
        &rows,
    )
}

/// A Markdown table, cells padded so it also reads as plain text; the
/// first column left-aligned, the rest right.
pub fn table(headers: &[&str], rows: &[Vec<String>]) -> String {
    let mut widths: Vec<usize> = headers.iter().map(|h| h.chars().count().max(3)).collect();
    for row in rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    let line = |cells: &[String]| {
        let padded: Vec<String> = cells
            .iter()
            .zip(&widths)
            .enumerate()
            .map(|(column, (cell, &width))| {
                if column == 0 {
                    format!("{cell:<width$}")
                } else {
                    format!("{cell:>width$}")
                }
            })
            .collect();
        format!("| {} |\n", padded.join(" | "))
    };
    let mut out = line(&headers.iter().map(|h| (*h).to_owned()).collect::<Vec<_>>());
    let rule: Vec<String> = widths
        .iter()
        .enumerate()
        .map(|(column, &width)| {
            if column == 0 {
                "-".repeat(width)
            } else {
                format!("{}:", "-".repeat(width - 1))
            }
        })
        .collect();
    out.push_str(&format!("| {} |\n", rule.join(" | ")));
    for row in rows {
        out.push_str(&line(row));
    }
    out
}

fn percent(rate: f64) -> String {
    format!("{:.0}%", rate * 100.0)
}

/// The per-class table at `team_size`.
pub fn class_table(summaries: &[ClassSummary], team_size: usize) -> String {
    let rows: Vec<Vec<String>> = summaries
        .iter()
        .filter(|s| s.team_size == team_size)
        .map(|s| {
            vec![
                s.class.clone(),
                s.record.matches().to_string(),
                s.record.text(),
                percent(s.record.win_rate()),
                percent(s.record.draw_rate()),
                format!("{:.1}", s.mean_seconds()),
                format!("{:.0}", s.dps()),
                format!("{:.0}", s.hps()),
                format!("{:.1}", s.per_player_match(s.hard_dealt)),
                format!("{:.1}", s.per_player_match(s.hard_taken)),
                format!("{:.1}", s.per_player_match(s.other_dealt)),
                format!("{:.1}", s.per_player_match(s.other_taken)),
                if s.mirror.matches() == 0 {
                    "-".to_owned()
                } else {
                    s.mirror.text()
                },
            ]
        })
        .collect();
    table(
        &[
            "class",
            "games",
            "W-L-D",
            "win",
            "draw",
            "len s",
            "DPS",
            "HPS",
            "hard cc dealt s",
            "hard cc taken s",
            "other cc dealt s",
            "other cc taken s",
            "mirror W-L-D",
        ],
        &rows,
    )
}

/// The win matrix as a table: `W-L-D (win%)` from the row's view.
pub fn matrix_table(matrix: &Matrix) -> String {
    let mut headers = vec!["row vs column"];
    headers.extend(matrix.classes.iter().map(String::as_str));
    let rows: Vec<Vec<String>> = matrix
        .classes
        .iter()
        .map(|row| {
            let mut cells = vec![row.clone()];
            cells.extend(matrix.classes.iter().map(|column| {
                matrix.cell(row, column).map_or_else(
                    || "-".to_owned(),
                    |record| {
                        if row == column {
                            format!("{} (mirror)", record.text())
                        } else {
                            format!("{} ({})", record.text(), percent(record.win_rate()))
                        }
                    },
                )
            }));
            cells
        })
        .collect();
    table(&headers, &rows)
}

/// Every matchup as a table (the text summary's columns).
pub fn matchup_table(matchups: &[Matchup]) -> String {
    let rows: Vec<Vec<String>> = matchups
        .iter()
        .map(|m| {
            let kill = |team| {
                m.first_kill_seconds(team)
                    .map_or_else(|| "-".to_owned(), |s| format!("{s:.1}"))
            };
            vec![
                format!("{} vs {}", m.classes[0], m.classes[1]),
                m.format(),
                m.matches.to_string(),
                format!("{}-{}", m.sides[0].wins, m.sides[1].wins),
                m.draws.to_string(),
                format!("{:.1}", m.mean_seconds()),
                kill(0),
                kill(1),
                format!("{:.0}", m.dps(0)),
                format!("{:.0}", m.dps(1)),
                format!("{:.0}", m.hps(0)),
                format!("{:.0}", m.hps(1)),
            ]
        })
        .collect();
    table(
        &[
            "matchup (A vs B)",
            "fmt",
            "games",
            "A-B",
            "draws",
            "len s",
            "A kill s",
            "B kill s",
            "A DPS",
            "B DPS",
            "A HPS",
            "B HPS",
        ],
        &rows,
    )
}

/// The per-class tables and win matrices, each format in turn: what the
/// text output prints after the matchup summary.
pub fn class_report(matchups: &[Matchup], team_sizes: &[usize]) -> String {
    let summaries = class_summaries(matchups);
    let mut out = String::new();
    let _ = writeln!(out, "\nSides (side 0 against side 1):");
    out.push_str(&side_table(matchups, team_sizes));
    for &size in team_sizes {
        let _ = writeln!(out, "\nPer class, {size}v{size} (against other classes):");
        out.push_str(&class_table(&summaries, size));
        let _ = writeln!(
            out,
            "\nWin matrix, {size}v{size} (row's W-L-D against column):"
        );
        out.push_str(&matrix_table(&win_matrix(matchups, size)));
    }
    out
}

/// Compact seeds: `1-8`, `1-3, 9`.
pub fn seed_text(seeds: &[u64]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut index = 0;
    while index < seeds.len() {
        let start = seeds[index];
        let mut end = index;
        while end + 1 < seeds.len() && seeds[end + 1] == seeds[end] + 1 {
            end += 1;
        }
        parts.push(if end == index {
            start.to_string()
        } else {
            format!("{start}-{}", seeds[end])
        });
        index = end + 1;
    }
    parts.join(", ")
}

/// The batch as a Markdown report to keep: its data version, command and
/// settings, the per-class tables and win matrices, every matchup and,
/// with `detail`, each side's detail. The same batch writes the same
/// bytes.
pub fn markdown(
    config: &BalanceConfig,
    data_version: &str,
    command: &str,
    matchups: &[Matchup],
    detail: bool,
) -> String {
    let summaries = class_summaries(matchups);
    let mut classes: Vec<String> = summaries.iter().map(|s| s.class.clone()).collect();
    classes.sort_by_key(|id| class_order(id));
    classes.dedup();
    let mut out = String::new();
    let _ = writeln!(out, "# Balance batch\n");
    let _ = writeln!(out, "- Combat data: `{data_version}`");
    let _ = writeln!(out, "- Command: `{command}`");
    let _ = writeln!(out, "- Classes: {}", classes.join(", "));
    let _ = writeln!(
        out,
        "- Formats: {}; seeds {}; {} matches a seed; round limit {} s; Colosseum",
        config
            .team_sizes
            .iter()
            .map(|size| format!("{size}v{size}"))
            .collect::<Vec<_>>()
            .join(", "),
        seed_text(&config.seeds),
        config.matches,
        config.round_ticks / TICKS_PER_SECOND
    );
    if config.stats != [arena_sim::stats::StatPoints::NONE; 2] {
        let _ = writeln!(
            out,
            "- Stat points (cast speed/crit/defense/Ruin), side 0 and side 1: {}",
            crate::balance::stats_text(config.stats)
        );
    }
    let _ = writeln!(
        out,
        "- {} matchups, {} matches",
        matchups.len(),
        matchups.iter().map(|m| m.matches).sum::<u64>()
    );
    let _ = writeln!(
        out,
        "\nRates are per player over whole matches; control is seconds a player spent \
         under it a match, overlapping controls counted once (hard: stun, incapacitate, \
         fear; other: silence, root, disarm); draws are time-limit and mutual. Per-class \
         rows count matches against other classes only, from whichever sides they played; \
         the mirror is side 0's W-L-D. Win and draw percentages count every match, draws \
         included (wins / W+L+D); the sides table's share counts decided matches only \
         (side 0 wins / side 0 + side 1 wins). See docs/BALANCE.md."
    );
    let _ = writeln!(
        out,
        "\n## Sides\n\nSide 0's W-L-D against side 1 over every matchup, and its share \
         of the decided matches: a bias of the rules, the map or the bots between the \
         sides shows here (about 50% when there is none).\n"
    );
    out.push_str(&side_table(matchups, &config.team_sizes));
    for &size in &config.team_sizes {
        let _ = writeln!(out, "\n## Per class, {size}v{size}\n");
        out.push_str(&class_table(&summaries, size));
    }
    for &size in &config.team_sizes {
        let _ = writeln!(
            out,
            "\n## Win matrix, {size}v{size}\n\nThe row class's W-L-D (win % of all its matches, draws \
             included) against the column \
             class, over both sides where both were played (the default; `--one-side` \
             plays the earlier class as side 0 only); the diagonal is the mirror \
             (side 0's view).\n"
        );
        out.push_str(&matrix_table(&win_matrix(matchups, size)));
    }
    let _ = writeln!(out, "\n## Every matchup\n");
    out.push_str(&matchup_table(matchups));
    if detail {
        let _ = writeln!(out, "\n## Detail\n\n```text");
        for (index, matchup) in matchups.iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            let _ = write!(out, "{}", Detail(matchup));
        }
        out.push_str("```\n");
    }
    out
}

/// One CSV row per matchup: the raw numbers, for a spreadsheet.
pub fn csv(matchups: &[Matchup]) -> String {
    let mut out = String::from(
        "class_a,class_b,team_size,matches,wins_a,wins_b,draws,mean_seconds,\
         first_kill_a_s,first_kill_b_s,dps_a,dps_b,hps_a,hps_b,damage_a,damage_b,\
         healing_a,healing_b,hard_cc_taken_a_s,hard_cc_taken_b_s,other_cc_taken_a_s,\
         other_cc_taken_b_s\n",
    );
    for m in matchups {
        let kill = |team| {
            m.first_kill_seconds(team)
                .map_or_else(String::new, |s| format!("{s:.2}"))
        };
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{},{:.2},{},{},{:.1},{:.1},{:.1},{:.1},{},{},{},{},{:.2},{:.2},{:.2},{:.2}",
            m.classes[0],
            m.classes[1],
            m.team_size,
            m.matches,
            m.sides[0].wins,
            m.sides[1].wins,
            m.draws,
            m.mean_seconds(),
            kill(0),
            kill(1),
            m.dps(0),
            m.dps(1),
            m.hps(0),
            m.hps(1),
            m.sides[0].damage,
            m.sides[1].damage,
            m.sides[0].healing,
            m.sides[1].healing,
            m.controlled_seconds(0, true),
            m.controlled_seconds(1, true),
            m.controlled_seconds(0, false),
            m.controlled_seconds(1, false),
        );
    }
    out
}

fn seconds(ticks: f64) -> f64 {
    ticks / TICKS_PER_SECOND as f64
}

fn ratio(value: f64, by: f64) -> f64 {
    if by > 0.0 { value / by } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balance::Side;

    /// A matchup by hand: `wins` of each side, `draws`, 10 s matches.
    fn matchup(classes: [&str; 2], size: usize, wins: [u64; 2], draws: u64) -> Matchup {
        let matches = wins[0] + wins[1] + draws;
        let side = |team: usize| Side {
            wins: wins[team],
            damage: 1_000 * (team as u64 + 1) * matches,
            healing: 100 * matches,
            // Side 0 stunned 1 s a match, side 1 rooted 2 s.
            hard_controlled: if team == 0 {
                TICKS_PER_SECOND * matches
            } else {
                0
            },
            other_controlled: if team == 0 {
                0
            } else {
                2 * TICKS_PER_SECOND * matches
            },
            ..Side::default()
        };
        Matchup {
            classes: classes.map(str::to_owned),
            team_size: size,
            matches,
            draws,
            ticks: 10 * TICKS_PER_SECOND * matches,
            sides: [side(0), side(1)],
            state_hash: 0,
        }
    }

    fn batch() -> Vec<Matchup> {
        vec![
            matchup(["gladiator", "gladiator"], 1, [1, 1], 2),
            matchup(["gladiator", "nightblade"], 1, [3, 1], 0),
            matchup(["nightblade", "nightblade"], 1, [0, 0], 4),
            matchup(["gladiator", "nightblade"], 2, [0, 2], 2),
        ]
    }

    /// Each class sums its matches against other classes from its own
    /// side; mirrors stay apart; the control dealt is the enemy's taken.
    #[test]
    fn class_summaries_add_up_from_each_side() {
        let summaries = class_summaries(&batch());
        let keys: Vec<_> = summaries
            .iter()
            .map(|s| (s.class.as_str(), s.team_size))
            .collect();
        assert_eq!(
            keys,
            [
                ("gladiator", 1),
                ("nightblade", 1),
                ("gladiator", 2),
                ("nightblade", 2)
            ]
        );
        let [glad, night, glad2, night2] = &summaries[..] else {
            panic!("{summaries:?}")
        };
        assert_eq!(
            glad.record,
            Record {
                wins: 3,
                losses: 1,
                draws: 0
            }
        );
        assert_eq!(
            night.record,
            Record {
                wins: 1,
                losses: 3,
                draws: 0
            }
        );
        assert_eq!(
            glad.mirror,
            Record {
                wins: 1,
                losses: 1,
                draws: 2
            }
        );
        assert_eq!(
            night.mirror,
            Record {
                wins: 0,
                losses: 0,
                draws: 4
            }
        );
        assert_eq!(
            glad2.record,
            Record {
                wins: 0,
                losses: 2,
                draws: 2
            }
        );
        assert_eq!(night2.record.draw_rate(), 0.5);
        assert_eq!(glad2.mirror.matches(), 0);
        assert_eq!(glad.mean_seconds(), 10.0);
        assert_eq!(glad.dps(), 100.0);
        assert_eq!(night.dps(), 200.0);
        assert_eq!(glad.hps(), 10.0);
        // 2v2: two players a side, so per player is half.
        assert_eq!(night2.dps(), 100.0);
        assert_eq!(glad.per_player_match(glad.hard_taken), 1.0);
        assert_eq!(night.per_player_match(night.hard_dealt), 1.0);
        assert_eq!(glad.per_player_match(glad.other_dealt), 2.0);
        assert_eq!(night.per_player_match(night.other_taken), 2.0);
        assert_eq!(glad2.per_player_match(glad2.hard_taken), 0.5);
    }

    /// The matrix holds each pair from both rows, the mirror on the
    /// diagonal, and nothing of other formats.
    #[test]
    fn the_win_matrix_reads_from_each_row() {
        let matrix = win_matrix(&batch(), 1);
        assert_eq!(matrix.classes, ["gladiator", "nightblade"]);
        let cell = |row, column| matrix.cell(row, column).unwrap();
        assert_eq!(cell("gladiator", "nightblade").text(), "3-1-0");
        assert_eq!(cell("nightblade", "gladiator").text(), "1-3-0");
        assert_eq!(cell("gladiator", "gladiator").text(), "1-1-2");
        assert_eq!(cell("nightblade", "nightblade").draws, 4);
        let text = matrix_table(&matrix);
        assert!(text.contains("3-1-0 (75%)"), "{text}");
        assert!(text.contains("0-0-4 (mirror)"), "{text}");
        assert_eq!(win_matrix(&batch(), 2).cells.len(), 2);
        assert!(win_matrix(&batch(), 3).classes.is_empty());
    }

    /// The report is the same bytes for the same batch, and carries the
    /// data version, the command, both tables per format and the draws.
    #[test]
    fn the_reports_are_stable_and_complete() {
        let config = BalanceConfig {
            team_sizes: vec![1, 2],
            seeds: vec![1, 2, 3, 7],
            ..BalanceConfig::default()
        };
        let report = markdown(&config, "abc123", "arena-headless balance", &batch(), false);
        assert_eq!(
            report,
            markdown(&config, "abc123", "arena-headless balance", &batch(), false)
        );
        for part in [
            "`abc123`",
            "`arena-headless balance`",
            "seeds 1-3, 7",
            "## Per class, 1v1",
            "## Per class, 2v2",
            "## Win matrix, 1v1",
            "## Win matrix, 2v2",
            "## Every matchup",
            "| draws |",
            "mirror W-L-D",
        ] {
            assert!(report.contains(part), "{part} in\n{report}");
        }
        assert!(!report.contains("## Detail"));
        assert!(
            markdown(&config, "v", "c", &batch(), true)
                .contains("```text\n== gladiator vs gladiator")
        );
        // Every table line of a table has the same width.
        let table = class_table(&class_summaries(&batch()), 1);
        let widths: Vec<usize> = table.lines().map(|l| l.chars().count()).collect();
        assert!(widths.windows(2).all(|w| w[0] == w[1]), "{table}");
        let csv = csv(&batch());
        assert_eq!(csv.lines().count(), 5);
        let columns = csv.lines().next().unwrap().split(',').count();
        assert!(
            csv.lines().all(|line| line.split(',').count() == columns),
            "{csv}"
        );
        assert!(
            csv.contains("\ngladiator,nightblade,1,4,3,1,0,10.00,"),
            "{csv}"
        );
    }

    /// A table's body rows, cells trimmed.
    fn cells(table: &str) -> Vec<Vec<String>> {
        table
            .lines()
            .skip(2)
            .map(|line| {
                line.trim_matches('|')
                    .split('|')
                    .map(|cell| cell.trim().to_owned())
                    .collect()
            })
            .collect()
    }

    fn row(cells: &[&str]) -> Vec<String> {
        cells.iter().map(|cell| (*cell).to_owned()).collect()
    }

    /// A known batch prints known rows: each class's record, rates,
    /// control and mirror; the matrix from each row; the sides; the
    /// matchups.
    #[test]
    fn the_tables_print_the_expected_rows() {
        let summaries = class_summaries(&batch());
        assert_eq!(
            cells(&class_table(&summaries, 1)),
            [
                row(&[
                    "gladiator",
                    "4",
                    "3-1-0",
                    "75%",
                    "0%",
                    "10.0",
                    "100",
                    "10",
                    "0.0",
                    "1.0",
                    "2.0",
                    "0.0",
                    "1-1-2"
                ]),
                row(&[
                    "nightblade",
                    "4",
                    "1-3-0",
                    "25%",
                    "0%",
                    "10.0",
                    "200",
                    "10",
                    "1.0",
                    "0.0",
                    "0.0",
                    "2.0",
                    "0-0-4"
                ]),
            ]
        );
        assert_eq!(
            cells(&class_table(&summaries, 2)),
            [
                row(&[
                    "gladiator",
                    "4",
                    "0-2-2",
                    "0%",
                    "50%",
                    "10.0",
                    "50",
                    "5",
                    "0.0",
                    "0.5",
                    "1.0",
                    "0.0",
                    "-"
                ]),
                row(&[
                    "nightblade",
                    "4",
                    "2-0-2",
                    "50%",
                    "50%",
                    "10.0",
                    "100",
                    "5",
                    "0.5",
                    "0.0",
                    "0.0",
                    "1.0",
                    "-"
                ]),
            ]
        );
        assert_eq!(
            cells(&matrix_table(&win_matrix(&batch(), 1))),
            [
                row(&["gladiator", "1-1-2 (mirror)", "3-1-0 (75%)"]),
                row(&["nightblade", "1-3-0 (25%)", "0-0-4 (mirror)"]),
            ]
        );
        assert_eq!(
            cells(&side_table(&batch(), &[1, 2])),
            [
                row(&["1v1", "3-1-0", "75%", "1-1-6", "50%"]),
                row(&["2v2", "0-2-2", "0%", "0-0-0", "-"]),
            ]
        );
        assert_eq!(
            cells(&matchup_table(&batch()))[1],
            row(&[
                "gladiator vs nightblade",
                "1v1",
                "4",
                "3-1",
                "0",
                "10.0",
                "-",
                "-",
                "100",
                "200",
                "10",
                "10"
            ])
        );
    }

    /// Both sides of a pair add up from each row's view, and the side
    /// table keeps side 0 against side 1, mirrors apart.
    #[test]
    fn both_sides_combine_and_sides_show() {
        let mut both = batch();
        both.push(matchup(["nightblade", "gladiator"], 1, [2, 1], 1));
        let matrix = win_matrix(&both, 1);
        // 3-1-0 as side 0, plus 1-2-1 as side 1.
        assert_eq!(
            matrix.cell("gladiator", "nightblade").unwrap().text(),
            "4-3-1"
        );
        assert_eq!(
            matrix.cell("nightblade", "gladiator").unwrap().text(),
            "3-4-1"
        );
        let summaries = class_summaries(&both);
        assert_eq!(summaries[0].record.text(), "4-3-1");
        assert_eq!(summaries[0].record.matches(), 8);
        // Side 0: 3 + 2 wins, side 1: 1 + 1; the mirrors 1-1-2 and 0-0-4.
        let [cross, mirror] = side_records(&both, 1);
        assert_eq!(cross.text(), "5-2-1");
        assert_eq!(mirror.text(), "1-1-6");
        let table = side_table(&both, &[1, 2]);
        assert!(table.contains("| 1v1 "), "{table}");
        assert!(table.contains("71%"), "{table}");
        assert!(table.contains("0-2-2"), "{table}");
        let config = BalanceConfig::default();
        assert!(markdown(&config, "v", "c", &both, false).contains("## Sides"));
    }

    #[test]
    fn seeds_print_compactly() {
        assert_eq!(seed_text(&[1, 2, 3, 4, 5, 6, 7, 8]), "1-8");
        assert_eq!(seed_text(&[1, 2, 3, 9]), "1-3, 9");
        assert_eq!(seed_text(&[5]), "5");
        assert_eq!(seed_text(&[]), "");
    }
}
