use super::config::CaseKind;
use crate::engine::card::*;
use crate::engine::{Deal, mix};

/// Hand ids index (deal, agent seat) pairs as `deal * 4 + seat`.
pub type HandId = u32;

#[derive(Clone, Copy, Debug, Default)]
pub struct Outcome {
    pub points: u8,
    /// Points the agent took from each trick.
    pub tricks: [u8; 5],
}

#[derive(Clone, Debug)]
pub struct Case {
    pub hands: Vec<HandId>,
    /// For split cases, the trick whose points are the case score.
    pub trick: Option<u8>,
}

impl Case {
    pub fn value(&self, outcome: impl Fn(HandId) -> Outcome) -> f32 {
        let total: u32 = self
            .hands
            .iter()
            .map(|&h| {
                let o = outcome(h);
                match self.trick {
                    Some(k) => o.tricks[k as usize] as u32,
                    None => o.points as u32,
                }
            })
            .sum();
        total as f32 / self.hands.len() as f32
    }
}

pub struct Pool {
    pub deals: Vec<Deal>,
    pub cases: Vec<Case>,
}

pub fn deals_from(base: u64, n: usize) -> Vec<Deal> {
    (0..n as u64).map(|i| Deal::from_seed(mix(base, i))).collect()
}

/// Bucket of a deal for cluster cases: seat × trump count (0..=3+) × holds a top-three trump.
fn cluster_key(deal: &Deal, seat: usize) -> usize {
    let trump = deal.trump();
    let hand = deal.hands[seat];
    let trumps = count(hand & trump_mask(trump)).min(3) as usize;
    let top = hand & (bit(card(trump, FIVE)) | bit(card(trump, JACK)) | bit(ACE_HEARTS)) != 0;
    seat * 8 + trumps * 2 + top as usize
}

impl Pool {
    pub fn new(kind: CaseKind, deals: Vec<Deal>) -> Pool {
        let n = deals.len() as u32;
        let rotating_seat = |d: u32| d * 4 + d % 4;
        let cases = match kind {
            CaseKind::Atomic => (0..n).map(|d| Case { hands: vec![rotating_seat(d)], trick: None }).collect(),
            CaseKind::Duplicate => (0..n).map(|d| Case { hands: (0..4).map(|s| d * 4 + s).collect(), trick: None }).collect(),
            CaseKind::Split => (0..n)
                .flat_map(|d| (0..5).map(move |k| Case { hands: vec![rotating_seat(d)], trick: Some(k) }))
                .collect(),
            CaseKind::Cluster => {
                let mut buckets: Vec<Vec<HandId>> = vec![Vec::new(); 32];
                for d in 0..n {
                    let h = rotating_seat(d);
                    buckets[cluster_key(&deals[d as usize], (h % 4) as usize)].push(h);
                }
                buckets.into_iter().filter(|b| !b.is_empty()).map(|hands| Case { hands, trick: None }).collect()
            }
        };
        Pool { deals, cases }
    }

    pub fn n_hands(&self) -> usize {
        self.deals.len() * 4
    }

    /// Distinct hands needed to score the given cases.
    pub fn hands_for(&self, cases: &[usize]) -> Vec<HandId> {
        let mut seen = vec![false; self.n_hands()];
        let mut out = Vec::new();
        for &c in cases {
            for &h in &self.cases[c].hands {
                if !seen[h as usize] {
                    seen[h as usize] = true;
                    out.push(h);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_counts_and_hand_coverage() {
        let deals = deals_from(7, 40);
        assert_eq!(Pool::new(CaseKind::Atomic, deals.clone()).cases.len(), 40);
        let dup = Pool::new(CaseKind::Duplicate, deals.clone());
        assert_eq!(dup.hands_for(&(0..40).collect::<Vec<_>>()).len(), 160);
        let split = Pool::new(CaseKind::Split, deals.clone());
        assert_eq!(split.cases.len(), 200);
        assert_eq!(split.hands_for(&[0, 1, 2, 3, 4]).len(), 1);
        let cluster = Pool::new(CaseKind::Cluster, deals);
        assert_eq!(cluster.cases.iter().map(|c| c.hands.len()).sum::<usize>(), 40);
    }
}
