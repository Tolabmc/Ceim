//! Duplicate-deal evaluation of a fixed player against a table of opponents.

use crate::agents::OppKind;
use crate::engine::{Deal, HandResult, Policy, Rules, play_hand};
use rayon::prelude::*;

pub type Opponents<'a> = Vec<Box<dyn Policy + Send + 'a>>;

pub fn make_opponents(kinds: &[OppKind; 3], salt: u64) -> Opponents<'static> {
    kinds.iter().map(|k| k.make(salt)).collect()
}

/// Plays `deal` with `subject` in `seat` and the opponents clockwise after it.
pub fn play_seated(deal: &Deal, rules: &Rules, seat: usize, subject: &mut dyn Policy, opps: &mut Opponents<'_>) -> HandResult {
    let mut slots: [Option<&mut dyn Policy>; 4] = [None, None, None, None];
    slots[seat] = Some(subject);
    for (j, o) in opps.iter_mut().enumerate() {
        slots[(seat + 1 + j) % 4] = Some(o.as_mut());
    }
    let mut ps = slots.map(|p| p.expect("seat left empty"));
    play_hand(deal, rules, &mut ps)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Score {
    pub mean_points: f64,
    /// Share of hands where the subject took the most points (ties split).
    pub win_rate: f64,
    pub hands: u64,
}

/// The subject plays every deal from every seat (duplicate play).
pub fn duplicate_eval<'a, F>(make_subject: F, opponents: &[OppKind; 3], deals: &[Deal], rules: &Rules) -> Score
where
    F: Fn() -> Box<dyn Policy + Send + 'a> + Sync,
{
    let (points, wins, hands) = deals
        .par_chunks(32)
        .map(|chunk| {
            let mut subject = make_subject();
            let mut opps = make_opponents(opponents, 0);
            let (mut points, mut wins, mut hands) = (0u64, 0f64, 0u64);
            for deal in chunk {
                for seat in 0..4 {
                    let r = play_seated(deal, rules, seat, subject.as_mut(), &mut opps);
                    let mine = r.points[seat];
                    let best = *r.points.iter().max().unwrap();
                    if mine == best {
                        wins += 1.0 / r.points.iter().filter(|&&p| p == best).count() as f64;
                    }
                    points += mine as u64;
                    hands += 1;
                }
            }
            (points, wins, hands)
        })
        .reduce(|| (0, 0.0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2));
    Score { mean_points: points as f64 / hands as f64, win_rate: wins / hands as f64, hands }
}

/// Test tables: three copies of each baseline, plus the training mix.
pub fn test_tables(training: &[OppKind; 3]) -> Vec<(String, [OppKind; 3])> {
    let mut t: Vec<(String, [OppKind; 3])> = OppKind::ALL.iter().map(|&k| (k.name().to_string(), [k; 3])).collect();
    t.push(("train_mix".to_string(), *training));
    t
}
